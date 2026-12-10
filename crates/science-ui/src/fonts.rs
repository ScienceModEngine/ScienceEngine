use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use science_engine::{Canvas, Color, addToRoot, engineFont, findObject, fontClass, loadObject};
use science_log::warn as writeWarn;

use crate::assets::generated;
use crate::bundle;

#[derive(Clone, Copy)]
struct Glyph {
    X: u16,
    Y: u16,
    Width: u16,
    Height: u16,
    OffsetX: f32,
    OffsetY: f32,
    Advance: f32,
}

struct BakedSize {
    Pixel: f32,
    Ascent: f32,
    Descent: f32,
    LineGap: f32,
    AtlasWidth: u32,
    AtlasHeight: u32,
    Glyphs: HashMap<u32, Glyph>,
    Atlas: Arc<Vec<u8>>,
}

struct BakedFont {
    Sizes: Vec<BakedSize>,
}

static Baked: Mutex<Option<HashMap<String, Option<Arc<BakedFont>>>>> = Mutex::new(None);
static BaseHeights: Mutex<Option<HashMap<usize, (f32, f32)>>> = Mutex::new(None);

const MonoPath: &str = "/Engine/EngineFonts/DroidSansMono.DroidSansMono";

struct Reader<'a> {
    Data: &'a [u8],
    At: usize,
}

