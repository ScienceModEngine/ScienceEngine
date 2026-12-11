use std::collections::HashSet;
use std::sync::Mutex;

use science_engine::{
    Canvas, Color, addToRoot, address, classOf, createMaterialInstance, engineClass, findObject, findPropertyDeep, isAlive, loadObject, objectIndex, setMaterialScalar, setMaterialTexture, setMaterialVector,
};
use science_log::warn as writeWarn;

use crate::assets::{Texture, generated, texture};
use crate::effects::{Slice, ramp, rounded, shadow};
use crate::{Element, Kind, Panel, State, fonts, input};

static Screen: Mutex<[f32; 3]> = Mutex::new([1920.0, 1080.0, 1.0]);
static Started: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
static Refused: Mutex<Option<HashSet<String>>> = Mutex::new(None);

const DomainUi: u8 = 5;

type RenderProxyFn = unsafe extern "system" fn(usize) -> usize;

fn baseMaterial(Object: usize) -> usize {
    let MaterialClass = engineClass("MaterialClass");
    let mut Current = Object;
    for _ in 0..8 {
        if Current == 0 || MaterialClass == 0 {
            return 0;
        }
        let Class = unsafe { classOf(Current) };
        if Class == MaterialClass {
            return Current;
        }
        let Some(Parent) = findPropertyDeep(Class, "Parent") else { return 0 };
        Current = unsafe { *((Current + Parent.Offset) as *const usize) };
    }
    0
}

fn materialProblem(Object: usize) -> Option<&'static str> {
    let Base = baseMaterial(Object);
    if Base == 0 {
        return Some("its base material was not found");
    }
    if let Some(Domain) = findPropertyDeep(unsafe { classOf(Base) }, "MaterialDomain")
        && unsafe { *((Base + Domain.Offset) as *const u8) } == DomainUi
    {
        return Some("it is a UI-domain material, which the screen canvas cannot draw; use a Surface-domain material");
    }
    None
}

fn renderReady(Object: usize) -> bool {
    let Key = if unsafe { classOf(Object) } == engineClass("MaterialClass") { "MaterialRenderProxy" } else { "MaterialInstanceRenderProxy" };
    let Getter = address(Key);
    if Getter == 0 {
        return false;
    }
    unsafe {
        let Call: RenderProxyFn = std::mem::transmute(Getter);
        Call(Object) != 0
    }
}

fn refuse(Path: &str, Owner: &str, Why: &str) {
    if let Ok(mut Guard) = Refused.lock()
        && Guard.get_or_insert_with(HashSet::new).insert(Path.to_string())
    {
        writeWarn(&format!("{Owner}: material {Path} is not drawn: {Why}"));
    }
}

fn refusedBefore(Path: &str) -> bool {
    Refused.lock().ok().and_then(|Guard| Guard.as_ref().map(|Set| Set.contains(Path))).unwrap_or(false)
}

pub fn screenUnits() -> [f32; 3] {
    Screen.lock().map(|Value| *Value).unwrap_or([1920.0, 1080.0, 1.0])
}

pub fn uiScale(Height: f32) -> f32 {
    (Height / 1080.0).max(0.5)
}

fn white() -> Option<Texture> {
    generated("generated:white", 2, 2, false, || vec![255u8; 16])
}

fn anchorFactors(Anchor: u32) -> (f32, f32) {
    let Column = (Anchor % 3) as f32 * 0.5;
    let Row = (Anchor / 3).min(2) as f32 * 0.5;
    (Column, Row)
}

pub fn panelOrigin(Found: &Panel, Width: f32, Height: f32) -> (f32, f32, f32) {
    let Unit = uiScale(Height);
    let Factor = Found.Scale * Unit;
    let (Column, Row) = anchorFactors(Found.Anchor);
    let OriginX = Width * Column - Found.Width * Factor * Column + Found.X * Unit;
    let OriginY = Height * Row - Found.Height * Factor * Row + Found.Y * Unit;
    (OriginX, OriginY, Factor)
}

