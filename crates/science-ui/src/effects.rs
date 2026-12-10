use crate::assets::{Texture, generated};

pub struct Slice {
    pub Texture: Texture,
    pub Corner: f32,
}

fn roundedDistance(PointX: f32, PointY: f32, HalfWidth: f32, HalfHeight: f32, Radius: f32) -> f32 {
    let QX = PointX.abs() - (HalfWidth - Radius);
    let QY = PointY.abs() - (HalfHeight - Radius);
    let Outside = (QX.max(0.0).powi(2) + QY.max(0.0).powi(2)).sqrt();
    Outside + QX.max(QY).min(0.0) - Radius
}

fn coverage(Distance: f32) -> f32 {
    (0.5 - Distance).clamp(0.0, 1.0)
}

fn whitePixels(Size: u32, Alpha: impl Fn(f32, f32) -> f32) -> Vec<u8> {
    let mut Pixels = vec![0u8; (Size * Size * 4) as usize];
    let Half = Size as f32 / 2.0;
    for Row in 0..Size {
        for Column in 0..Size {
            let Value = (Alpha(Column as f32 + 0.5 - Half, Row as f32 + 0.5 - Half).clamp(0.0, 1.0) * 255.0).round() as u8;
            let At = ((Row * Size + Column) * 4) as usize;
            Pixels[At] = 255;
            Pixels[At + 1] = 255;
            Pixels[At + 2] = 255;
            Pixels[At + 3] = Value;
        }
    }
    Pixels
}

pub fn rounded(Radius: f32, Border: f32) -> Option<Slice> {
    let RadiusPixels = Radius.round().clamp(1.0, 256.0) as u32;
    let BorderPixels = Border.round().clamp(0.0, RadiusPixels as f32 + 64.0) as u32;
    let Corner = RadiusPixels + 1;
    let Size = Corner * 2 + 2;
    let Key = format!("generated:round:{RadiusPixels}:{BorderPixels}");
    let Texture = generated(&Key, Size, Size, false, || {
        let Half = Size as f32 / 2.0;
        let Outer = RadiusPixels as f32;
        whitePixels(Size, |X, Y| {
            let Shape = coverage(roundedDistance(X, Y, Half, Half, Outer));
            if BorderPixels == 0 {
                return Shape;
            }
            let Inset = BorderPixels as f32;
            let Inner = coverage(roundedDistance(X, Y, Half - Inset, Half - Inset, (Outer - Inset).max(0.0)));
            (Shape - Inner).max(0.0)
        })
    })?;
    Some(Slice { Texture, Corner: Corner as f32 })
}

pub fn shadow(Radius: f32, Blur: f32) -> Option<Slice> {
    let RadiusPixels = Radius.round().clamp(0.0, 256.0) as u32;
    let BlurPixels = Blur.round().clamp(1.0, 128.0) as u32;
    let Corner = RadiusPixels + BlurPixels * 2 + 1;
    let Size = Corner * 2 + 2;
    let Key = format!("generated:shadow:{RadiusPixels}:{BlurPixels}");
    let Texture = generated(&Key, Size, Size, false, || {
        let Half = Size as f32 / 2.0;
        let Shape = Half - BlurPixels as f32 - 1.0;
        let Spread = BlurPixels as f32;
        whitePixels(Size, |X, Y| {
            let Distance = roundedDistance(X, Y, Shape, Shape, (RadiusPixels as f32).min(Shape));
            let Fraction = ((Distance + Spread) / (Spread * 2.0)).clamp(0.0, 1.0);
            let Smooth = Fraction * Fraction * (3.0 - 2.0 * Fraction);
            1.0 - Smooth
        })
    })?;
    Some(Slice { Texture, Corner: Corner as f32 })
}

pub fn ramp(Vertical: bool) -> Option<Texture> {
    let (Width, Height) = if Vertical { (2u32, 256u32) } else { (256u32, 2u32) };
    let Key = format!("generated:ramp:{}", if Vertical { "v" } else { "h" });
    generated(&Key, Width, Height, false, || {
        let mut Pixels = vec![0u8; (Width * Height * 4) as usize];
        for Row in 0..Height {
            for Column in 0..Width {
                let Step = if Vertical { Row } else { Column } as u8;
                let At = ((Row * Width + Column) * 4) as usize;
                Pixels[At] = 255;
                Pixels[At + 1] = 255;
                Pixels[At + 2] = 255;
                Pixels[At + 3] = Step;
            }
        }
        Pixels
    })
}
