#![cfg(windows)]
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

mod assets;
pub mod bundle;
mod effects;
mod fonts;
mod input;
mod render;

use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use science::abi::{self, UiHandler};
use science_engine::Color;

pub use input::pointer;
pub use render::frame;

pub struct Opaque(pub *mut c_void);
unsafe impl Send for Opaque {}
unsafe impl Sync for Opaque {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Rect,
    Image,
    Text,
    Material,
    Shader,
    Effect,
    Texture,
}

#[derive(Clone)]
pub struct Panel {
    pub Id: u64,
    pub Owner: String,
    pub Name: String,
    pub Visible: bool,
    pub Anchor: u32,
    pub X: f32,
    pub Y: f32,
    pub Width: f32,
    pub Height: f32,
    pub Scale: f32,
    pub Alpha: f32,
    pub Layer: i32,
    pub Cursor: bool,
    pub Order: u64,
}

#[derive(Clone)]
pub struct Element {
    pub Id: u64,
    pub Panel: u64,
    pub Owner: String,
    pub Name: String,
    pub Kind: Kind,
    pub Visible: bool,
    pub X: f32,
    pub Y: f32,
    pub Width: f32,
    pub Height: f32,
    pub Paint: Color,
    pub Rotation: f32,
    pub Interactive: bool,
    pub Hovered: bool,
    pub Pressed: [bool; 3],
    pub Radius: f32,
    pub BorderWidth: f32,
    pub BorderColor: Color,
    pub Gradient: Option<(Color, Color, bool)>,
    pub Shadow: Option<(Color, f32, f32, f32)>,
    pub Image: String,
    pub Coords: [f32; 4],
    pub Pixelated: bool,
    pub Text: String,
    pub Font: String,
    pub FontSize: f32,
    pub Align: (u8, u8),
    pub TextShadow: Option<(Color, f32, f32)>,
    pub Outline: Option<(Color, f32)>,
    pub Material: String,
    pub Scalars: Vec<(String, f32)>,
    pub Vectors: Vec<(String, [f32; 4])>,
    pub Textures: Vec<(String, String)>,
    pub MaterialVersion: u64,
    pub AppliedVersion: u64,
    pub Instance: usize,
    pub InstanceIndex: i32,
    pub InstanceOwned: bool,
    pub Shader: String,
    pub ShaderParams: [[f32; 4]; 8],
    pub ShaderTextures: [String; 4],
    pub Handlers: Vec<(UiHandler, Arc<Opaque>)>,
    pub ScreenRect: [f32; 4],
    pub MeasuredText: (f32, f32),
}

pub struct Model {
    pub Panels: Vec<Panel>,
    pub Elements: Vec<Element>,
}

pub static State: Mutex<Model> = Mutex::new(Model { Panels: Vec::new(), Elements: Vec::new() });
static NextId: AtomicU64 = AtomicU64::new(1);

fn colorFrom(Values: &[f32]) -> Color {
    let channel = |Index: usize, Default: f32| (Values.get(Index).copied().unwrap_or(Default).clamp(0.0, 1.0) * 255.0).round() as u8;
    Color { R: channel(0, 1.0), G: channel(1, 1.0), B: channel(2, 1.0), A: channel(3, 1.0) }
}

fn colorValues(Value: Color) -> [f32; 4] {
    [Value.R as f32 / 255.0, Value.G as f32 / 255.0, Value.B as f32 / 255.0, Value.A as f32 / 255.0]
}

pub fn registerBundle(Owner: &str, File: &std::path::Path) -> Result<usize, String> {
    bundle::register(Owner, File)
}

pub fn registerImage(Owner: &str, Path: &str, Data: Vec<u8>) {
    bundle::registerMemory(Owner, Path, Data);
}

pub fn textureObject(Owner: &str, Target: u64) -> usize {
    let Found = State.lock().ok().and_then(|Model| Model.Elements.iter().find(|Item| Item.Id == Target && Item.Owner == Owner && Item.Kind == Kind::Texture).cloned());
    let Some(Item) = Found else { return 0 };
    match render::textureOf(Target) {
        0 => render::drawTexture(&Item, render::screenPixels()),
        Known => Known,
    }
}

pub fn imageObject(Owner: &str, Image: &str) -> usize {
    assets::texture(&resolveRef(Owner, Image), false).map(|Found| Found.Object).unwrap_or(0)
}