fn nine(Target: &Canvas, Found: &Slice, X: f32, Y: f32, Width: f32, Height: f32, Tint: Color) {
    let Corner = Found.Corner.min(Width / 2.0).min(Height / 2.0).max(0.0);
    let InnerU = Found.Corner / Found.Texture.Width.max(1) as f32;
    let InnerV = Found.Corner / Found.Texture.Height.max(1) as f32;
    let Xs = [X, X + Corner, X + Width - Corner, X + Width];
    let Ys = [Y, Y + Corner, Y + Height - Corner, Y + Height];
    let Us = [0.0, InnerU, 1.0 - InnerU, 1.0];
    let Vs = [0.0, InnerV, 1.0 - InnerV, 1.0];
    for Row in 0..3 {
        for Column in 0..3 {
            let (Left, Top) = (Xs[Column], Ys[Row]);
            let (TileWidth, TileHeight) = (Xs[Column + 1] - Left, Ys[Row + 1] - Top);
            if TileWidth > 0.01 && TileHeight > 0.01 {
                Target.image(Found.Texture.Object, Left, Top, TileWidth, TileHeight, [Us[Column], Vs[Row], Us[Column + 1], Vs[Row + 1]], Tint);
            }
        }
    }
}

fn drawRect(Target: &Canvas, Item: &Element, Rect: [f32; 4], Factor: f32, Alpha: f32) {
    let [X, Y, Width, Height] = Rect;
    let Paint = Item.Paint.fade(Alpha);
    if let Some((ShadowColor, Blur, OffsetX, OffsetY)) = Item.Shadow {
        let BlurPixels = (Blur * Factor).max(1.0);
        if let Some(Found) = shadow(Item.Radius * Factor, BlurPixels) {
            let Grow = BlurPixels.round() + 1.0;
            nine(Target, &Found, X - Grow + OffsetX * Factor, Y - Grow + OffsetY * Factor, Width + Grow * 2.0, Height + Grow * 2.0, ShadowColor.fade(Alpha));
        }
    }
    let Border = Item.BorderWidth * Factor;
    if Item.Radius > 0.0 {
        if let Some(Found) = rounded(Item.Radius * Factor, 0.0) {
            nine(Target, &Found, X, Y, Width, Height, Paint);
        }
        if Border > 0.0
            && let Some(Found) = rounded(Item.Radius * Factor, Border)
        {
            nine(Target, &Found, X, Y, Width, Height, Item.BorderColor.fade(Alpha));
        }
        return;
    }
    if Item.Rotation.abs() > 0.01 {
        if let Some(Found) = white() {
            Target.imageRotated(Found.Object, X, Y, Width, Height, [0.0, 0.0, 1.0, 1.0], Paint, Item.Rotation);
        }
        return;
    }
    match Item.Gradient {
        Some((Start, End, Vertical)) => {
            Target.fill(X, Y, Width, Height, Start.fade(Alpha));
            if let Some(Found) = ramp(Vertical) {
                Target.image(Found.Object, X, Y, Width, Height, [0.0, 0.0, 1.0, 1.0], End.fade(Alpha));
            }
        }
        None => Target.fill(X, Y, Width, Height, Paint),
    }
    if Border > 0.0 {
        let Edge = Item.BorderColor.fade(Alpha);
        Target.fill(X, Y, Width, Border, Edge);
        Target.fill(X, Y + Height - Border, Width, Border, Edge);
        Target.fill(X, Y + Border, Border, Height - Border * 2.0, Edge);
        Target.fill(X + Width - Border, Y + Border, Border, Height - Border * 2.0, Edge);
    }
}