impl Reader<'_> {
    fn bytes(&mut self, Count: usize) -> Option<&[u8]> {
        let Slice = self.Data.get(self.At..self.At + Count)?;
        self.At += Count;
        Some(Slice)
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.bytes(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }

    fn f32(&mut self) -> Option<f32> {
        Some(f32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }
}

fn parseFont(Data: &[u8]) -> Option<BakedFont> {
    let mut Read = Reader { Data, At: 0 };
    if Read.bytes(8)? != b"SCIFNT01" {
        return None;
    }
    let Count = Read.u32()?;
    let mut Sizes = Vec::new();
    for _ in 0..Count.min(64) {
        let Pixel = Read.f32()?;
        let Ascent = Read.f32()?;
        let Descent = Read.f32()?;
        let LineGap = Read.f32()?;
        let AtlasWidth = Read.u32()?;
        let AtlasHeight = Read.u32()?;
        let GlyphCount = Read.u32()?;
        let mut Glyphs = HashMap::new();
        for _ in 0..GlyphCount.min(65536) {
            let Code = Read.u32()?;
            let Found = Glyph { X: Read.u16()?, Y: Read.u16()?, Width: Read.u16()?, Height: Read.u16()?, OffsetX: Read.f32()?, OffsetY: Read.f32()?, Advance: Read.f32()? };
            Glyphs.insert(Code, Found);
        }
        let Packed = Read.u32()? as usize;
        let Alpha = bundle::inflate(Read.bytes(Packed)?)?;
        if Alpha.len() != (AtlasWidth * AtlasHeight) as usize {
            return None;
        }
        let mut Atlas = Vec::with_capacity(Alpha.len() * 4);
        for Value in Alpha {
            Atlas.extend_from_slice(&[255, 255, 255, Value]);
        }
        Sizes.push(BakedSize { Pixel, Ascent, Descent, LineGap, AtlasWidth, AtlasHeight, Glyphs, Atlas: Arc::new(Atlas) });
    }
    Sizes.sort_by(|Left, Right| Left.Pixel.total_cmp(&Right.Pixel));
    if Sizes.is_empty() { None } else { Some(BakedFont { Sizes }) }
}

fn bakedFont(Key: &str) -> Option<Arc<BakedFont>> {
    if let Ok(Guard) = Baked.lock()
        && let Some(Found) = Guard.as_ref().and_then(|Map| Map.get(Key))
    {
        return Found.clone();
    }
    let Parsed = Key
        .strip_prefix("mod:")
        .and_then(|Rest| Rest.split_once(':'))
        .and_then(|(Owner, Path)| {
            let Loaded = bundle::entry(Owner, Path).and_then(|Bytes| parseFont(&Bytes));
            if Loaded.is_none() {
                writeWarn(&format!("{Owner}: font {Path} is not in the mod's .sciasset bundle (build it with sciencify)"));
            }
            Loaded
        })
        .map(Arc::new);
    if let Ok(mut Guard) = Baked.lock() {
        Guard.get_or_insert_with(HashMap::new).insert(Key.to_string(), Parsed.clone());
    }
    Parsed
}

fn engineObject(Key: &str) -> usize {
    let Path = match Key {
        "engine:mono" => MonoPath,
        Other if Other.starts_with('/') => Other,
        _ => return engineFont("SmallFont"),
    };
    let Class = fontClass();
    let mut Found = findObject(Class, Path);
    if Found == 0 {
        Found = loadObject(Class, Path);
        if Found != 0 {
            addToRoot(Found);
        }
    }
    if Found == 0 { engineFont("SmallFont") } else { Found }
}

fn baseSize(Target: &Canvas, Font: usize) -> (f32, f32) {
    if let Ok(Guard) = BaseHeights.lock()
        && let Some(Found) = Guard.as_ref().and_then(|Map| Map.get(&Font))
    {
        return *Found;
    }
    let (Width, Height) = Target.measure(Font, 1.0, "M");
    let Measured = (Width.max(1.0), Height.max(1.0));
    if let Ok(mut Guard) = BaseHeights.lock() {
        Guard.get_or_insert_with(HashMap::new).insert(Font, Measured);
    }
    Measured
}

fn pickSize(Font: &BakedFont, Pixel: f32) -> (usize, f32) {
    let Index = Font.Sizes.iter().position(|Size| Size.Pixel >= Pixel * 0.95).unwrap_or(Font.Sizes.len() - 1);
    (Index, Pixel / Font.Sizes[Index].Pixel)
}

pub fn lineHeight(Target: &Canvas, Key: &str, Pixel: f32) -> f32 {
    if Key.starts_with("mod:") {
        if let Some(Font) = bakedFont(Key) {
            let (Index, Factor) = pickSize(&Font, Pixel);
            let Size = &Font.Sizes[Index];
            return (Size.Ascent - Size.Descent + Size.LineGap) * Factor;
        }
        return Pixel * 1.2;
    }
    let Font = engineObject(Key);
    let (_, Height) = baseSize(Target, Font);
    Height * (Pixel / Height) * 1.1
}

pub fn measure(Target: &Canvas, Key: &str, Pixel: f32, Text: &str) -> (f32, f32) {
    let Lines: Vec<&str> = Text.split('\n').collect();
    let Line = lineHeight(Target, Key, Pixel);
    let mut Widest = 0.0f32;
    if Key.starts_with("mod:") {
        if let Some(Font) = bakedFont(Key) {
            let (Index, Factor) = pickSize(&Font, Pixel);
            let Size = &Font.Sizes[Index];
            for Each in &Lines {
                let Width: f32 = Each.chars().map(|Letter| Size.Glyphs.get(&(Letter as u32)).or_else(|| Size.Glyphs.get(&('?' as u32))).map(|Found| Found.Advance).unwrap_or(0.0)).sum();
                Widest = Widest.max(Width * Factor);
            }
        }
        return (Widest, Line * Lines.len() as f32);
    }
    let Font = engineObject(Key);
    let (_, Height) = baseSize(Target, Font);
    let Scale = Pixel / Height;
    for Each in &Lines {
        Widest = Widest.max(Target.measure(Font, Scale, Each).0);
    }
    (Widest, Line * Lines.len() as f32)
}

pub fn draw(Target: &Canvas, Key: &str, X: f32, Y: f32, Pixel: f32, Paint: Color, Text: &str) {
    let Line = lineHeight(Target, Key, Pixel);
    if Key.starts_with("mod:") {
        let Some(Font) = bakedFont(Key) else { return };
        let (Index, Factor) = pickSize(&Font, Pixel);
        let Size = &Font.Sizes[Index];
        let AtlasKey = format!("{Key}#{Index}");
        let Pixels = Size.Atlas.clone();
        let Some(Atlas) = generated(&AtlasKey, Size.AtlasWidth, Size.AtlasHeight, false, move || Pixels.to_vec()) else { return };
        let (AtlasWidth, AtlasHeight) = (Size.AtlasWidth as f32, Size.AtlasHeight as f32);
        for (Row, Each) in Text.split('\n').enumerate() {
            let Baseline = Y + Row as f32 * Line + Size.Ascent * Factor;
            let mut Pen = X;
            for Letter in Each.chars() {
                let Some(Found) = Size.Glyphs.get(&(Letter as u32)).or_else(|| Size.Glyphs.get(&('?' as u32))).copied() else { continue };
                if Found.Width > 0 && Found.Height > 0 {
                    let Left = Pen + Found.OffsetX * Factor;
                    let Top = Baseline - (Found.OffsetY + Found.Height as f32) * Factor;
                    let Coords = [
                        Found.X as f32 / AtlasWidth,
                        Found.Y as f32 / AtlasHeight,
                        (Found.X + Found.Width) as f32 / AtlasWidth,
                        (Found.Y + Found.Height) as f32 / AtlasHeight,
                    ];
                    Target.image(Atlas.Object, Left.round(), Top.round(), Found.Width as f32 * Factor, Found.Height as f32 * Factor, Coords, Paint);
                }
                Pen += Found.Advance * Factor;
            }
        }
        return;
    }
    let Font = engineObject(Key);
    let (_, Height) = baseSize(Target, Font);
    let Scale = Pixel / Height;
    for (Row, Each) in Text.split('\n').enumerate() {
        Target.text(Font, X, Y + Row as f32 * Line, Scale, Paint, Each);
    }
}
