use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use science_log::{CoreSource, Level, write as writeLog};

use crate::addresses::address;
use crate::detour::installDetour;
use crate::names::{FString, WideText, classOf};
use crate::reflect::findPropertyDeep;

const ClipXOffset: usize = 0x30;
const ClipYOffset: usize = 0x34;
const DrawColorOffset: usize = 0x38;
const SurfaceOffset: usize = 0x2E0;
const QuietLoad: u32 = 0x2 | 0x2000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub R: u8,
    pub G: u8,
    pub B: u8,
    pub A: u8,
}

impl Color {
    pub const fn hex(Value: u32) -> Color {
        Color { R: (Value >> 16) as u8, G: (Value >> 8) as u8, B: Value as u8, A: 255 }
    }

    pub const fn hexAlpha(Value: u32, A: u8) -> Color {
        Color { R: (Value >> 16) as u8, G: (Value >> 8) as u8, B: Value as u8, A }
    }

    pub fn fade(self, Amount: f32) -> Color {
        Color { A: (self.A as f32 * Amount.clamp(0.0, 1.0)) as u8, ..self }
    }

    pub fn linear(self) -> [f32; 4] {
        let channel = |Value: u8| {
            let Normal = Value as f32 / 255.0;
            if Normal <= 0.04045 { Normal / 12.92 } else { ((Normal + 0.055) / 1.055).powf(2.4) }
        };
        [channel(self.R), channel(self.G), channel(self.B), self.A as f32 / 255.0]
    }

    fn packed(self) -> u32 {
        ((self.A as u32) << 24) | ((self.R as u32) << 16) | ((self.G as u32) << 8) | self.B as u32
    }
}

type DrawTextFn = unsafe extern "system" fn(usize, usize, *const FString, f32, f32, f32, f32, *const u8) -> f32;
type TextSizeFn = unsafe extern "system" fn(usize, usize, *const FString, *mut f32, *mut f32, f32, f32);
type DrawTileFn = unsafe extern "system" fn(usize, f64, f64, f64, f64, f32, f32, f32, f32, *const [f32; 4], usize, bool);
type PostRenderFn = unsafe extern "system" fn(usize, usize);
type StaticObjectFn = unsafe extern "system" fn() -> usize;
type FindObjectFn = unsafe extern "system" fn(usize, usize, *const u16, bool) -> usize;
type LoadObjectFn = unsafe extern "system" fn(usize, usize, *const u16, *const u16, u32, usize, bool, usize) -> usize;

static RenderInfo: [u64; 16] = [0; 16];
static SizeOffset: AtomicUsize = AtomicUsize::new(0);

fn fontSizeSlot(Font: usize) -> Option<*mut i32> {
    if Font == 0 {
        return None;
    }
    let mut Offset = SizeOffset.load(Ordering::Relaxed);
    if Offset == 0 {
        Offset = findPropertyDeep(unsafe { classOf(Font) }, "LegacyFontSize").map(|Found| Found.Offset).unwrap_or(usize::MAX);
        SizeOffset.store(Offset, Ordering::Relaxed);
    }
    if Offset == usize::MAX { None } else { Some((Font + Offset) as *mut i32) }
}

struct SizedFont {
    Slot: Option<*mut i32>,
    Previous: i32,
    Residual: f32,
}

fn sizeFont(Font: usize, Scale: f32) -> SizedFont {
    let Some(Slot) = fontSizeSlot(Font) else { return SizedFont { Slot: None, Previous: 0, Residual: Scale } };
    let Previous = unsafe { *Slot };
    let Base = Previous.max(1);
    let Wanted = ((Base as f32 * Scale).round() as i32).clamp(1, 400);
    unsafe { *Slot = Wanted };
    SizedFont { Slot: Some(Slot), Previous, Residual: Scale * Base as f32 / Wanted as f32 }
}

impl Drop for SizedFont {
    fn drop(&mut self) {
        if let Some(Slot) = self.Slot {
            unsafe { *Slot = self.Previous };
        }
    }
}

pub struct Canvas {
    pub Object: usize,
    pub Surface: usize,
    pub Client: usize,
}