fn drawImage(Target: &Canvas, Item: &Element, Rect: [f32; 4], Alpha: f32) {
    let Some(Found) = texture(&Item.Image, Item.Pixelated) else { return };
    let [X, Y, Width, Height] = Rect;
    if Item.Rotation.abs() > 0.01 {
        Target.imageRotated(Found.Object, X, Y, Width, Height, Item.Coords, Item.Paint.fade(Alpha), Item.Rotation);
    } else {
        Target.image(Found.Object, X, Y, Width, Height, Item.Coords, Item.Paint.fade(Alpha));
    }
}

fn drawText(Target: &Canvas, Item: &Element, Rect: [f32; 4], Factor: f32, Alpha: f32) -> (f32, f32) {
    let [X, Y, Width, Height] = Rect;
    let Pixel = (Item.FontSize * Factor).max(4.0);
    let (TextWidth, TextHeight) = fonts::measure(Target, &Item.Font, Pixel, &Item.Text);
    let Left = match Item.Align.0 {
        1 => X + (Width - TextWidth) / 2.0,
        2 => X + Width - TextWidth,
        _ => X,
    };
    let Top = match Item.Align.1 {
        1 => Y + (Height - TextHeight) / 2.0,
        2 => Y + Height - TextHeight,
        _ => Y,
    };
    if let Some((ShadowColor, OffsetX, OffsetY)) = Item.TextShadow {
        fonts::draw(Target, &Item.Font, Left + OffsetX * Factor, Top + OffsetY * Factor, Pixel, ShadowColor.fade(Alpha), &Item.Text);
    }
    if let Some((OutlineColor, Thickness)) = Item.Outline {
        let Step = (Thickness * Factor).max(1.0);
        for (DeltaX, DeltaY) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 0.7)] {
            fonts::draw(Target, &Item.Font, Left + DeltaX * Step, Top + DeltaY * Step, Pixel, OutlineColor.fade(Alpha), &Item.Text);
        }
    }
    fonts::draw(Target, &Item.Font, Left, Top, Pixel, Item.Paint.fade(Alpha), &Item.Text);
    (TextWidth / Factor, TextHeight / Factor)
}

fn drawMaterial(Target: &Canvas, Item: &mut Element, Rect: [f32; 4]) {
    if Item.Material.is_empty() || refusedBefore(&Item.Material) {
        return;
    }
    let Class = engineClass("MaterialInterfaceClass");
    let NeedsInstance = !Item.Scalars.is_empty() || !Item.Vectors.is_empty() || !Item.Textures.is_empty();
    if Item.Instance == 0 || !isAlive(Item.Instance, Item.InstanceIndex) {
        let mut Parent = findObject(Class, &Item.Material);
        if Parent == 0 {
            Parent = loadObject(Class, &Item.Material);
        }
        if Parent == 0 {
            refuse(&Item.Material, &Item.Owner, "it was not found");
            return;
        }
        if let Some(Why) = materialProblem(Parent) {
            refuse(&Item.Material, &Item.Owner, Why);
            return;
        }
        addToRoot(Parent);
        Item.Instance = if NeedsInstance { createMaterialInstance(Parent, Target.Client) } else { Parent };
        Item.InstanceOwned = NeedsInstance;
        if Item.Instance == 0 {
            return;
        }
        addToRoot(Item.Instance);
        Item.InstanceIndex = objectIndex(Item.Instance).unwrap_or(-1);
        Item.AppliedVersion = 0;
    }
    if Item.AppliedVersion != Item.MaterialVersion && NeedsInstance {
        for (Name, Value) in &Item.Scalars {
            setMaterialScalar(Item.Instance, Name, *Value);
        }
        for (Name, Value) in &Item.Vectors {
            setMaterialVector(Item.Instance, Name, *Value);
        }
        for (Name, Image) in &Item.Textures {
            if let Some(Found) = texture(Image, false) {
                setMaterialTexture(Item.Instance, Name, Found.Object);
            }
        }
        Item.AppliedVersion = Item.MaterialVersion;
    }
    if !renderReady(Item.Instance) {
        return;
    }
    let [X, Y, Width, Height] = Rect;
    Target.material(Item.Instance, X, Y, Width, Height, Item.Coords, Item.Rotation);
}