pub fn shaderKey(Owner: &str, Name: &str) -> String {
    format!("mod:{Owner}:{}", Name.replace('\\', "/").trim_start_matches('/')).to_ascii_lowercase()
}

pub fn bundleShaders(Owner: &str) -> Vec<(String, String)> {
    bundle::paths(Owner)
        .into_iter()
        .filter(|Path| Path.ends_with(".hlsl"))
        .filter_map(|Path| bundle::entry(Owner, &Path).map(|Bytes| (Path, String::from_utf8_lossy(&Bytes).into_owned())))
        .collect()
}

pub fn createPanel(Owner: &str, Name: &str) -> u64 {
    let Id = NextId.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut Model) = State.lock() {
        Model.Panels.push(Panel {
            Id,
            Owner: Owner.to_string(),
            Name: Name.to_string(),
            Visible: false,
            Anchor: abi::AnchorTopLeft,
            X: 0.0,
            Y: 0.0,
            Width: 400.0,
            Height: 300.0,
            Scale: 1.0,
            Alpha: 1.0,
            Layer: 0,
            Cursor: false,
            Order: Id,
        });
    }
    Id
}

pub fn createElement(Owner: &str, Panel: u64, KindCode: u32, Name: &str) -> u64 {
    let Kind = match KindCode {
        abi::ElementImage => Kind::Image,
        abi::ElementText => Kind::Text,
        abi::ElementMaterial => Kind::Material,
        abi::ElementShader => Kind::Shader,
        abi::ElementEffect => Kind::Effect,
        abi::ElementTexture => Kind::Texture,
        _ => Kind::Rect,
    };
    let Ok(mut Model) = State.lock() else { return 0 };
    if !Model.Panels.iter().any(|Found| Found.Id == Panel && Found.Owner == Owner) {
        return 0;
    }
    let Id = NextId.fetch_add(1, Ordering::Relaxed);
    Model.Elements.push(Element {
        Id,
        Panel,
        Owner: Owner.to_string(),
        Name: Name.to_string(),
        Kind,
        Visible: true,
        X: 0.0,
        Y: 0.0,
        Width: 100.0,
        Height: if Kind == Kind::Text { 24.0 } else { 100.0 },
        Paint: if Kind == Kind::Rect { Color::hexAlpha(0x0B0F14, 230) } else { Color::hex(0xFFFFFF) },
        Rotation: 0.0,
        Interactive: false,
        Hovered: false,
        Pressed: [false; 3],
        Radius: 0.0,
        BorderWidth: 0.0,
        BorderColor: Color::hex(0xFFFFFF),
        Gradient: None,
        Shadow: None,
        Image: String::new(),
        Coords: [0.0, 0.0, 1.0, 1.0],
        Pixelated: false,
        Text: String::new(),
        Font: "engine:roboto".to_string(),
        FontSize: 20.0,
        Align: (0, 0),
        TextShadow: None,
        Outline: None,
        Material: String::new(),
        Shader: String::new(),
        ShaderParams: [[0.0; 4]; 8],
        ShaderTextures: Default::default(),
        Scalars: Vec::new(),
        Vectors: Vec::new(),
        Textures: Vec::new(),
        MaterialVersion: 1,
        AppliedVersion: 0,
        Instance: 0,
        InstanceIndex: -1,
        InstanceOwned: false,
        Handlers: Vec::new(),
        ScreenRect: [0.0; 4],
        MeasuredText: (0.0, 0.0),
    });
    Id
}

fn release(Removed: Vec<Element>) {
    for Item in Removed {
        if matches!(Item.Kind, Kind::Shader | Kind::Effect | Kind::Texture) {
            science_shader::release(Item.Id);
        }
        if Item.InstanceOwned && Item.Instance != 0 && science_engine::isAlive(Item.Instance, Item.InstanceIndex) {
            science_engine::removeFromRoot(Item.Instance);
        }
        for (Run, Data) in &Item.Handlers {
            science_log::withSource(&Item.Owner, || unsafe { Run(Data.0, Item.Id, abi::EventDestroyed, 0.0) });
        }
    }
}

