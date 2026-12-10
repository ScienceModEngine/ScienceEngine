use crate::{Line, Mark, View};

#[derive(Clone, Copy)]
pub struct Rgba {
    pub R: f32,
    pub G: f32,
    pub B: f32,
    pub A: f32,
}

impl Rgba {
    pub const fn hex(Value: u32) -> Rgba {
        Rgba { R: ((Value >> 16) & 255) as f32 / 255.0, G: ((Value >> 8) & 255) as f32 / 255.0, B: (Value & 255) as f32 / 255.0, A: 1.0 }
    }

    pub const fn alpha(self, A: f32) -> Rgba {
        Rgba { A, ..self }
    }

    pub fn colorRef(self) -> u32 {
        let Channel = |Value: f32| (Value.clamp(0.0, 1.0) * 255.0).round() as u32;
        Channel(self.R) | (Channel(self.G) << 8) | (Channel(self.B) << 16)
    }

    fn mix(self, Other: Rgba, Amount: f32) -> Rgba {
        let Blend = |Left: f32, Right: f32| Left + (Right - Left) * Amount;
        Rgba { R: Blend(self.R, Other.R), G: Blend(self.G, Other.G), B: Blend(self.B, Other.B), A: Blend(self.A, Other.A) }
    }
}

const Accent: Rgba = Rgba::hex(0x5CF29A);
const BackTop: Rgba = Rgba::hex(0x0F151C);
const BackBottom: Rgba = Rgba::hex(0x07090C);
const PanelBack: Rgba = Rgba::hex(0x0B1016);
const Border: Rgba = Rgba::hex(0x1E2834);
const Track: Rgba = Rgba::hex(0x18222C);
const TextColor: Rgba = Rgba::hex(0xCDD5DF);
const Bright: Rgba = Rgba::hex(0xF4F6F8);
const Dim: Rgba = Rgba::hex(0x6F7B88);
const ErrorColor: Rgba = Rgba::hex(0xFF5D6C);

pub const LogicalWidth: f32 = 900.0;
pub const LogicalHeight: f32 = 560.0;
pub const CornerRadius: f32 = 14.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Title,
    Body,
    Strong,
    Small,
    Mono,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
}

pub struct TextOp {
    pub Text: String,
    pub Font: Face,
    pub Rect: [i32; 4],
    pub Color: Rgba,
    pub Align: Align,
}

pub struct Canvas<'a> {
    pub Pixels: &'a mut [u32],
    pub Width: i32,
    pub Height: i32,
    pub Texts: Vec<TextOp>,
}

