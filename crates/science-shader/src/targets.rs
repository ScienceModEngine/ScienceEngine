use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use science_engine::{WideText, addToRoot, address, callNamed, classByPath, currentWorld, findObject, isAlive, objectIndex, removeFromRoot, textureResource};
use science_log::{debug as writeDebug, warn as writeWarn};
use windows::Win32::Graphics::Direct3D12::ID3D12Resource;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;

use crate::gpu::{ConstantCount, Draw, Gpu, nativeResource, viewFormat};

const TextureRhiOffset: usize = 0x10;
const SettleTime: Duration = Duration::from_millis(150);
const IdleTime: Duration = Duration::from_secs(3);
const MaxSide: u32 = 2048;
const RenameFlags: u32 = 0x0004 | 0x0010 | 0x0080;
const FormatRgba8: u8 = 2;

struct Target {
    Object: usize,
    Index: i32,
    Width: u32,
    Height: u32,
    Resource: Option<ID3D12Resource>,
    Format: DXGI_FORMAT,
    Rtv: Option<u32>,
    Born: Instant,
    Used: Instant,
}

impl Target {
    fn alive(&self) -> bool {
        self.Object != 0 && isAlive(self.Object, self.Index)
    }
}

struct Pending {
    Target: u64,
    Shader: String,
    Constants: [f32; ConstantCount],
}

#[derive(Default)]
struct Shared {
    Gpu: Option<Gpu>,
    Failed: Option<String>,
    Targets: HashMap<u64, Target>,
    Pending: Vec<Pending>,
    Created: u64,
}

unsafe impl Send for Shared {}

static State: Mutex<Option<Shared>> = Mutex::new(None);

fn renderLibrary() -> usize {
    findObject(classByPath(""), "/Script/Engine.Default__KismetRenderingLibrary")
}

fn createTarget(Width: u32, Height: u32, Serial: u64) -> usize {
    let World = currentWorld();
    if World == 0 {
        return 0;
    }
    let Created = callNamed(renderLibrary(), "CreateRenderTarget2D", |Block| {
        Block.setPointer("WorldContextObject", World);
        Block.setInt("Width", Width as i32);
        Block.setInt("Height", Height as i32);
        Block.setByte("Format", FormatRgba8);
        Block.setColor("ClearColor", [0.0, 0.0, 0.0, 0.0]);
    })
    .map(|mut Block| Block.getPointer("ReturnValue"))
    .unwrap_or(0);
    if Created == 0 {
        return 0;
    }
    let (Package, Rename) = (address("TransientPackage"), address("ObjectRename"));
    if Package != 0 && Rename != 0 {
        unsafe {
            let Transient: unsafe extern "system" fn() -> usize = std::mem::transmute(Package);
            let Move: unsafe extern "system" fn(usize, *const u16, usize, u32) -> bool = std::mem::transmute(Rename);
            let Name = WideText::new(&format!("SCIENCE_ShaderTarget_{Serial}"));
            if !Move(Created, Name.chars(), Transient(), RenameFlags) {
                writeDebug("shaders: a target could not be moved out of the world");
            }
        }
    }
    addToRoot(Created);
    Created
}

fn dropTarget(Found: Target, Gpu: Option<&mut Gpu>) {
    if let (Some(Index), Some(Device)) = (Found.Rtv, Gpu) {
        Device.freeView(Index);
    }
    if Found.alive() {
        removeFromRoot(Found.Object);
    }
}

fn resolve(Found: &mut Target, Gpu: &mut Gpu) {
    if Found.Resource.is_some() || Found.Born.elapsed() < SettleTime || !Found.alive() {
        return;
    }
    let Resource = textureResource(Found.Object);
    if Resource == 0 {
        return;
    }
    let TextureRhi = unsafe { *((Resource + TextureRhiOffset) as *const usize) };
    let Some(Native) = nativeResource(TextureRhi) else { return };
    let Desc = unsafe { Native.GetDesc() };
    if Desc.Width as u32 != Found.Width || Desc.Height != Found.Height {
        writeWarn(&format!("shaders: a render target is {}x{}, expected {}x{}; skipping it", Desc.Width, Desc.Height, Found.Width, Found.Height));
        Found.Born = Instant::now() + Duration::from_secs(3600);
        return;
    }
    let Format = viewFormat(Desc.Format);
    let Some(Rtv) = Gpu.createView(&Native, Format) else {
        writeWarn("shaders: out of render target views");
        return;
    };
    Found.Format = Format;
    Found.Rtv = Some(Rtv);
    Found.Resource = Some(Native);
}

