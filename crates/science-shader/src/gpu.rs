use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::ManuallyDrop;

use science_engine::address;
use science_log::{debug as writeDebug, warn as writeWarn};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use crate::compile::{blobBytes, pixel, vertex};

pub const ConstantCount: usize = 40;
const Frames: usize = 3;
const RtvCapacity: u32 = 512;
const SampledState: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATES(0x40 | 0x80);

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
}

pub struct Gpu {
    Device: ID3D12Device,
    Queue: ID3D12CommandQueue,
    RootSignature: ID3D12RootSignature,
    Allocators: Vec<ID3D12CommandAllocator>,
    Waits: [u64; Frames],
    List: ID3D12GraphicsCommandList,
    Fence: ID3D12Fence,
    Counter: u64,
    Frame: usize,
    RtvHeap: ID3D12DescriptorHeap,
    RtvStride: usize,
    FreeRtv: Vec<u32>,
    NextRtv: u32,
    Pipelines: HashMap<(String, i32), ID3D12PipelineState>,
    Broken: HashSet<String>,
}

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
        DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R16G16B16A16_TYPELESS => DXGI_FORMAT_R16G16B16A16_FLOAT,
        DXGI_FORMAT_R10G10B10A2_TYPELESS => DXGI_FORMAT_R10G10B10A2_UNORM,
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