impl Canvas<'_> {
    fn blend(&mut self, X: i32, Y: i32, Color: Rgba, Coverage: f32) {
        if X < 0 || Y < 0 || X >= self.Width || Y >= self.Height {
            return;
        }
        let Amount = (Color.A * Coverage).clamp(0.0, 1.0);
        if Amount <= 0.0 {
            return;
        }
        let Index = (Y * self.Width + X) as usize;
        let Old = self.Pixels[Index];
        let Channel = |Shift: u32, New: f32| {
            let Previous = ((Old >> Shift) & 255) as f32;
            ((New * 255.0 * Amount + Previous * (1.0 - Amount)).round() as u32).min(255) << Shift
        };
        self.Pixels[Index] = 0xFF00_0000 | Channel(16, Color.R) | Channel(8, Color.G) | Channel(0, Color.B);
    }

    fn gradient(&mut self, Top: Rgba, Bottom: Rgba) {
        for Y in 0..self.Height {
            let Row = Top.mix(Bottom, Y as f32 / self.Height.max(1) as f32);
            let Value = 0xFF00_0000 | Row.colorRef().swap_bytes() >> 8;
            let Start = (Y * self.Width) as usize;
            self.Pixels[Start..Start + self.Width as usize].fill(Value);
        }
    }

    fn rounded(&mut self, X: f32, Y: f32, Width: f32, Height: f32, Radius: f32, Color: Rgba) {
        self.shape(X, Y, Width, Height, Radius, None, Color);
    }

    fn outline(&mut self, X: f32, Y: f32, Width: f32, Height: f32, Radius: f32, Thickness: f32, Color: Rgba) {
        self.shape(X, Y, Width, Height, Radius, Some(Thickness), Color);
    }

    fn shape(&mut self, X: f32, Y: f32, Width: f32, Height: f32, Radius: f32, Thickness: Option<f32>, Color: Rgba) {
        if Width <= 0.0 || Height <= 0.0 {
            return;
        }
        let Radius = Radius.min(Width / 2.0).min(Height / 2.0);
        let (CenterX, CenterY) = (X + Width / 2.0, Y + Height / 2.0);
        let (HalfX, HalfY) = (Width / 2.0 - Radius, Height / 2.0 - Radius);
        for PixelY in (Y.floor() as i32).max(0)..((Y + Height).ceil() as i32).min(self.Height) {
            for PixelX in (X.floor() as i32).max(0)..((X + Width).ceil() as i32).min(self.Width) {
                let QX = (PixelX as f32 + 0.5 - CenterX).abs() - HalfX;
                let QY = (PixelY as f32 + 0.5 - CenterY).abs() - HalfY;
                let Distance = (QX.max(0.0).powi(2) + QY.max(0.0).powi(2)).sqrt() + QX.max(QY).min(0.0) - Radius;
                let Coverage = match Thickness {
                    None => (0.5 - Distance).clamp(0.0, 1.0),
                    Some(Size) => (0.5 - Distance).clamp(0.0, 1.0) * (Distance + Size + 0.5).clamp(0.0, 1.0),
                };
                if Coverage > 0.0 {
                    self.blend(PixelX, PixelY, Color, Coverage);
                }
            }
        }
    }

    fn circle(&mut self, X: f32, Y: f32, Radius: f32, Color: Rgba) {
        self.rounded(X - Radius, Y - Radius, Radius * 2.0, Radius * 2.0, Radius, Color);
    }

    fn ring(&mut self, X: f32, Y: f32, Radius: f32, Thickness: f32, Color: Rgba) {
        self.outline(X - Radius, Y - Radius, Radius * 2.0, Radius * 2.0, Radius, Thickness, Color);
    }

    fn text(&mut self, Text: &str, Font: Face, X: f32, Y: f32, Width: f32, Height: f32, Color: Rgba, Align: Align) {
        if Text.is_empty() || Width <= 0.0 {
            return;
        }
        self.Texts.push(TextOp {
            Text: Text.to_string(),
            Font,
            Rect: [X.round() as i32, Y.round() as i32, (X + Width).round() as i32, (Y + Height).round() as i32],
            Color,
            Align,
        });
    }
}

fn bar(Canvas: &mut Canvas, X: f32, Y: f32, Width: f32, Height: f32, Fill: Option<f32>, Time: f32) {
    Canvas.rounded(X, Y, Width, Height, Height / 2.0, Track);
    match Fill {
        Some(Amount) => Canvas.rounded(X, Y, Width * Amount.clamp(0.0, 1.0), Height, Height / 2.0, Accent),
        None => {
            let Phase = (Time * 0.55).fract() * 1.35 - 0.35;
            let Start = (X + Width * Phase).max(X);
            let End = (X + Width * (Phase + 0.35)).min(X + Width);
            if End > Start {
                Canvas.rounded(Start, Y, End - Start, Height, Height / 2.0, Accent);
            }
        }
    }
}

fn atom(Canvas: &mut Canvas, X: f32, Y: f32, Scale: f32, Time: f32) {
    let (Wide, Narrow) = (26.0 * Scale, 9.5 * Scale);
    for Orbit in 0..3 {
        let Tilt = Orbit as f32 * std::f32::consts::PI / 3.0;
        let (Sin, Cos) = Tilt.sin_cos();
        let point = |Angle: f32| {
            let (PointX, PointY) = (Angle.cos() * Wide, Angle.sin() * Narrow);
            (X + PointX * Cos - PointY * Sin, Y + PointX * Sin + PointY * Cos)
        };
        for Step in 0..96 {
            let (DotX, DotY) = point(Step as f32 / 96.0 * std::f32::consts::TAU);
            Canvas.circle(DotX, DotY, 0.75 * Scale, Accent.alpha(0.32));
        }
        let (ElectronX, ElectronY) = point(Time * (1.6 + Orbit as f32 * 0.35) + Orbit as f32 * 2.1);
        Canvas.circle(ElectronX, ElectronY, 3.2 * Scale, Accent);
    }
    let Pulse = 0.5 + 0.5 * (Time * 2.4).sin();
    Canvas.circle(X, Y, (8.0 + Pulse * 2.0) * Scale, Accent.alpha(0.12));
    Canvas.circle(X, Y, 5.0 * Scale, Accent);
}