pub fn destroy(Owner: &str, Target: u64) -> bool {
    let Removed: Vec<Element> = {
        let Ok(mut Model) = State.lock() else { return false };
        let Everything = Target == 0;
        let Panels: Vec<u64> = Model.Panels.iter().filter(|Found| Found.Owner == Owner && (Everything || Found.Id == Target)).map(|Found| Found.Id).collect();
        let Doomed = |Item: &Element| Item.Owner == Owner && (Everything || Item.Id == Target || Panels.contains(&Item.Panel));
        let Removed: Vec<Element> = Model.Elements.iter().filter(|Item| Doomed(Item)).cloned().collect();
        let Before = Model.Panels.len() + Model.Elements.len();
        Model.Elements.retain(|Item| !Doomed(Item));
        Model.Panels.retain(|Found| !Panels.contains(&Found.Id));
        if Before == Model.Panels.len() + Model.Elements.len() {
            return false;
        }
        Removed
    };
    release(Removed);
    true
}

pub fn removeOwner(Owner: &str) {
    destroy(Owner, 0);
    assets::releaseOwner(Owner);
}

fn resolveRef(Owner: &str, Value: &str) -> String {
    match Value.strip_prefix("mod:") {
        Some(Rest) => format!("mod:{Owner}:{Rest}"),
        None => Value.to_string(),
    }
}

pub fn set(Owner: &str, Target: u64, Property: u32, Values: &[f32], Value: &str) -> bool {
    let Ok(mut Model) = State.lock() else { return false };
    let flag = |Index: usize| Values.get(Index).copied().unwrap_or(0.0) >= 0.5;
    let number = |Index: usize, Default: f32| Values.get(Index).copied().unwrap_or(Default);
    if let Some(Found) = Model.Panels.iter_mut().find(|Found| Found.Id == Target && Found.Owner == Owner) {
        match Property {
            abi::PropVisible => Found.Visible = flag(0),
            abi::PropPosition => {
                Found.X = number(0, Found.X);
                Found.Y = number(1, Found.Y);
            }
            abi::PropSize => {
                Found.Width = number(0, Found.Width).max(0.0);
                Found.Height = number(1, Found.Height).max(0.0);
            }
            abi::PropAnchor => Found.Anchor = number(0, 0.0) as u32,
            abi::PropScale => Found.Scale = number(0, 1.0).clamp(0.05, 20.0),
            abi::PropAlpha => Found.Alpha = number(0, 1.0).clamp(0.0, 1.0),
            abi::PropLayer => Found.Layer = number(0, 0.0) as i32,
            abi::PropCursor => Found.Cursor = flag(0),
            _ => return false,
        }
        return true;
    }
    let Some(Found) = Model.Elements.iter_mut().find(|Found| Found.Id == Target && Found.Owner == Owner) else { return false };
    match Property {
        abi::PropVisible => Found.Visible = flag(0),
        abi::PropPosition => {
            Found.X = number(0, Found.X);
            Found.Y = number(1, Found.Y);
        }
        abi::PropSize => {
            Found.Width = number(0, Found.Width).max(0.0);
            Found.Height = number(1, Found.Height).max(0.0);
        }
        abi::PropColor => Found.Paint = colorFrom(Values),
        abi::PropRotation => Found.Rotation = number(0, 0.0),
        abi::PropInteractive => Found.Interactive = flag(0),
        abi::PropText => Found.Text = Value.to_string(),
        abi::PropFont => Found.Font = resolveRef(Owner, Value),
        abi::PropFontSize => Found.FontSize = number(0, 20.0).clamp(4.0, 400.0),
        abi::PropAlign => Found.Align = (number(0, 0.0) as u8, number(1, 0.0) as u8),
        abi::PropTextShadow => Found.TextShadow = if Values.is_empty() { None } else { Some((colorFrom(&Values[..4.min(Values.len())]), number(4, 2.0), number(5, 2.0))) },
        abi::PropOutline => Found.Outline = if Values.is_empty() { None } else { Some((colorFrom(&Values[..4.min(Values.len())]), number(4, 1.0))) },
        abi::PropImage => Found.Image = resolveRef(Owner, Value),
        abi::PropCoords => Found.Coords = [number(0, 0.0), number(1, 0.0), number(2, 1.0), number(3, 1.0)],
        abi::PropPixelated => Found.Pixelated = flag(0),
        abi::PropRadius => Found.Radius = number(0, 0.0).max(0.0),
        abi::PropBorder => {
            Found.BorderWidth = number(0, 0.0).max(0.0);
            if Values.len() >= 5 {
                Found.BorderColor = colorFrom(&Values[1..5]);
            }
        }
        abi::PropGradient => {
            Found.Gradient = if Values.len() >= 8 { Some((colorFrom(&Values[0..4]), colorFrom(&Values[4..8]), number(8, 1.0) >= 0.5)) } else { None };
        }
        abi::PropShadow => {
            Found.Shadow = if Values.len() >= 4 { Some((colorFrom(&Values[0..4]), number(4, 12.0), number(5, 0.0), number(6, 4.0))) } else { None };
        }
        abi::PropShader => {
            Found.Shader = match Value.strip_prefix("mod:") {
                Some(Path) => shaderKey(Owner, Path),
                None => shaderKey(Owner, Value),
            };
        }
        abi::PropShaderParam => {
            let Index = number(0, -1.0);
            if !(0.0..8.0).contains(&Index) {
                return false;
            }
            Found.ShaderParams[Index as usize] = [number(1, 0.0), number(2, 0.0), number(3, 0.0), number(4, 0.0)];
        }
        abi::PropShaderTexture => {
            let Index = number(0, -1.0);
            if !(0.0..4.0).contains(&Index) {
                return false;
            }
            Found.ShaderTextures[Index as usize] = if Value.is_empty() { String::new() } else { resolveRef(Owner, Value) };
        }
        abi::PropMaterial => {
            Found.Material = Value.to_string();
            Found.Instance = 0;
            Found.MaterialVersion += 1;
        }
        abi::PropMaterialScalar => {
            Found.Scalars.retain(|(Name, _)| Name != Value);
            Found.Scalars.push((Value.to_string(), number(0, 0.0)));
            Found.MaterialVersion += 1;
        }
        abi::PropMaterialVector => {
            Found.Vectors.retain(|(Name, _)| Name != Value);
            Found.Vectors.push((Value.to_string(), [number(0, 1.0), number(1, 1.0), number(2, 1.0), number(3, 1.0)]));
            Found.MaterialVersion += 1;
        }
        abi::PropMaterialTexture => {
            if let Some((Name, Image)) = Value.split_once('=') {
                Found.Textures.retain(|(Existing, _)| Existing != Name);
                Found.Textures.push((Name.to_string(), resolveRef(Owner, Image)));
                Found.MaterialVersion += 1;
            }
        }
        _ => return false,
    }
    true
}