fn rootSignature(Device: &ID3D12Device) -> Result<ID3D12RootSignature, String> {
    let Name: Vec<u16> = "d3d12.dll\0".encode_utf16().collect();
    let Module = unsafe { GetModuleHandleW(Name.as_ptr()) };
    let Address = if Module.is_null() { std::ptr::null_mut() } else { unsafe { GetProcAddress(Module, c"D3D12SerializeRootSignature".as_ptr() as *const u8) } };
    if Address.is_null() {
        return Err("D3D12SerializeRootSignature was not found".into());
    }
    let Serialize: SerializeFn = unsafe { std::mem::transmute(Address) };
    let Parameter = D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
        Anonymous: D3D12_ROOT_PARAMETER_0 { Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: ConstantCount as u32 } },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
    };
    let Desc = D3D12_ROOT_SIGNATURE_DESC { NumParameters: 1, pParameters: &Parameter, NumStaticSamplers: 0, pStaticSamplers: std::ptr::null(), Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE };
    let (mut Blob, mut Errors): (*mut c_void, *mut c_void) = (std::ptr::null_mut(), std::ptr::null_mut());
    let Result = unsafe { Serialize(&Desc, D3D_ROOT_SIGNATURE_VERSION_1.0, &mut Blob, &mut Errors) };
    let Messages = String::from_utf8_lossy(&blobBytes(Errors)).into_owned();
    let Bytes = blobBytes(Blob);
    if Result < 0 || Bytes.is_empty() {
        return Err(format!("the root signature failed: {Messages}"));
    }
    unsafe { Device.CreateRootSignature::<ID3D12RootSignature>(0, &Bytes) }.map_err(|Problem| format!("the root signature failed: {Problem}"))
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
        let mut Allocators = Vec::with_capacity(Frames);
        for _ in 0..Frames {
            Allocators.push(unsafe { Device.CreateCommandAllocator::<ID3D12CommandAllocator>(D3D12_COMMAND_LIST_TYPE_DIRECT) }.map_err(|Problem| fail("command allocator", Problem))?);
        }
        let List: ID3D12GraphicsCommandList = unsafe { Device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &Allocators[0], None) }.map_err(|Problem| fail("command list", Problem))?;
        unsafe { List.Close() }.map_err(|Problem| fail("command list", Problem))?;
        let Fence: ID3D12Fence = unsafe { Device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.map_err(|Problem| fail("fence", Problem))?;
        let RtvHeap: ID3D12DescriptorHeap = unsafe {
            Device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC { Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: RtvCapacity, Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE, NodeMask: 0 })
        }
        .map_err(|Problem| fail("descriptor heap", Problem))?;
        let RtvStride = unsafe { Device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) } as usize;
        writeDebug("shaders: connected to the game's D3D12 device");
        Ok(Gpu {
            Device,
            Queue,
            RootSignature,
            Allocators,
            Waits: [0; Frames],
            List,
            Fence,
            Counter: 0,
            Frame: 0,
            RtvHeap,
            RtvStride,
            FreeRtv: Vec::new(),
            NextRtv: 0,
            Pipelines: HashMap::new(),
            Broken: HashSet::new(),
        })
    }

    fn rtvHandle(&self, Index: u32) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        let Start = unsafe { self.RtvHeap.GetCPUDescriptorHandleForHeapStart() };
        D3D12_CPU_DESCRIPTOR_HANDLE { ptr: Start.ptr + Index as usize * self.RtvStride }
    }

    pub fn createView(&mut self, Resource: &ID3D12Resource, Format: DXGI_FORMAT) -> Option<u32> {
        let Index = self.FreeRtv.pop().or_else(|| {
            (self.NextRtv < RtvCapacity).then(|| {
                self.NextRtv += 1;
                self.NextRtv - 1
            })
        })?;
        let Desc = D3D12_RENDER_TARGET_VIEW_DESC {
            Format,
            ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_RTV { MipSlice: 0, PlaneSlice: 0 } },
        };
        unsafe { self.Device.CreateRenderTargetView(Resource, Some(&Desc), self.rtvHandle(Index)) };
        Some(Index)
    }

    pub fn freeView(&mut self, Index: u32) {
        self.FreeRtv.push(Index);
    }

    fn pipeline(&mut self, Shader: &str, Format: DXGI_FORMAT) -> Option<ID3D12PipelineState> {
        let Key = (Shader.to_string(), Format.0);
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
            BlendEnable: false.into(),
            LogicOpEnable: false.into(),
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_ZERO,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_ZERO,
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

    pub fn render(&mut self, Draws: &[Draw]) -> bool {
        let Slot = self.Frame % Frames;
        if unsafe { self.Fence.GetCompletedValue() } < self.Waits[Slot] {
            return false;
        }
        let Ready: Vec<(&Draw, ID3D12PipelineState)> = Draws.iter().filter_map(|Item| self.pipeline(&Item.Shader, viewFormat(Item.Format)).map(|Found| (Item, Found))).collect();
        if Ready.is_empty() {
            return false;
        }
        let Recorded = unsafe {
            (|| -> windows::core::Result<()> {
                self.Allocators[Slot].Reset()?;
                self.List.Reset(&self.Allocators[Slot], None)?;
                let Before: Vec<D3D12_RESOURCE_BARRIER> = Ready.iter().map(|(Item, _)| transition(&Item.Resource, SampledState, D3D12_RESOURCE_STATE_RENDER_TARGET)).collect();
                self.List.ResourceBarrier(&Before);
                self.List.SetGraphicsRootSignature(&self.RootSignature);
                self.List.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                for (Item, Pipeline) in &Ready {
                    let Handle = self.rtvHandle(Item.Rtv);
                    self.List.OMSetRenderTargets(1, Some(&Handle), false, None);
                    self.List.RSSetViewports(&[D3D12_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: Item.Width as f32, Height: Item.Height as f32, MinDepth: 0.0, MaxDepth: 1.0 }]);
                    self.List.RSSetScissorRects(&[RECT { left: 0, top: 0, right: Item.Width as i32, bottom: Item.Height as i32 }]);
                    self.List.SetPipelineState(Pipeline);
                    self.List.SetGraphicsRoot32BitConstants(0, ConstantCount as u32, Item.Constants.as_ptr() as *const c_void, 0);
                    self.List.DrawInstanced(3, 1, 0, 0);
                }
                let After: Vec<D3D12_RESOURCE_BARRIER> = Ready.iter().map(|(Item, _)| transition(&Item.Resource, D3D12_RESOURCE_STATE_RENDER_TARGET, SampledState)).collect();
                self.List.ResourceBarrier(&After);
                self.List.Close()?;
                self.Queue.ExecuteCommandLists(&[Some(self.List.cast::<ID3D12CommandList>()?)]);
                self.Counter += 1;
                self.Queue.Signal(&self.Fence, self.Counter)?;
                Ok(())
            })()
        };
        match Recorded {
            Ok(()) => {
                self.Waits[Slot] = self.Counter;
                self.Frame += 1;
                true
            }
            Err(Problem) => {
                writeWarn(&format!("shaders: drawing failed: {Problem}"));
                false
            }
        }
    }
}