fn shaderConstants(Item: &Element, Rect: [f32; 4], View: (f32, f32), Opacity: f32, Mouse: Option<(f32, f32)>) -> [f32; science_shader::ConstantCount] {
    let [X, Y, Width, Height] = Rect;
    let mut Constants = [0.0f32; science_shader::ConstantCount];
    let (MouseX, MouseY) = Mouse.map(|(PointX, PointY)| (PointX - X, PointY - Y)).unwrap_or((-1.0, -1.0));
    Constants[..12].copy_from_slice(&[X, Y, Width.round(), Height.round(), Started.elapsed().as_secs_f32(), Opacity, MouseX, MouseY, View.0, View.1, 0.0, 0.0]);
    for (Index, Values) in Item.ShaderParams.iter().enumerate() {
        Constants[12 + Index * 4..16 + Index * 4].copy_from_slice(Values);
    }
    Constants
}

fn shaderTextures(Item: &Element) -> [usize; science_shader::TextureSlots] {
    std::array::from_fn(|Index| Item.ShaderTextures.get(Index).filter(|Key| !Key.is_empty()).and_then(|Key| texture(Key, false)).map(|Found| Found.Object).unwrap_or(0))
}

fn effectOf(Item: &Element, Rect: [f32; 4], View: (f32, f32), Alpha: f32, Mouse: Option<(f32, f32)>) -> Option<science_shader::Effect> {
    if Item.Shader.is_empty() {
        return None;
    }
    let Area = if Item.Width <= 0.0 || Item.Height <= 0.0 { [0.0, 0.0, View.0, View.1] } else { Rect };
    let Opacity = Alpha * Item.Paint.A as f32 / 255.0;
    Some(science_shader::Effect { Shader: Item.Shader.clone(), Rect: Area, Canvas: View, Constants: shaderConstants(Item, Area, View, Opacity, Mouse), Textures: shaderTextures(Item) })
}

fn drawShader(Target: &Canvas, Item: &Element, Rect: [f32; 4], Alpha: f32, View: (f32, f32), Mouse: Option<(f32, f32)>) {
    let [X, Y, Width, Height] = Rect;
    if Item.Shader.is_empty() || Width < 1.0 || Height < 1.0 {
        return;
    }
    let Constants = shaderConstants(Item, Rect, View, 1.0, Mouse);
    let Some(Object) = science_shader::draw(Item.Id, &Item.Shader, Width.round() as u32, Height.round() as u32, Constants, shaderTextures(Item)) else { return };
    if Item.Rotation.abs() > 0.01 {
        Target.imageRotated(Object, X, Y, Width, Height, [0.0, 0.0, 1.0, 1.0], Item.Paint.fade(Alpha), Item.Rotation);
    } else {
        Target.image(Object, X, Y, Width, Height, [0.0, 0.0, 1.0, 1.0], Item.Paint.fade(Alpha));
    }
}

static Textures: Mutex<Option<std::collections::HashMap<u64, usize>>> = Mutex::new(None);

pub fn textureOf(Id: u64) -> usize {
    Textures.lock().ok().and_then(|Guard| Guard.as_ref().and_then(|Map| Map.get(&Id).copied())).unwrap_or(0)
}

fn drawTextures(View: (f32, f32)) {
    let Wanted: Vec<Element> = match State.lock() {
        Ok(Model) => Model.Elements.iter().filter(|Item| Item.Kind == Kind::Texture && Item.Visible && !Item.Shader.is_empty()).cloned().collect(),
        Err(_) => return,
    };
    for Item in &Wanted {
        drawTexture(Item, View);
    }
    let Live: Vec<u64> = Wanted.iter().map(|Item| Item.Id).collect();
    if let Ok(mut Guard) = Textures.lock()
        && let Some(Map) = Guard.as_mut()
    {
        Map.retain(|Id, _| Live.contains(Id));
    }
}