impl Canvas {
    pub fn size(&self) -> (f32, f32) {
        unsafe { (*((self.Object + ClipXOffset) as *const f32), *((self.Object + ClipYOffset) as *const f32)) }
    }

    pub fn image(&self, Texture: usize, X: f32, Y: f32, Width: f32, Height: f32, Coords: [f32; 4], Tint: Color) {
        let Draw = address("CanvasDrawTile");
        let Resource = crate::textures::textureResource(Texture);
        if Draw == 0 || Resource == 0 || Width <= 0.0 || Height <= 0.0 || Tint.A == 0 {
            return;
        }
        let Linear = Tint.linear();
        unsafe {
            let Call: DrawTileFn = std::mem::transmute(Draw);
            Call(self.Surface, X as f64, Y as f64, Width as f64, Height as f64, Coords[0], Coords[1], Coords[2], Coords[3], &Linear, Resource, true);
        }
    }

    pub fn imageRotated(&self, Texture: usize, X: f32, Y: f32, Width: f32, Height: f32, Coords: [f32; 4], Tint: Color, Degrees: f32) {
        if Texture == 0 || Width <= 0.0 || Height <= 0.0 || Tint.A == 0 {
            return;
        }
        crate::raw::callNamed(self.Object, "K2_DrawTexture", |Block| {
            Block.setPointer("RenderTexture", Texture);
            Block.setPair("ScreenPosition", X, Y);
            Block.setPair("ScreenSize", Width, Height);
            Block.setPair("CoordinatePosition", Coords[0], Coords[1]);
            Block.setPair("CoordinateSize", Coords[2] - Coords[0], Coords[3] - Coords[1]);
            Block.setColor("RenderColor", Tint.linear());
            Block.setByte("BlendMode", 2);
            Block.setFloat("Rotation", Degrees);
            Block.setPair("PivotPoint", 0.5, 0.5);
        });
    }

    pub fn material(&self, Material: usize, X: f32, Y: f32, Width: f32, Height: f32, Coords: [f32; 4], Degrees: f32) {
        if Material == 0 || Width <= 0.0 || Height <= 0.0 {
            return;
        }
        crate::raw::callNamed(self.Object, "K2_DrawMaterial", |Block| {
            Block.setPointer("RenderMaterial", Material);
            Block.setPair("ScreenPosition", X, Y);
            Block.setPair("ScreenSize", Width, Height);
            Block.setPair("CoordinatePosition", Coords[0], Coords[1]);
            Block.setPair("CoordinateSize", Coords[2] - Coords[0], Coords[3] - Coords[1]);
            Block.setFloat("Rotation", Degrees);
            Block.setPair("PivotPoint", 0.5, 0.5);
        });
    }

    pub fn fill(&self, X: f32, Y: f32, Width: f32, Height: f32, Paint: Color) {
        let Draw = address("CanvasDrawTile");
        if Draw == 0 || Width <= 0.0 || Height <= 0.0 || Paint.A == 0 {
            return;
        }
        let Linear = Paint.linear();
        unsafe {
            let Call: DrawTileFn = std::mem::transmute(Draw);
            Call(self.Surface, X as f64, Y as f64, Width as f64, Height as f64, 0.0, 0.0, 1.0, 1.0, &Linear, 0, true);
        }
    }

    pub fn text(&self, Font: usize, X: f32, Y: f32, Scale: f32, Paint: Color, Text: &str) {
        let Draw = address("CanvasDrawText");
        if Draw == 0 || Font == 0 || Text.is_empty() || Paint.A == 0 {
            return;
        }
        let Wide = WideText::new(Text);
        let Sized = sizeFont(Font, Scale);
        unsafe {
            *((self.Object + DrawColorOffset) as *mut u32) = Paint.packed();
            let Call: DrawTextFn = std::mem::transmute(Draw);
            Call(self.Object, Font, Wide.string(), X.round(), Y.round(), Sized.Residual, Sized.Residual, RenderInfo.as_ptr() as *const u8);
        }
        drop(Sized);
    }

