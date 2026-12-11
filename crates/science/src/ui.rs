use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::abi::{self, Text};
use crate::{link, reportPanic};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color {
    pub R: f32,
    pub G: f32,
    pub B: f32,
    pub A: f32,
}

impl Color {
    pub const White: Color = Color { R: 1.0, G: 1.0, B: 1.0, A: 1.0 };
    pub const Black: Color = Color { R: 0.0, G: 0.0, B: 0.0, A: 1.0 };
    pub const Clear: Color = Color { R: 0.0, G: 0.0, B: 0.0, A: 0.0 };

    pub const fn rgba(R: f32, G: f32, B: f32, A: f32) -> Color {
        Color { R, G, B, A }
    }

    pub const fn hex(Value: u32) -> Color {
        Color { R: ((Value >> 16) & 0xFF) as f32 / 255.0, G: ((Value >> 8) & 0xFF) as f32 / 255.0, B: (Value & 0xFF) as f32 / 255.0, A: 1.0 }
    }

    pub const fn alpha(self, A: f32) -> Color {
        Color { R: self.R, G: self.G, B: self.B, A }
    }

    pub(crate) fn values(self) -> [f32; 4] {
        [self.R, self.G, self.B, self.A]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    fn code(self) -> u32 {
        match self {
            Anchor::TopLeft => abi::AnchorTopLeft,
            Anchor::Top => abi::AnchorTop,
            Anchor::TopRight => abi::AnchorTopRight,
            Anchor::Left => abi::AnchorLeft,
            Anchor::Center => abi::AnchorCenter,
            Anchor::Right => abi::AnchorRight,
            Anchor::BottomLeft => abi::AnchorBottomLeft,
            Anchor::Bottom => abi::AnchorBottom,
            Anchor::BottomRight => abi::AnchorBottomRight,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Start,
    Center,
    End,
}

impl Align {
    fn code(self) -> f32 {
        match self {
            Align::Start => 0.0,
            Align::Center => 1.0,
            Align::End => 2.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font<'a> {
    Roboto,
    Mono,
    Game(&'a str),
    Mod(&'a str),
}

impl Font<'_> {
    fn reference(self) -> String {
        match self {
            Font::Roboto => "engine:roboto".into(),
            Font::Mono => "engine:mono".into(),
            Font::Game(Path) => Path.to_string(),
            Font::Mod(Path) => format!("mod:{Path}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Image<'a> {
    Game(&'a str),
    Mod(&'a str),
}

impl Image<'_> {
    pub(crate) fn reference(self) -> String {
        match self {
            Image::Game(Path) => Path.to_string(),
            Image::Mod(Path) => format!("mod:{Path}"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UiEvent {
    HoverStart,
    HoverEnd,
    Press(u8),
    Release(u8),
    Click(u8),
}

fn set(Target: u64, Property: u32, Values: &[f32], Value: &str) -> bool {
    let Some(Link) = link() else { return false };
    unsafe { (Link.Table.uiSet)(Link.Handle, Target, Property, Values.as_ptr(), Values.len(), Text::from(Value)) }
}

fn get(Target: u64, Property: u32) -> Vec<f32> {
    let Some(Link) = link() else { return Vec::new() };
    let mut Out = [0.0f32; 16];
    let Count = unsafe { (Link.Table.uiGet)(Link.Handle, Target, Property, Out.as_mut_ptr(), Out.len()) };
    Out[..Count.min(Out.len())].to_vec()
}

fn create(Parent: u64, Kind: u32, Name: &str) -> Element {
    let Some(Link) = link() else { return Element(0) };
    Element(unsafe { (Link.Table.uiCreateElement)(Link.Handle, Parent, Kind, Text::from(Name)) })
}

unsafe extern "C" fn runUi(UserData: *mut c_void, _Target: u64, Event: u32, Value: f32) {
    if Event == abi::EventDestroyed {
        drop(unsafe { Box::from_raw(UserData as *mut Box<dyn Fn(UiEvent) + Send + Sync>) });
        return;
    }
    let Handler = unsafe { &*(UserData as *const Box<dyn Fn(UiEvent) + Send + Sync>) };
    let Button = Value as u8;
    let Converted = match Event {
        abi::EventHoverStart => UiEvent::HoverStart,
        abi::EventHoverEnd => UiEvent::HoverEnd,
        abi::EventPress => UiEvent::Press(Button),
        abi::EventRelease => UiEvent::Release(Button),
        _ => UiEvent::Click(Button),
    };
    if let Err(Payload) = catch_unwind(AssertUnwindSafe(|| Handler(Converted))) {
        reportPanic(Payload.as_ref());
    }
}

pub fn panel(Name: &str) -> Panel {
    let Some(Link) = link() else { return Panel(0) };
    Panel(unsafe { (Link.Table.uiCreatePanel)(Link.Handle, Text::from(Name)) })
}

pub fn clear() {
    if let Some(Link) = link() {
        unsafe { (Link.Table.uiDestroy)(Link.Handle, 0) };
    }
}

pub fn screen() -> (f32, f32, f32) {
    let Some(Link) = link() else { return (1920.0, 1080.0, 1.0) };
    let mut Out = [1920.0f32, 1080.0, 1.0];
    unsafe { (Link.Table.uiScreen)(Out.as_mut_ptr()) };
    (Out[0], Out[1], Out[2])
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Panel(pub u64);

impl Panel {
    pub fn show(self) -> Panel {
        self.visible(true)
    }

    pub fn hide(self) -> Panel {
        self.visible(false)
    }

    pub fn toggle(self) -> Panel {
        self.visible(!self.isVisible())
    }

    pub fn visible(self, On: bool) -> Panel {
        set(self.0, abi::PropVisible, &[On as u8 as f32], "");
        self
    }

    pub fn isVisible(self) -> bool {
        get(self.0, abi::PropVisible).first().map(|Value| *Value >= 0.5).unwrap_or(false)
    }

    pub fn anchor(self, Chosen: Anchor) -> Panel {
        set(self.0, abi::PropAnchor, &[Chosen.code() as f32], "");
        self
    }

    pub fn position(self, X: f32, Y: f32) -> Panel {
        set(self.0, abi::PropPosition, &[X, Y], "");
        self
    }

    pub fn size(self, Width: f32, Height: f32) -> Panel {
        set(self.0, abi::PropSize, &[Width, Height], "");
        self
    }

    pub fn scale(self, Value: f32) -> Panel {
        set(self.0, abi::PropScale, &[Value], "");
        self
    }

    pub fn alpha(self, Value: f32) -> Panel {
        set(self.0, abi::PropAlpha, &[Value], "");
        self
    }

    pub fn layer(self, Value: i32) -> Panel {
        set(self.0, abi::PropLayer, &[Value as f32], "");
        self
    }

    pub fn cursor(self, On: bool) -> Panel {
        set(self.0, abi::PropCursor, &[On as u8 as f32], "");
        self
    }

    pub fn rect(self, Name: &str) -> Element {
        create(self.0, abi::ElementRect, Name)
    }

    pub fn image(self, Name: &str, Source: Image) -> Element {
        create(self.0, abi::ElementImage, Name).image(Source)
    }

    pub fn text(self, Name: &str, Content: &str) -> Element {
        create(self.0, abi::ElementText, Name).text(Content)
    }

    pub fn material(self, Name: &str, Path: &str) -> Element {
        create(self.0, abi::ElementMaterial, Name).material(Path)
    }

    pub fn shader(self, Name: &str, Shader: &str) -> Element {
        create(self.0, abi::ElementShader, Name).shader(Shader)
    }

    pub fn effect(self, Name: &str, Shader: &str) -> Element {
        create(self.0, abi::ElementEffect, Name).shader(Shader).bounds(0.0, 0.0, 0.0, 0.0)
    }

    pub fn destroy(self) {
        if let Some(Link) = link() {
            unsafe { (Link.Table.uiDestroy)(Link.Handle, self.0) };
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Element(pub u64);

impl Element {
    pub fn visible(self, On: bool) -> Element {
        set(self.0, abi::PropVisible, &[On as u8 as f32], "");
        self
    }

    pub fn show(self) -> Element {
        self.visible(true)
    }

    pub fn hide(self) -> Element {
        self.visible(false)
    }

    pub fn position(self, X: f32, Y: f32) -> Element {
        set(self.0, abi::PropPosition, &[X, Y], "");
        self
    }

    pub fn size(self, Width: f32, Height: f32) -> Element {
        set(self.0, abi::PropSize, &[Width, Height], "");
        self
    }

    pub fn bounds(self, X: f32, Y: f32, Width: f32, Height: f32) -> Element {
        self.position(X, Y).size(Width, Height)
    }

    pub fn color(self, Value: Color) -> Element {
        set(self.0, abi::PropColor, &Value.values(), "");
        self
    }

    pub fn rotation(self, Degrees: f32) -> Element {
        set(self.0, abi::PropRotation, &[Degrees], "");
        self
    }

    pub fn interactive(self, On: bool) -> Element {
        set(self.0, abi::PropInteractive, &[On as u8 as f32], "");
        self
    }

    pub fn on(self, Handler: impl Fn(UiEvent) + Send + Sync + 'static) -> Element {
        let Some(Link) = link() else { return self };
        let Boxed: Box<dyn Fn(UiEvent) + Send + Sync> = Box::new(Handler);
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        unsafe { (Link.Table.uiOnEvent)(Link.Handle, self.0, runUi, UserData) };
        self.interactive(true)
    }

    pub fn onClick(self, Handler: impl Fn() + Send + Sync + 'static) -> Element {
        self.on(move |Event| {
            if Event == UiEvent::Click(0) {
                Handler();
            }
        })
    }

    pub fn radius(self, Value: f32) -> Element {
        set(self.0, abi::PropRadius, &[Value], "");
        self
    }

    pub fn border(self, Width: f32, Edge: Color) -> Element {
        let [R, G, B, A] = Edge.values();
        set(self.0, abi::PropBorder, &[Width, R, G, B, A], "");
        self
    }

    pub fn gradient(self, Start: Color, End: Color, Vertical: bool) -> Element {
        let mut Values = Start.values().to_vec();
        Values.extend_from_slice(&End.values());
        Values.push(Vertical as u8 as f32);
        set(self.0, abi::PropGradient, &Values, "");
        self
    }

    pub fn noGradient(self) -> Element {
        set(self.0, abi::PropGradient, &[], "");
        self
    }

    pub fn shadow(self, Shade: Color, Blur: f32, OffsetX: f32, OffsetY: f32) -> Element {
        let [R, G, B, A] = Shade.values();
        set(self.0, abi::PropShadow, &[R, G, B, A, Blur, OffsetX, OffsetY], "");
        self
    }

    pub fn noShadow(self) -> Element {
        set(self.0, abi::PropShadow, &[], "");
        self
    }

    pub fn text(self, Content: &str) -> Element {
        set(self.0, abi::PropText, &[], Content);
        self
    }

    pub fn font(self, Chosen: Font) -> Element {
        set(self.0, abi::PropFont, &[], &Chosen.reference());
        self
    }

    pub fn fontSize(self, Value: f32) -> Element {
        set(self.0, abi::PropFontSize, &[Value], "");
        self
    }

    pub fn align(self, Horizontal: Align, Vertical: Align) -> Element {
        set(self.0, abi::PropAlign, &[Horizontal.code(), Vertical.code()], "");
        self
    }

    pub fn textShadow(self, Shade: Color, OffsetX: f32, OffsetY: f32) -> Element {
        let [R, G, B, A] = Shade.values();
        set(self.0, abi::PropTextShadow, &[R, G, B, A, OffsetX, OffsetY], "");
        self
    }

    pub fn outline(self, Edge: Color, Width: f32) -> Element {
        let [R, G, B, A] = Edge.values();
        set(self.0, abi::PropOutline, &[R, G, B, A, Width], "");
        self
    }

    pub fn image(self, Source: Image) -> Element {
        set(self.0, abi::PropImage, &[], &Source.reference());
        self
    }

    pub fn coords(self, Left: f32, Top: f32, Right: f32, Bottom: f32) -> Element {
        set(self.0, abi::PropCoords, &[Left, Top, Right, Bottom], "");
        self
    }

    pub fn pixelated(self, On: bool) -> Element {
        set(self.0, abi::PropPixelated, &[On as u8 as f32], "");
        self
    }

    pub fn material(self, Path: &str) -> Element {
        set(self.0, abi::PropMaterial, &[], Path);
        self
    }

    pub fn scalar(self, Name: &str, Value: f32) -> Element {
        set(self.0, abi::PropMaterialScalar, &[Value], Name);
        self
    }

    pub fn vector(self, Name: &str, Value: Color) -> Element {
        set(self.0, abi::PropMaterialVector, &Value.values(), Name);
        self
    }

    pub fn textureParam(self, Name: &str, Source: Image) -> Element {
        set(self.0, abi::PropMaterialTexture, &[], &format!("{Name}={}", Source.reference()));
        self
    }

    pub fn shader(self, Shader: &str) -> Element {
        set(self.0, abi::PropShader, &[], &format!("mod:{Shader}"));
        self
    }

    pub fn param(self, Index: usize, Values: [f32; 4]) -> Element {
        set(self.0, abi::PropShaderParam, &[Index as f32, Values[0], Values[1], Values[2], Values[3]], "");
        self
    }

    pub fn paramColor(self, Index: usize, Value: Color) -> Element {
        self.param(Index, Value.values())
    }

    pub fn texture(self, Index: usize, Source: Image) -> Element {
        set(self.0, abi::PropShaderTexture, &[Index as f32], &Source.reference());
        self
    }

    pub fn noTexture(self, Index: usize) -> Element {
        set(self.0, abi::PropShaderTexture, &[Index as f32], "");
        self
    }

    pub fn textureObject(self) -> Option<crate::engine::Object> {
        let Found = link().map(|Link| unsafe { (Link.Table.uiObject)(Link.Handle, self.0) }).unwrap_or(0);
        if Found == 0 { None } else { Some(crate::engine::Object(Found)) }
    }

    pub fn isHovered(self) -> bool {
        get(self.0, abi::PropHovered).first().map(|Value| *Value >= 0.5).unwrap_or(false)
    }

    pub fn textSize(self) -> (f32, f32) {
        let Found = get(self.0, abi::PropTextSize);
        (Found.first().copied().unwrap_or(0.0), Found.get(1).copied().unwrap_or(0.0))
    }

    pub fn destroy(self) {
        if let Some(Link) = link() {
            unsafe { (Link.Table.uiDestroy)(Link.Handle, self.0) };
        }
    }
}

static TexturePanel: std::sync::OnceLock<Panel> = std::sync::OnceLock::new();

pub fn shaderTexture(Name: &str, Shader: &str, Width: u32, Height: u32) -> Element {
    let Holder = *TexturePanel.get_or_init(|| panel("science-shader-textures"));
    create(Holder.0, abi::ElementTexture, Name).shader(Shader).size(Width as f32, Height as f32)
}