pub fn screenPixels() -> (f32, f32) {
    let [Width, Height, Unit] = screenUnits();
    (Width * Unit, Height * Unit)
}

pub fn drawTexture(Item: &Element, View: (f32, f32)) -> usize {
    let (Width, Height) = (Item.Width.max(1.0).round(), Item.Height.max(1.0).round());
    let Constants = shaderConstants(Item, [0.0, 0.0, Width, Height], View, 1.0, None);
    let Object = science_shader::draw(Item.Id, &Item.Shader, Width as u32, Height as u32, Constants, shaderTextures(Item)).unwrap_or(0);
    if Object != 0
        && let Ok(mut Guard) = Textures.lock()
    {
        Guard.get_or_insert_with(std::collections::HashMap::new).insert(Item.Id, Object);
    }
    Object
}

pub fn frame(Target: &Canvas) {
    drawTextures(Target.size());
    let Effects = drawFrame(Target);
    science_shader::setEffects(Effects);
    science_shader::flush();
}

fn drawFrame(Target: &Canvas) -> Vec<science_shader::Effect> {
    let mut Effects = Vec::new();
    let (Width, Height) = Target.size();
    if Width < 64.0 || Height < 64.0 {
        return Effects;
    }
    let Unit = uiScale(Height);
    if let Ok(mut Value) = Screen.lock() {
        *Value = [Width / Unit, Height / Unit, Unit];
    }
    let (mut Panels, mut Elements) = match State.lock() {
        Ok(Model) => {
            if Model.Panels.iter().all(|Found| !Found.Visible) && !input::cursorActive() {
                return Effects;
            }
            (Model.Panels.clone(), Model.Elements.iter().filter(|Item| Model.Panels.iter().any(|Owner| Owner.Id == Item.Panel && Owner.Visible)).cloned().collect::<Vec<_>>())
        }
        Err(_) => return Effects,
    };
    Panels.sort_by_key(|Found| (Found.Layer, Found.Order));
    let mut WantsCursor = false;
    let Mouse = input::cursorPixels(Width, Height);
    for Found in Panels.iter().filter(|Found| Found.Visible) {
        WantsCursor |= Found.Cursor;
        let (OriginX, OriginY, Factor) = panelOrigin(Found, Width, Height);
        for Item in Elements.iter_mut().filter(|Item| Item.Panel == Found.Id) {
            let Rect = [OriginX + Item.X * Factor, OriginY + Item.Y * Factor, Item.Width * Factor, Item.Height * Factor];
            Item.ScreenRect = Rect;
            if !Item.Visible || Found.Alpha <= 0.0 {
                continue;
            }
            match Item.Kind {
                Kind::Rect => drawRect(Target, Item, Rect, Factor, Found.Alpha),
                Kind::Image => drawImage(Target, Item, Rect, Found.Alpha),
                Kind::Text => Item.MeasuredText = drawText(Target, Item, Rect, Factor, Found.Alpha),
                Kind::Material => drawMaterial(Target, Item, Rect),
                Kind::Shader => drawShader(Target, Item, Rect, Found.Alpha, (Width, Height), Mouse),
                Kind::Effect => Effects.extend(effectOf(Item, Rect, (Width, Height), Found.Alpha, Mouse)),
                Kind::Texture => {}
            }
        }
    }
    if let Ok(mut Model) = State.lock() {
        for Item in &Elements {
            if let Some(Live) = Model.Elements.iter_mut().find(|Live| Live.Id == Item.Id) {
                Live.ScreenRect = Item.ScreenRect;
                Live.MeasuredText = Item.MeasuredText;
                if Live.Material == Item.Material {
                    Live.Instance = Item.Instance;
                    Live.InstanceIndex = Item.InstanceIndex;
                    Live.InstanceOwned = Item.InstanceOwned;
                    Live.AppliedVersion = Item.AppliedVersion;
                }
            }
        }
    }
    input::afterFrame(Target.Client, Width, Height, WantsCursor);
    Effects
}