fn ensureGpu(Current: &mut Shared) -> bool {
    if Current.Gpu.is_some() {
        return true;
    }
    if Current.Failed.is_some() {
        return false;
    }
    match Gpu::create() {
        Ok(Created) => {
            Current.Gpu = Some(Created);
            true
        }
        Err(Problem) => {
            writeWarn(&format!("shaders are off: {Problem}"));
            Current.Failed = Some(Problem);
            false
        }
    }
}

pub fn draw(Id: u64, Shader: &str, Width: u32, Height: u32, Constants: [f32; ConstantCount]) -> Option<usize> {
    let (Width, Height) = (Width.clamp(1, MaxSide), Height.clamp(1, MaxSide));
    let mut Guard = State.lock().ok()?;
    let Current = Guard.get_or_insert_with(Shared::default);
    if !ensureGpu(Current) {
        return None;
    }
    let Stale = Current.Targets.get(&Id).map(|Found| !Found.alive() || Found.Width != Width || Found.Height != Height).unwrap_or(true);
    if Stale {
        if let Some(Old) = Current.Targets.get(&Id) {
            writeDebug(&format!("shaders: target for {Shader} replaced ({})", if Old.alive() { "resized" } else { "lost" }));
        }
        if let Some(Old) = Current.Targets.remove(&Id) {
            dropTarget(Old, Current.Gpu.as_mut());
        }
        Current.Created += 1;
        let Object = createTarget(Width, Height, Current.Created);
        if Object == 0 {
            return None;
        }
        writeDebug(&format!("shaders: {Width}x{Height} target for {Shader}"));
        let Now = Instant::now();
        Current.Targets.insert(Id, Target { Object, Index: objectIndex(Object).unwrap_or(-1), Width, Height, Resource: None, Format: DXGI_FORMAT(0), Rtv: None, Born: Now, Used: Now });
    }
    let Gpu = Current.Gpu.as_mut()?;
    let Found = Current.Targets.get_mut(&Id)?;
    Found.Used = Instant::now();
    resolve(Found, Gpu);
    if Found.Resource.is_some() && crate::compile::pixel(Shader).is_some() {
        Current.Pending.push(Pending { Target: Id, Shader: Shader.to_string(), Constants });
    }
    Some(Found.Object)
}

pub fn flush() {
    let Ok(mut Guard) = State.lock() else { return };
    let Some(Current) = Guard.as_mut() else { return };
    let Pending = std::mem::take(&mut Current.Pending);
    let Idle: Vec<u64> = Current.Targets.iter().filter(|(_, Found)| Found.Used.elapsed() > IdleTime || !Found.alive()).map(|(Id, _)| *Id).collect();
    for Id in Idle {
        if let Some(Old) = Current.Targets.remove(&Id) {
            dropTarget(Old, Current.Gpu.as_mut());
        }
    }
    if Pending.is_empty() {
        return;
    }
    let Draws: Vec<Draw> = Pending
        .into_iter()
        .filter_map(|Item| {
            let Found = Current.Targets.get(&Item.Target)?;
            Some(Draw { Resource: Found.Resource.clone()?, Rtv: Found.Rtv?, Format: Found.Format, Width: Found.Width, Height: Found.Height, Shader: Item.Shader, Constants: Item.Constants })
        })
        .collect();
    if let Some(Gpu) = Current.Gpu.as_mut() {
        Gpu.render(&Draws);
    }
}

pub fn release(Id: u64) {
    let Ok(mut Guard) = State.lock() else { return };
    let Some(Current) = Guard.as_mut() else { return };
    if let Some(Old) = Current.Targets.remove(&Id) {
        dropTarget(Old, Current.Gpu.as_mut());
    }
}

pub fn problem() -> Option<String> {
    State.lock().ok().and_then(|Guard| Guard.as_ref().and_then(|Current| Current.Failed.clone()))
}