    pub fn measure(&self, Font: usize, Scale: f32, Text: &str) -> (f32, f32) {
        let Measure = address("CanvasTextSize");
        if Measure == 0 || Font == 0 {
            return (0.0, 0.0);
        }
        let Wide = WideText::new(Text);
        let (mut Width, mut Height) = (0.0f32, 0.0f32);
        let Sized = sizeFont(Font, Scale);
        unsafe {
            let Call: TextSizeFn = std::mem::transmute(Measure);
            Call(self.Object, Font, Wide.string(), &mut Width, &mut Height, Sized.Residual, Sized.Residual);
        }
        drop(Sized);
        (Width, Height)
    }
}

static Trampoline: AtomicUsize = AtomicUsize::new(0);
static Painter: OnceLock<fn(&Canvas)> = OnceLock::new();
static Broken: AtomicBool = AtomicBool::new(false);

static ViewportOffset: AtomicUsize = AtomicUsize::new(0);

fn gameViewport() -> usize {
    let Holder = address("GEngine");
    if Holder == 0 {
        return 0;
    }
    let Engine = unsafe { *(Holder as *const usize) };
    if Engine == 0 {
        return 0;
    }
    let mut Offset = ViewportOffset.load(Ordering::Relaxed);
    if Offset == 0 {
        Offset = findPropertyDeep(unsafe { classOf(Engine) }, "GameViewport").map(|Found| Found.Offset).unwrap_or(0);
        if Offset == 0 {
            return 0;
        }
        ViewportOffset.store(Offset, Ordering::Relaxed);
    }
    unsafe { *((Engine + Offset) as *const usize) }
}

unsafe extern "system" fn postRenderDetour(Client: usize, CanvasObject: usize) {
    let Original = Trampoline.load(Ordering::SeqCst);
    if Original != 0 {
        unsafe {
            let Call: PostRenderFn = std::mem::transmute(Original);
            Call(Client, CanvasObject);
        }
    }
    if Client == 0 || Client != gameViewport() {
        return;
    }
    crate::gamethread::drainGameThread();
    if CanvasObject < 0x10000 || Broken.load(Ordering::Relaxed) {
        return;
    }
    let Surface = unsafe { *((CanvasObject + SurfaceOffset) as *const usize) };
    if Surface == 0 {
        return;
    }
    let Some(Paint) = Painter.get() else { return };
    let Target = Canvas { Object: CanvasObject, Surface, Client };
    if catch_unwind(AssertUnwindSafe(|| Paint(&Target))).is_err() {
        Broken.store(true, Ordering::Relaxed);
        writeLog(CoreSource, Level::Error, "the overlay panicked while drawing; drawing is off until restart");
    }
}

pub fn installDrawHook(Paint: fn(&Canvas)) -> Result<(), String> {
    for Needed in ["PostRender", "CanvasDrawText", "CanvasTextSize", "CanvasDrawTile"] {
        if address(Needed) == 0 {
            return Err(format!("{Needed} is not in this build"));
        }
    }
    let _ = Painter.set(Paint);
    unsafe { installDetour(address("PostRender"), postRenderDetour as *const () as usize, &Trampoline) }
}

pub fn fontClass() -> usize {
    engineClass("FontClass")
}

pub fn engineClass(Key: &str) -> usize {
    let Getter = address(Key);
    if Getter == 0 {
        return 0;
    }
    unsafe {
        let Call: StaticObjectFn = std::mem::transmute(Getter);
        Call()
    }
}

pub fn engineFont(Key: &str) -> usize {
    let Getter = address(Key);
    if Getter == 0 {
        return 0;
    }
    unsafe {
        let Call: StaticObjectFn = std::mem::transmute(Getter);
        Call()
    }
}

pub fn loadObject(Class: usize, Path: &str) -> usize {
    let Load = address("StaticLoadObject");
    if Load == 0 || Class == 0 {
        return 0;
    }
    let Wide = WideText::new(Path);
    unsafe {
        let Call: LoadObjectFn = std::mem::transmute(Load);
        Call(Class, 0, Wide.chars(), std::ptr::null(), QuietLoad, 0, true, 0)
    }
}

pub fn findObject(Class: usize, Path: &str) -> usize {
    let Find = address("StaticFindObject");
    if Find == 0 || Class == 0 {
        return 0;
    }
    let Wide = WideText::new(Path);
    unsafe {
        let Call: FindObjectFn = std::mem::transmute(Find);
        Call(Class, 0, Wide.chars(), false)
    }
}