pub fn get(Owner: &str, Target: u64, Property: u32) -> Vec<f32> {
    let Ok(Model) = State.lock() else { return Vec::new() };
    if let Some(Found) = Model.Panels.iter().find(|Found| Found.Id == Target && Found.Owner == Owner) {
        return match Property {
            abi::PropVisible => vec![if Found.Visible { 1.0 } else { 0.0 }],
            abi::PropPosition => vec![Found.X, Found.Y],
            abi::PropSize => vec![Found.Width, Found.Height],
            abi::PropScale => vec![Found.Scale],
            abi::PropAlpha => vec![Found.Alpha],
            _ => Vec::new(),
        };
    }
    let Some(Found) = Model.Elements.iter().find(|Found| Found.Id == Target && Found.Owner == Owner) else { return Vec::new() };
    match Property {
        abi::PropVisible => vec![if Found.Visible { 1.0 } else { 0.0 }],
        abi::PropPosition => vec![Found.X, Found.Y],
        abi::PropSize => vec![Found.Width, Found.Height],
        abi::PropColor => colorValues(Found.Paint).to_vec(),
        abi::PropRotation => vec![Found.Rotation],
        abi::PropHovered => vec![if Found.Hovered { 1.0 } else { 0.0 }],
        abi::PropTextSize => vec![Found.MeasuredText.0, Found.MeasuredText.1],
        _ => Vec::new(),
    }
}

pub fn onEvent(Owner: &str, Target: u64, Run: UiHandler, UserData: *mut c_void) -> bool {
    let Ok(mut Model) = State.lock() else { return false };
    let Some(Found) = Model.Elements.iter_mut().find(|Found| Found.Id == Target && Found.Owner == Owner) else { return false };
    Found.Handlers.push((Run, Arc::new(Opaque(UserData))));
    true
}

pub fn screen() -> [f32; 3] {
    render::screenUnits()
}
