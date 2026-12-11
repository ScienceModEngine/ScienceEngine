use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use science_engine::address;
use science_log::{debug as writeDebug, warn as writeWarn};
use windows::Win32::Foundation::{HANDLE, RECT};
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::compile::{blobBytes, pixel, vertex};

pub const ConstantCount: usize = 44;
pub const TextureSlots: usize = 4;
const InputCount: usize = TextureSlots + 1;
const Frames: usize = 3;
const RingCount: usize = 2;
const RtvCapacity: u32 = 512;
const BackBufferRtv: u32 = RtvCapacity - 1;
const SrvPerSlot: u32 = 640;
const SampledState: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATES(0x40 | 0x80);
pub const UiRing: usize = 0;
pub const PresentRing: usize = 1;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(Name: *const u16) -> *mut c_void;
    fn GetProcAddress(Module: *mut c_void, Name: *const u8) -> *mut c_void;
}

type SerializeFn = unsafe extern "system" fn(*const D3D12_ROOT_SIGNATURE_DESC, i32, *mut *mut c_void, *mut *mut c_void) -> i32;

pub struct Draw {
    pub Resource: ID3D12Resource,
    pub Rtv: u32,
    pub Format: DXGI_FORMAT,
    pub Width: u32,
    pub Height: u32,
    pub Shader: String,
    pub Constants: [f32; ConstantCount],
    pub Inputs: [Option<ID3D12Resource>; TextureSlots],
}

pub struct EffectDraw {
    pub Shader: String,
    pub Rect: [f32; 4],
    pub Canvas: (f32, f32),
    pub Constants: [f32; ConstantCount],
    pub Inputs: [Option<ID3D12Resource>; TextureSlots],
}

struct Ring {
    Allocators: Vec<ID3D12CommandAllocator>,
    Waits: [u64; Frames],
    List: ID3D12GraphicsCommandList,
    Frame: usize,
}

pub struct Gpu {
    pub Device: ID3D12Device,
    Queue: ID3D12CommandQueue,
    RootSignature: ID3D12RootSignature,
    Rings: Vec<Ring>,
    Fence: ID3D12Fence,
    Counter: u64,
    RtvHeap: ID3D12DescriptorHeap,
    RtvStride: usize,
    FreeRtv: Vec<u32>,
    NextRtv: u32,
    SrvHeap: ID3D12DescriptorHeap,
    SrvStride: usize,
    Pipelines: HashMap<(String, i32, bool), ID3D12PipelineState>,
    Broken: HashSet<String>,
    Scene: Option<(ID3D12Resource, u32, u32, DXGI_FORMAT)>,
    Retired: Vec<(u64, ID3D12Resource)>,
}

unsafe impl Send for Gpu {}

fn rhi() -> Result<usize, String> {
    let (Global, Table) = (address("GDynamicRHI"), address("D3D12RhiVtable"));
    if Global == 0 || Table == 0 {
        return Err("the D3D12 renderer symbols are not in this build".into());
    }
    let Rhi = unsafe { *(Global as *const usize) };
    if Rhi == 0 {
        return Err("the renderer has not started".into());
    }
    if unsafe { *(Rhi as *const usize) } != Table {
        return Err("the game is not rendering with D3D12".into());
    }
    Ok(Rhi)
}

pub fn nativeResource(TextureRhi: usize) -> Option<ID3D12Resource> {
    let (Rhi, Function) = (rhi().ok()?, address("RhiGetResource"));
    if Function == 0 || TextureRhi == 0 {
        return None;
    }
    let Call: unsafe extern "system" fn(usize, usize) -> *mut c_void = unsafe { std::mem::transmute(Function) };
    let Raw = unsafe { Call(Rhi, TextureRhi) };
    if Raw.is_null() {
        return None;
    }
    unsafe { ID3D12Resource::from_raw_borrowed(&Raw).cloned() }
}