fn scanLine(Canvas: &mut Canvas, Time: f32) {
    let Width = Canvas.Width as f32;
    Canvas.rounded(0.0, 0.0, Width, 3.0, 0.0, Accent.alpha(0.18));
    let Center = ((Time * 0.3).fract() * 1.4 - 0.2) * Width;
    let Half = Width * 0.12;
    for Column in ((Center - Half).max(0.0) as i32)..((Center + Half).min(Width) as i32) {
        let Strength = 1.0 - ((Column as f32 - Center).abs() / Half);
        for Row in 0..3 {
            Canvas.blend(Column, Row, Accent, Strength * 0.85);
        }
    }
}

fn markIcon(Canvas: &mut Canvas, X: f32, Y: f32, Scale: f32, State: Mark, Time: f32) {
    let Radius = 6.5 * Scale;
    match State {
        Mark::Done => Canvas.circle(X, Y, Radius, Accent),
        Mark::Failed => Canvas.circle(X, Y, Radius, ErrorColor),
        Mark::Running => {
            Canvas.ring(X, Y, Radius, 2.0 * Scale, Accent);
            let Pulse = 0.5 + 0.5 * (Time * 5.0).sin();
            Canvas.circle(X, Y, (2.0 + Pulse * 1.4) * Scale, Accent);
        }
        Mark::Waiting => Canvas.ring(X, Y, Radius, 1.5 * Scale, Dim.alpha(0.7)),
        Mark::Skipped => Canvas.ring(X, Y, Radius, 1.5 * Scale, Dim.alpha(0.4)),
    }
}

fn lineColor(State: Mark) -> Rgba {
    match State {
        Mark::Running => Bright,
        Mark::Done => TextColor,
        Mark::Failed => ErrorColor,
        Mark::Waiting => TextColor.alpha(0.75),
        Mark::Skipped => Dim,
    }
}

fn modRows(Canvas: &mut Canvas, Mods: &[Line], Left: f32, Top: f32, Right: f32, Bottom: f32, Scale: f32, Time: f32) {
    let s = |Value: f32| Value * Scale;
    Canvas.rounded(Left, Top, Right - Left, Bottom - Top, s(10.0), PanelBack);
    Canvas.outline(Left, Top, Right - Left, Bottom - Top, s(10.0), s(1.0), Border);
    let Running = Mods.iter().filter(|Entry| Entry.State == Mark::Done).count();
    let Failed = Mods.iter().filter(|Entry| Entry.State == Mark::Failed).count();
    Canvas.text("MODS", Face::Small, Left + s(18.0), Top + s(12.0), s(120.0), s(22.0), Dim, Align::Left);
    let Summary = match (Mods.len(), Failed) {
        (0, _) => String::new(),
        (_, 0) => format!("{Running} of {} ready", Mods.len()),
        (_, Count) => format!("{Running} ready, {Count} failed"),
    };
    Canvas.text(&Summary, Face::Small, Left + s(120.0), Top + s(12.0), Right - Left - s(138.0), s(22.0), Dim, Align::Right);
    let RowTop = Top + s(44.0);
    let RowHeight = s(30.0);
    if Mods.is_empty() {
        let Middle = (Top + Bottom) / 2.0;
        Canvas.text("No mods installed", Face::Strong, Left + s(18.0), Middle - s(26.0), Right - Left - s(36.0), s(24.0), TextColor.alpha(0.8), Align::Left);
        Canvas.text("Put mod DLLs in SCIENCE/Mods", Face::Small, Left + s(18.0), Middle, Right - Left - s(36.0), s(22.0), Dim, Align::Left);
        return;
    }
    let Fits = (((Bottom - s(10.0)) - RowTop) / RowHeight).floor().max(1.0) as usize;
    let Shown = if Mods.len() > Fits { Fits - 1 } else { Mods.len() };
    let Width = Right - Left;
    for (Index, Entry) in Mods.iter().take(Shown).enumerate() {
        let Y = RowTop + Index as f32 * RowHeight;
        markIcon(Canvas, Left + s(24.0), Y + RowHeight / 2.0, Scale * 0.72, Entry.State, Time);
        let NameWidth = Width * 0.56 - s(40.0);
        Canvas.text(&Entry.Text, Face::Body, Left + s(40.0), Y, NameWidth, RowHeight, lineColor(Entry.State), Align::Left);
        let NoteColor = if Entry.State == Mark::Failed { ErrorColor.alpha(0.85) } else { Dim };
        Canvas.text(&Entry.Note, Face::Small, Left + s(40.0) + NameWidth + s(8.0), Y, Width - NameWidth - s(66.0), RowHeight, NoteColor, Align::Right);
    }
    if Shown < Mods.len() {
        let Y = RowTop + Shown as f32 * RowHeight;
        Canvas.text(&format!("+{} more", Mods.len() - Shown), Face::Small, Left + s(40.0), Y, Width - s(58.0), RowHeight, Dim, Align::Left);
    }
}

