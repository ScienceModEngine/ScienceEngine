use crate::bundle::Entry;

const ImageMagic: &[u8; 8] = b"SCIIMG01";
const FontMagic: &[u8; 8] = b"SCIFNT01";
const AtlasWidth: u32 = 512;
const GlyphPadding: u32 = 2;

pub fn extension(Path: &str) -> String {
    Path.rsplit('.').next().unwrap_or("").to_ascii_lowercase()
}

fn pack(Data: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(Data, 6)
}

pub fn image(Name: &str, Bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut Decoder = png::Decoder::new(Bytes);
    Decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut Reader = Decoder.read_info().map_err(|Problem| format!("{Name}: {Problem}"))?;
    let mut Buffer = vec![0u8; Reader.output_buffer_size()];
    let Frame = Reader.next_frame(&mut Buffer).map_err(|Problem| format!("{Name}: {Problem}"))?;
    let Pixels = &Buffer[..Frame.buffer_size()];
    let (Width, Height) = (Frame.width, Frame.height);
    let Channels = match Frame.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return Err(format!("{Name}: indexed colour was not expanded")),
    };
    let mut Bgra = Vec::with_capacity((Width * Height * 4) as usize);
    for Pixel in Pixels.chunks_exact(Channels) {
        let (R, G, B, A) = match Channels {
            4 => (Pixel[0], Pixel[1], Pixel[2], Pixel[3]),
            3 => (Pixel[0], Pixel[1], Pixel[2], 255),
            2 => (Pixel[0], Pixel[0], Pixel[0], Pixel[1]),
            _ => (Pixel[0], Pixel[0], Pixel[0], 255),
        };
        Bgra.extend_from_slice(&[B, G, R, A]);
    }
    let mut Out = Vec::new();
    Out.extend_from_slice(ImageMagic);
    Out.extend_from_slice(&Width.to_le_bytes());
    Out.extend_from_slice(&Height.to_le_bytes());
    Out.extend_from_slice(&pack(&Bgra));
    Ok(Out)
}

fn characters() -> Vec<char> {
    (32u32..127).chain(160..256).filter_map(char::from_u32).collect()
}

pub fn font(Name: &str, Bytes: &[u8], Sizes: &[f32]) -> Result<Vec<u8>, String> {
    let Face = fontdue::Font::from_bytes(Bytes, fontdue::FontSettings::default()).map_err(|Problem| format!("{Name}: {Problem}"))?;
    let mut Out = Vec::new();
    Out.extend_from_slice(FontMagic);
    Out.extend_from_slice(&(Sizes.len() as u32).to_le_bytes());
    for &Pixel in Sizes {
        let Lines = Face.horizontal_line_metrics(Pixel).ok_or_else(|| format!("{Name}: no horizontal metrics"))?;
        let Glyphs: Vec<(char, fontdue::Metrics, Vec<u8>)> = characters().into_iter().map(|Letter| {
            let (Metrics, Coverage) = Face.rasterize(Letter, Pixel);
            (Letter, Metrics, Coverage)
        }).collect();
        let mut Placed: Vec<(u32, u32)> = Vec::with_capacity(Glyphs.len());
        let (mut PenX, mut PenY, mut RowHeight) = (GlyphPadding, GlyphPadding, 0u32);
        for (_, Metrics, _) in &Glyphs {
            let (Width, Height) = (Metrics.width as u32, Metrics.height as u32);
            if PenX + Width + GlyphPadding > AtlasWidth {
                PenX = GlyphPadding;
                PenY += RowHeight + GlyphPadding;
                RowHeight = 0;
            }
            Placed.push((PenX, PenY));
            PenX += Width + GlyphPadding;
            RowHeight = RowHeight.max(Height);
        }
        let AtlasHeight = (PenY + RowHeight + GlyphPadding).next_power_of_two().max(4);
        let mut Atlas = vec![0u8; (AtlasWidth * AtlasHeight) as usize];
        for ((_, Metrics, Coverage), (X, Y)) in Glyphs.iter().zip(&Placed) {
            for Row in 0..Metrics.height {
                let Start = ((Y + Row as u32) * AtlasWidth + X) as usize;
                Atlas[Start..Start + Metrics.width].copy_from_slice(&Coverage[Row * Metrics.width..(Row + 1) * Metrics.width]);
            }
        }
        for Value in [Pixel, Lines.ascent, Lines.descent, Lines.line_gap] {
            Out.extend_from_slice(&Value.to_le_bytes());
        }
        Out.extend_from_slice(&AtlasWidth.to_le_bytes());
        Out.extend_from_slice(&AtlasHeight.to_le_bytes());
        Out.extend_from_slice(&(Glyphs.len() as u32).to_le_bytes());
        for ((Letter, Metrics, _), (X, Y)) in Glyphs.iter().zip(&Placed) {
            Out.extend_from_slice(&(*Letter as u32).to_le_bytes());
            for Value in [*X as u16, *Y as u16, Metrics.width as u16, Metrics.height as u16] {
                Out.extend_from_slice(&Value.to_le_bytes());
            }
            for Value in [Metrics.xmin as f32, Metrics.ymin as f32, Metrics.advance_width] {
                Out.extend_from_slice(&Value.to_le_bytes());
            }
        }
        let Packed = pack(&Atlas);
        Out.extend_from_slice(&(Packed.len() as u32).to_le_bytes());
        Out.extend_from_slice(&Packed);
    }
    Ok(Out)
}

pub fn compileAll(Entries: Vec<Entry>, FontSizes: &[f32]) -> Result<(Vec<Entry>, usize, usize, usize, usize), String> {
    let mut Images = 0;
    let mut Fonts = 0;
    let mut Shaders = 0;
    let mut Skins = 0;
    let Buffers: Vec<Entry> = Entries.iter().filter(|Item| extension(&Item.Path) == "bin").map(|Item| Entry { Path: Item.Path.clone(), Hash: Item.Hash, Bytes: Item.Bytes.clone() }).collect();
    let mut Out = Vec::with_capacity(Entries.len());
    for Item in Entries {
        let Kind = extension(&Item.Path);
        let Bytes = match Kind.as_str() {
            "png" => {
                Images += 1;
                image(&Item.Path, &Item.Bytes)?
            }
            "ttf" | "otf" => {
                Fonts += 1;
                font(&Item.Path, &Item.Bytes, FontSizes)?
            }
            "hlsl" => {
                if std::str::from_utf8(&Item.Bytes).is_err() {
                    return Err(format!("{}: shader source must be UTF-8 text", Item.Path));
                }
                Shaders += 1;
                Item.Bytes
            }
            "gltf" | "glb" => {
                Skins += 1;
                crate::skin::compile(&Item.Path, &Item.Bytes, &Buffers)?
            }
            _ => Item.Bytes,
        };
        Out.push(Entry { Hash: crate::bundle::hash(&Bytes), Path: Item.Path, Bytes });
    }
    Ok((Out, Images, Fonts, Shaders, Skins))
}

pub fn fontSizes(Text: &str) -> Vec<f32> {
    let Parsed: Vec<f32> = Text.split(',').filter_map(|Part| Part.trim().parse::<f32>().ok()).filter(|Size| *Size >= 4.0 && *Size <= 256.0).collect();
    if Parsed.is_empty() { vec![16.0, 24.0, 32.0, 48.0, 64.0] } else { Parsed }
}