pub fn viewFormat(Format: DXGI_FORMAT) -> DXGI_FORMAT {
    match Format {
        DXGI_FORMAT_B8G8R8A8_TYPELESS => DXGI_FORMAT_B8G8R8A8_UNORM,
        DXGI_FORMAT_B8G8R8X8_TYPELESS => DXGI_FORMAT_B8G8R8X8_UNORM,
        DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R16G16B16A16_TYPELESS => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R10G10B10A2_TYPELESS => DXGI_FORMAT_R10G10B10A2_UNORM,
        DXGI_FORMAT_R8_TYPELESS => DXGI_FORMAT_R8_UNORM,
        DXGI_FORMAT_R8G8_TYPELESS => DXGI_FORMAT_R8G8_UNORM,
        DXGI_FORMAT_R16_TYPELESS => DXGI_FORMAT_R16_UNORM,
        DXGI_FORMAT_R32_TYPELESS => DXGI_FORMAT_R32_FLOAT,
        DXGI_FORMAT_BC1_TYPELESS => DXGI_FORMAT_BC1_UNORM,
        DXGI_FORMAT_BC2_TYPELESS => DXGI_FORMAT_BC2_UNORM,
        DXGI_FORMAT_BC3_TYPELESS => DXGI_FORMAT_BC3_UNORM,
        DXGI_FORMAT_BC4_TYPELESS => DXGI_FORMAT_BC4_UNORM,
        DXGI_FORMAT_BC5_TYPELESS => DXGI_FORMAT_BC5_UNORM,
        DXGI_FORMAT_BC6H_TYPELESS => DXGI_FORMAT_BC6H_UF16,
        DXGI_FORMAT_BC7_TYPELESS => DXGI_FORMAT_BC7_UNORM,
        Other => Other,
    }
}

fn transition(Resource: &ID3D12Resource, Before: D3D12_RESOURCE_STATES, After: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: unsafe { std::mem::transmute_copy(Resource) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: Before,
                StateAfter: After,
            }),
        },
    }
}

fn sampler(Register: u32, Filter: D3D12_FILTER) -> D3D12_STATIC_SAMPLER_DESC {
    D3D12_STATIC_SAMPLER_DESC {
        Filter,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        MipLODBias: 0.0,
        MaxAnisotropy: 1,
        ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
        BorderColor: D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK,
        MinLOD: 0.0,
        MaxLOD: f32::MAX,
        ShaderRegister: Register,
        RegisterSpace: 0,
        ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
    }
}

fn rootSignature(Device: &ID3D12Device) -> Result<ID3D12RootSignature, String> {
    let Name: Vec<u16> = "d3d12.dll\0".encode_utf16().collect();
    let Module = unsafe { GetModuleHandleW(Name.as_ptr()) };
    let Address = if Module.is_null() { std::ptr::null_mut() } else { unsafe { GetProcAddress(Module, c"D3D12SerializeRootSignature".as_ptr() as *const u8) } };
    if Address.is_null() {
        return Err("D3D12SerializeRootSignature was not found".into());
    }
    let Serialize: SerializeFn = unsafe { std::mem::transmute(Address) };
    let Range = D3D12_DESCRIPTOR_RANGE {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
        NumDescriptors: InputCount as u32,
        BaseShaderRegister: 0,
        RegisterSpace: 0,
        OffsetInDescriptorsFromTableStart: 0,
    };
    let Parameters = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: ConstantCount as u32 } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 { DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 1, pDescriptorRanges: &Range } },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
    ];
    let Samplers = [sampler(0, D3D12_FILTER_MIN_MAG_MIP_LINEAR), sampler(1, D3D12_FILTER_MIN_MAG_MIP_POINT)];
    let Desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: Parameters.len() as u32,
        pParameters: Parameters.as_ptr(),
        NumStaticSamplers: Samplers.len() as u32,
        pStaticSamplers: Samplers.as_ptr(),
        Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
    };
    let (mut Blob, mut Errors): (*mut c_void, *mut c_void) = (std::ptr::null_mut(), std::ptr::null_mut());
    let Result = unsafe { Serialize(&Desc, D3D_ROOT_SIGNATURE_VERSION_1.0, &mut Blob, &mut Errors) };
    let Messages = String::from_utf8_lossy(&blobBytes(Errors)).into_owned();
    let Bytes = blobBytes(Blob);
    if Result < 0 || Bytes.is_empty() {
        return Err(format!("the root signature failed: {Messages}"));
    }
    unsafe { Device.CreateRootSignature::<ID3D12RootSignature>(0, &Bytes) }.map_err(|Problem| format!("the root signature failed: {Problem}"))
}