pub fn layout(Canvas: &mut Canvas, Shown: &View, Scale: f32, Time: f32, Footer: &[String], Memory: u64) {
    let s = |Value: f32| Value * Scale;
    let (Width, Height) = (Canvas.Width as f32, Canvas.Height as f32);
    Canvas.gradient(BackTop, BackBottom);
    Canvas.outline(0.0, 0.0, Width, Height, s(CornerRadius), s(1.0).max(1.0), Border);
    scanLine(Canvas, Time);
    atom(Canvas, s(70.0), s(74.0), Scale, Time);
    Canvas.text("SCIENCE!", Face::Title, s(114.0), s(30.0), s(420.0), s(64.0), Bright, Align::Left);
    Canvas.text("Mod loader for Abiotic Factor", Face::Body, s(117.0), s(90.0), s(420.0), s(24.0), Dim, Align::Left);
    Canvas.text(&Shown.Version, Face::Strong, Width - s(360.0), s(40.0), s(320.0), s(24.0), TextColor, Align::Right);
    Canvas.text(&Shown.Detail, Face::Small, Width - s(360.0), s(66.0), s(320.0), s(22.0), Dim, Align::Right);
    Canvas.rounded(s(40.0), s(130.0), Width - s(80.0), s(1.0).max(1.0), 0.0, Border);

    let (Left, Right) = (s(40.0), s(486.0));
    Canvas.text(&Shown.Task, Face::Strong, Left, s(150.0), Right - Left - s(110.0), s(26.0), Bright, Align::Left);
    Canvas.text(&Shown.Count, Face::Body, Right - s(110.0), s(150.0), s(110.0), s(26.0), Dim, Align::Right);
    bar(Canvas, Left, s(184.0), Right - Left, s(8.0), Shown.Overall, Time);
    Canvas.text(&Shown.Work, Face::Body, Left, s(200.0), Right - Left, s(26.0), TextColor.alpha(0.85), Align::Left);
    if Shown.WorkProgress.is_some() || !Shown.Work.is_empty() {
        bar(Canvas, Left, s(232.0), Right - Left, s(3.0), Shown.WorkProgress, Time);
    }
    for (Index, Step) in Shown.Steps.iter().enumerate() {
        let Y = s(258.0) + Index as f32 * s(34.0);
        markIcon(Canvas, Left + s(8.0), Y + s(17.0), Scale, Step.State, Time);
        let Font = if Step.State == Mark::Running { Face::Strong } else { Face::Body };
        Canvas.text(&Step.Text, Font, Left + s(28.0), Y, Right - Left - s(150.0), s(34.0), lineColor(Step.State), Align::Left);
        let NoteColor = if Step.State == Mark::Failed { ErrorColor } else { Dim };
        Canvas.text(&Step.Note, Face::Small, Right - s(150.0), Y, s(150.0), s(34.0), NoteColor, Align::Right);
    }

    modRows(Canvas, &Shown.Mods, s(522.0), s(150.0), Width - s(40.0), Height - s(118.0), Scale, Time);

    let FooterTop = Height - s(100.0);
    Canvas.rounded(s(40.0), FooterTop, Width - s(80.0), s(1.0).max(1.0), 0.0, Border);
    Canvas.text(&format!("Memory {} MB", Memory / 1_048_576), Face::Small, Width - s(240.0), FooterTop + s(8.0), s(200.0), s(20.0), Dim, Align::Right);
    let Tail = &Footer[Footer.len().saturating_sub(3)..];
    for (Index, Entry) in Tail.iter().enumerate() {
        let Fade = if Index + 1 == Tail.len() { 0.9 } else { 0.55 };
        Canvas.text(Entry, Face::Mono, s(40.0), FooterTop + s(8.0) + Index as f32 * s(20.0), Width - s(300.0), s(20.0), Dim.mix(TextColor, 0.35).alpha(Fade), Align::Left);
    }
}