fn ring(Device: &ID3D12Device) -> windows::core::Result<Ring> {
    let mut Allocators = Vec::with_capacity(Frames);
    for _ in 0..Frames {
        Allocators.push(unsafe { Device.CreateCommandAllocator::<ID3D12CommandAllocator>(D3D12_COMMAND_LIST_TYPE_DIRECT) }?);
    }
    let List: ID3D12GraphicsCommandList = unsafe { Device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &Allocators[0], None) }?;
    unsafe { List.Close() }?;
    Ok(Ring { Allocators, Waits: [0; Frames], List, Frame: 0 })
}

impl Gpu {
    pub fn create() -> Result<Gpu, String> {
        let Rhi = rhi()?;
        let (GetDevice, GetQueue) = (address("RhiGetDevice"), address("RhiGetQueue"));
        if GetDevice == 0 || GetQueue == 0 {
            return Err("the D3D12 device functions are not in this build".into());
        }
        let (DeviceRaw, QueueRaw) = unsafe {
            let Device: unsafe extern "system" fn(usize, u32) -> *mut c_void = std::mem::transmute(GetDevice);
            let Queue: unsafe extern "system" fn(usize) -> *mut c_void = std::mem::transmute(GetQueue);
            (Device(Rhi, 0), Queue(Rhi))
        };
        let Device = unsafe { ID3D12Device::from_raw_borrowed(&DeviceRaw) }.cloned().ok_or("the game has no D3D12 device")?;
        let Queue = unsafe { ID3D12CommandQueue::from_raw_borrowed(&QueueRaw) }.cloned().ok_or("the game has no D3D12 command queue")?;
        let RootSignature = rootSignature(&Device)?;
        let fail = |What: &str, Problem: windows::core::Error| format!("{What}: {Problem}");
        let mut Rings = Vec::with_capacity(RingCount);
        for _ in 0..RingCount {
            Rings.push(ring(&Device).map_err(|Problem| fail("command list", Problem))?);
        }
        let Fence: ID3D12Fence = unsafe { Device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.map_err(|Problem| fail("fence", Problem))?;
        let RtvHeap: ID3D12DescriptorHeap = unsafe {
            Device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: RtvCapacity, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE, NodeMask: 0 })
        }
        .map_err(|Problem| fail("descriptor heap", Problem))?;
        let SrvHeap: ID3D12DescriptorHeap = unsafe {
            Device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: SrvPerSlot * (Frames * RingCount) as u32,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })
        }
        .map_err(|Problem| fail("texture descriptor heap", Problem))?;
        let RtvStride = unsafe { Device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) } as usize;
        let SrvStride = unsafe { Device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) } as usize;
        writeDebug("shaders: connected to the game's D3D12 device");
        Ok(Gpu {
            Device,
            Queue,
            RootSignature,
            Rings,
            Fence,
            Counter: 0,
            RtvHeap,
            RtvStride,
            FreeRtv: Vec::new(),
            NextRtv: 0,
            SrvHeap,
            SrvStride,
            Pipelines: HashMap::new(),
            Broken: HashSet::new(),
            Scene: None,
            Retired: Vec::new(),
        })
    }

    fn rtvHandle(&self, Index: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        let Start = unsafe { self.RtvHeap.GetCPUDescriptorHandleForHeapStart() };
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: Start.ptr + Index as usize * self.RtvStride }
    }

    fn srvHandles(&self, Index: u32) -> (D3D12_CPU_DESCRIPTOR_HANDLE, D3D12_GPU_DESCRIPTOR_HANDLE) {
        let (Cpu, Gpu) = unsafe { (self.SrvHeap.GetCPUDescriptorHandleForHeapStart(), self.SrvHeap.GetGPUDescriptorHandleForHeapStart()) };
        (D3D12_CPU_DESCRIPTOR_HANDLE { ptr: Cpu.ptr + Index as usize * self.SrvStride }, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: Gpu.ptr + Index as u64 * self.SrvStride as u64 })
    }

    pub fn createView(&mut self, Resource: &ID3D12Resource, Format: DXGI_FORMAT) -> Option<u32> {
        let Index = self.FreeRtv.pop().or_else(|| {
            (self.NextRtv < BackBufferRtv).then(|| {
                self.NextRtv += 1;
                self.NextRtv - 1
            })
        })?;
        self.writeRtv(Resource, Format, Index);
        Some(Index)
    }

    fn writeRtv(&self, Resource: &ID3D12Resource, Format: DXGI_FORMAT, Index: u32) {
        let Desc = D3D12_RENDER_TARGET_VIEW_DESC {
            Format,
            ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_RTV { MipSlice: 0, PlaneSlice: 0 } },
        };
        unsafe { self.Device.CreateRenderTargetView(Resource, Some(&Desc), self.rtvHandle(Index)) };
    }

    pub fn freeView(&mut self, Index: u32) {
        self.FreeRtv.push(Index);
    }

    fn writeInputs(&self, Base: u32, Inputs: [Option<&ID3D12Resource>; InputCount]) {
        for (Offset, Input) in Inputs.iter().enumerate() {
            let (Handle, _) = self.srvHandles(Base + Offset as u32);
            let Usable = Input.filter(|Resource| unsafe { Resource.GetDesc() }.Dimension == D3D12_RESOURCE_DIMENSION_TEXTURE2D);
            let Format = Usable.map(|Resource| viewFormat(unsafe { Resource.GetDesc() }.Format)).unwrap_or(DXGI_FORMAT_R8G8B8A8_UNORM);
            let Desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MostDetailedMip: 0, MipLevels: u32::MAX, PlaneSlice: 0, ResourceMinLODClamp: 0.0 } },
            };
            unsafe { self.Device.CreateShaderResourceView(Usable, Some(&Desc), Handle) };
        }
    }

    fn pipeline(&mut self, Shader: &str, Format: DXGI_FORMAT, Blended: bool) -> Option<ID3D12PipelineState> {
        let Key = (Shader.to_string(), Format.0, Blended);
        if let Some(Found) = self.Pipelines.get(&Key) {
            return Some(Found.clone());
        }
        if self.Broken.contains(Shader) {
            return None;
        }
        let (Some(Vertex), Some(Pixel)) = (vertex(), pixel(Shader)) else { return None };
        let mut Desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: unsafe { std::mem::transmute_copy(&self.RootSignature) },
            VS: D3D12_SHADER_BYTECODE { pShaderBytecode: Vertex.as_ptr() as *const c_void, BytecodeLength: Vertex.len() },
            PS: D3D12_SHADER_BYTECODE { pShaderBytecode: Pixel.as_ptr() as *const c_void, BytecodeLength: Pixel.len() },
            SampleMask: u32::MAX,
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        Desc.RTVFormats[0] = Format;
        Desc.BlendState.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: Blended.into(),
            LogicOpEnable: false.into(),
            SrcBlend: if Blended { D3D12_BLEND_SRC_ALPHA } else { D3D12_BLEND_ONE },
            DestBlend: if Blended { D3D12_BLEND_INV_SRC_ALPHA } else { D3D12_BLEND_ZERO },
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: if Blended { D3D12_BLEND_ZERO } else { D3D12_BLEND_ONE },
            DestBlendAlpha: if Blended { D3D12_BLEND_ONE } else { D3D12_BLEND_ZERO },
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            LogicOp: D3D12_LOGIC_OP_NOOP,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        Desc.RasterizerState = D3D12_RASTERIZER_DESC { FillMode: D3D12_FILL_MODE_SOLID, CullMode: D3D12_CULL_MODE_NONE, DepthClipEnable: true.into(), ..Default::default() };
        match unsafe { self.Device.CreateGraphicsPipelineState::<ID3D12PipelineState>(&Desc) } {
            Ok(Created) => {
                writeDebug(&format!("shaders: pipeline ready for {Shader}"));
                self.Pipelines.insert(Key, Created.clone());
                Some(Created)
            }
            Err(Problem) => {
                writeWarn(&format!("shaders: {Shader} could not be set up on the GPU: {Problem}"));
                self.Broken.insert(Shader.to_string());
                None
            }
        }
    }

    fn release(&mut self) {
        let Done = unsafe { self.Fence.GetCompletedValue() };
        self.Retired.retain(|(Until, _)| *Until > Done);
    }

    fn begin(&mut self, Which: usize, Wait: bool) -> Option<usize> {
        self.release();
        let Slot = self.Rings[Which].Frame % Frames;
        let Needed = self.Rings[Which].Waits[Slot];
        if unsafe { self.Fence.GetCompletedValue() } < Needed {
            if !Wait || unsafe { self.Fence.SetEventOnCompletion(Needed, HANDLE::default()) }.is_err() {
                return None;
            }
        }
        let Started = unsafe {
            let Current = &self.Rings[Which];
            Current.Allocators[Slot].Reset().and_then(|_| Current.List.Reset(&Current.Allocators[Slot], None))
        };
        match Started {
            Ok(()) => {
                let List = &self.Rings[Which].List;
                unsafe {
                    List.SetGraphicsRootSignature(&self.RootSignature);
                    List.SetDescriptorHeaps(&[Some(self.SrvHeap.clone())]);
                    List.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                }
                Some(Slot)
            }
            Err(Problem) => {
                writeWarn(&format!("shaders: could not start drawing: {Problem}"));
                None
            }
        }
    }

    fn submit(&mut self, Which: usize, Slot: usize) -> bool {
        let Result = unsafe {
            let List = &self.Rings[Which].List;
            List.Close().and_then(|_| {
                self.Queue.ExecuteCommandLists(&[Some(List.cast::<ID3D12CommandList>()?)]);
                self.Counter += 1;
                self.Queue.Signal(&self.Fence, self.Counter)
            })
        };
        match Result {
            Ok(()) => {
                self.Rings[Which].Waits[Slot] = self.Counter;
                self.Rings[Which].Frame += 1;
                true
            }
            Err(Problem) => {
                writeWarn(&format!("shaders: drawing failed: {Problem}"));
                false
            }
        }
    }

    fn drawOne(&self, Which: usize, Pipeline: &ID3D12PipelineState, Target: D3D12_CPU_DESCRIPTOR_HANDLE, Area: [f32; 4], Limit: (f32, f32), Constants: &[f32; ConstantCount], Inputs: u32) {
        let List = &self.Rings[Which].List;
        let [X, Y, Width, Height] = Area;
        let Clip = RECT {
            left: X.max(0.0).floor() as i32,
            top: Y.max(0.0).floor() as i32,
            right: (X + Width).min(Limit.0).ceil() as i32,
            bottom: (Y + Height).min(Limit.1).ceil() as i32,
        };
        if Clip.right <= Clip.left || Clip.bottom <= Clip.top {
            return;
        }
        unsafe {
            List.OMSetRenderTargets(1, Some(&Target), false, None);
            List.RSSetViewports(&[D3D12_VIEWPORT { TopLeftX: X, TopLeftY: Y, Width, Height, MinDepth: 0.0, MaxDepth: 1.0 }]);
            List.RSSetScissorRects(&[Clip]);
            List.SetPipelineState(Pipeline);
            List.SetGraphicsRoot32BitConstants(0, ConstantCount as u32, Constants.as_ptr() as *const c_void, 0);
            List.SetGraphicsRootDescriptorTable(1, self.srvHandles(Inputs).1);
            List.DrawInstanced(3, 1, 0, 0);
        }
    }

    fn slotBase(Which: usize, Slot: usize) -> u32 {
        (Which * Frames + Slot) as u32 * SrvPerSlot
    }

    pub fn render(&mut self, Draws: &[Draw]) -> bool {
        let Ready: Vec<(&Draw, ID3D12PipelineState)> = Draws.iter().filter_map(|Item| self.pipeline(&Item.Shader, viewFormat(Item.Format), false).map(|Found| (Item, Found))).take((SrvPerSlot as usize) / InputCount).collect();
        if Ready.is_empty() {
            return false;
        }
        let Some(Slot) = self.begin(UiRing, false) else { return false };
        let Base = Self::slotBase(UiRing, Slot);
        let Before: Vec<D3D12_RESOURCE_BARRIER> = Ready.iter().map(|(Item, _)| transition(&Item.Resource, SampledState, D3D12_RESOURCE_STATE_RENDER_TARGET)).collect();
        unsafe { self.Rings[UiRing].List.ResourceBarrier(&Before) };
        for (Index, (Item, Pipeline)) in Ready.iter().enumerate() {
            let Inputs = Base + (Index * InputCount) as u32;
            self.writeInputs(Inputs, [Item.Inputs[0].as_ref(), Item.Inputs[1].as_ref(), Item.Inputs[2].as_ref(), Item.Inputs[3].as_ref(), None]);
            self.drawOne(UiRing, Pipeline, self.rtvHandle(Item.Rtv), [0.0, 0.0, Item.Width as f32, Item.Height as f32], (Item.Width as f32, Item.Height as f32), &Item.Constants, Inputs);
        }
        let After: Vec<D3D12_RESOURCE_BARRIER> = Ready.iter().map(|(Item, _)| transition(&Item.Resource, D3D12_RESOURCE_STATE_RENDER_TARGET, SampledState)).collect();
        unsafe { self.Rings[UiRing].List.ResourceBarrier(&After) };
        self.submit(UiRing, Slot)
    }

    fn sceneFor(&mut self, Width: u32, Height: u32, Format: DXGI_FORMAT) -> Option<ID3D12Resource> {
        if let Some((Found, KnownWidth, KnownHeight, KnownFormat)) = &self.Scene
            && *KnownWidth == Width
            && *KnownHeight == Height
            && *KnownFormat == Format
        {
            return Some(Found.clone());
        }
        if let Some((Old, ..)) = self.Scene.take() {
            self.Retired.push((self.Counter + 1, Old));
        }
        let Heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
        let Desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: Width as u64,
            Height,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_NONE,
        };
        let mut Created: Option<ID3D12Resource> = None;
        if let Err(Problem) = unsafe { self.Device.CreateCommittedResource(&Heap, D3D12_HEAP_FLAG_NONE, &Desc, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, None, &mut Created) } {
            writeWarn(&format!("shaders: could not make the scene copy: {Problem}"));
            return None;
        }
        let Found = Created?;
        writeDebug(&format!("shaders: scene copy {Width}x{Height}"));
        self.Scene = Some((Found.clone(), Width, Height, Format));
        Some(Found)
    }

    pub fn present(&mut self, Back: &ID3D12Resource, Effects: &[EffectDraw]) -> bool {
        let Desc = unsafe { Back.GetDesc() };
        let (Width, Height, Format) = (Desc.Width as u32, Desc.Height, Desc.Format);
        let ViewFormat = viewFormat(Format);
        let Ready: Vec<(&EffectDraw, ID3D12PipelineState)> = Effects.iter().filter_map(|Item| self.pipeline(&Item.Shader, ViewFormat, true).map(|Found| (Item, Found))).take((SrvPerSlot as usize) / InputCount).collect();
        if Ready.is_empty() {
            return false;
        }
        let Some(Scene) = self.sceneFor(Width, Height, Format) else { return false };
        let Some(Slot) = self.begin(PresentRing, true) else { return false };
        let Base = Self::slotBase(PresentRing, Slot);
        self.writeRtv(Back, ViewFormat, BackBufferRtv);
        let Target = self.rtvHandle(BackBufferRtv);
        let List = self.Rings[PresentRing].List.clone();
        for (Index, (Item, Pipeline)) in Ready.iter().enumerate() {
            let BackState = if Index == 0 { D3D12_RESOURCE_STATE_PRESENT } else { D3D12_RESOURCE_STATE_RENDER_TARGET };
            unsafe {
                List.ResourceBarrier(&[transition(Back, BackState, D3D12_RESOURCE_STATE_COPY_SOURCE), transition(&Scene, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST)]);
                List.CopyResource(&Scene, Back);
                List.ResourceBarrier(&[transition(Back, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET), transition(&Scene, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)]);
            }
            let Scale = if Item.Canvas.0 > 0.0 { Width as f32 / Item.Canvas.0 } else { 1.0 };
            let [X, Y, AreaWidth, AreaHeight] = Item.Rect.map(|Value| Value * Scale);
            let mut Constants = Item.Constants;
            Constants[0..4].copy_from_slice(&[X, Y, AreaWidth, AreaHeight]);
            Constants[6] = if Constants[6] >= 0.0 { Constants[6] * Scale } else { Constants[6] };
            Constants[7] = if Constants[7] >= 0.0 { Constants[7] * Scale } else { Constants[7] };
            Constants[8] = Width as f32;
            Constants[9] = Height as f32;
            let Inputs = Base + (Index * InputCount) as u32;
            self.writeInputs(Inputs, [Item.Inputs[0].as_ref(), Item.Inputs[1].as_ref(), Item.Inputs[2].as_ref(), Item.Inputs[3].as_ref(), Some(&Scene)]);
            self.drawOne(PresentRing, Pipeline, Target, [X, Y, AreaWidth, AreaHeight], (Width as f32, Height as f32), &Constants, Inputs);
        }
        unsafe { List.ResourceBarrier(&[transition(Back, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT)]) };
        self.submit(PresentRing, Slot)
    }
}
