use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use science::Key;
use science_engine::{Canvas, Color, engineFont, findObject, fontClass, installDrawHook, loadObject};
use science_key::{Captured, Chord, addKeybind, cursorPosition, setCapture, setPointerHandler};
use science_log::{CoreSource, Level, LogEntry, debug as writeLog, history, takeAlerts, warn as writeWarn};

const Accent: Color = Color::hex(0x5CF29A);
const PanelBack: Color = Color::hexAlpha(0x0A0E13, 238);
const HeaderBack: Color = Color::hexAlpha(0x111821, 250);
const InputBack: Color = Color::hexAlpha(0x05080B, 250);
const TextColor: Color = Color::hex(0xCDD5DF);
const DimColor: Color = Color::hex(0x6F7B88);
const WarnColor: Color = Color::hex(0xFFC857);
const ErrorColor: Color = Color::hex(0xFF5D6C);
const CrashColor: Color = Color::hex(0xFF5DE0);
const ToastBack: Color = Color::hexAlpha(0x1A0D11, 244);
const ToastBar: Color = Color::hex(0xFF4D5E);
const ToastTitle: Color = Color::hex(0xFF7A86);
const ToastName: Color = Color::hex(0xF4F6F8);
const ToastText: Color = Color::hex(0xC4CAD2);
const SourceColors: [Color; 6] = [
    Color::hex(0x6CC5FF),
    Color::hex(0xB79CFF),
    Color::hex(0xFF9E6C),
    Color::hex(0x7FE3D2),
    Color::hex(0xF2D96B),
    Color::hex(0xFF8FB8),
];
const MonoFont: &str = "/Engine/EngineFonts/DroidSansMono.DroidSansMono";
const ToastLife: f32 = 30.0;
const ToastFade: f32 = 0.6;
const ToastLimit: usize = 4;
const LineLimit: usize = 6000;
const OpenSeconds: f32 = 0.16;
const NoticeFade: f32 = 0.15;
const NoticeBack: Color = Color::hexAlpha(0x0B0F14, 247);
const NoticeTitleColor: Color = Color::hex(0xF4F6F8);

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(Owner: *mut c_void) -> i32;
    fn GetClipboardData(Format: u32) -> *mut c_void;
    fn CloseClipboard() -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalLock(Memory: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(Memory: *mut c_void) -> i32;
}

struct Notice {
    Title: String,
    Body: Vec<String>,
    Born: Option<Instant>,
    Closing: Option<Instant>,
    CloseButton: Option<[f32; 4]>,
}

struct Toast {
    Title: String,
    Source: String,
    Detail: String,
    Born: Instant,
}

#[derive(Clone, Copy)]
struct Metrics {
    ForHeight: f32,
    Unit: f32,
    Scale: f32,
    CharWidth: f32,
    TextHeight: f32,
    LineHeight: f32,
}

enum Outcome {
    Nothing,
    Run(String),
    Close,
}

struct Ui {
    Open: bool,
    Openness: f32,
    LastFrame: Instant,
    Started: Instant,
    Lines: VecDeque<LogEntry>,
    LastSequence: u64,
    Input: Vec<char>,
    Caret: usize,
    History: Vec<String>,
    Browse: Option<usize>,
    Scroll: usize,
    VisibleRows: usize,
    Columns: usize,
    Toasts: Vec<Toast>,
    Shown: Option<Notice>,
    CanvasSize: (f32, f32),
    Verbose: bool,
    Font: usize,
    MonoMissing: bool,
    MonoLoads: u32,
    Sizes: Option<Metrics>,
}

static State: Mutex<Option<Ui>> = Mutex::new(None);

fn withUi<T>(Run: impl FnOnce(&mut Ui) -> T) -> Option<T> {
    let Ok(mut Guard) = State.lock() else { return None };
    Some(Run(Guard.get_or_insert_with(Ui::new)))
}

pub fn start() {
    match installDrawHook(paint) {
        Ok(()) => writeLog("overlay hooked into the viewport"),
        Err(Problem) => writeWarn(&format!("overlay unavailable: {Problem}")),
    }
    addKeybind(CoreSource, "OpenConsole", "SCIENCE!", Chord::plain(Key::Tilde), Arc::new(toggle));
    setPointerHandler(Some(Arc::new(|X: f32, Y: f32| withUi(|Ui| Ui.clickAt(X, Y)).unwrap_or(false))));
    if crate::settings::enabled("ConsoleOnStart") {
        toggle();
    }
    if crate::settings::enabled("PreviewModsNotice") {
        showNotice(crate::official::NoticeTitle, crate::official::NoticeBody);
    }
}


pub fn toggle() {
    let Open = withUi(|Ui| {
        Ui.Open = !Ui.Open;
        Ui.Browse = None;
        if Ui.Open
            && let Some(Leaving) = Instant::now().checked_sub(Duration::from_secs_f32(ToastLife - ToastFade))
        {
            for Card in Ui.Toasts.iter_mut() {
                Card.Born = Card.Born.min(Leaving);
            }
        }
        Ui.Open
    })
    .unwrap_or(false);
    setCapture(if Open { Some(Arc::new(onInput)) } else { None });
}

pub fn showNotice(Title: &str, Body: &[&str]) {
    withUi(|Ui| {
        Ui.Shown = Some(Notice { Title: Title.to_string(), Body: Body.iter().map(|Line| Line.to_string()).collect(), Born: None, Closing: None, CloseButton: None });
    });
}

pub fn setVerbose(On: bool) {
    withUi(|Ui| {
        Ui.Verbose = On;
        Ui.Scroll = 0;
        Ui.Lines = history(0).into_iter().filter(|Entry| On || Entry.LogLevel != Level::Debug).collect();
        Ui.LastSequence = Ui.Lines.back().map(|Entry| Entry.Sequence).unwrap_or(Ui.LastSequence);
    });
}

pub fn clear() {
    withUi(|Ui| {
        Ui.Lines.clear();
        Ui.Scroll = 0;
    });
}

fn onInput(Input: &Captured) {
    match withUi(|Ui| Ui.handle(Input)).unwrap_or(Outcome::Nothing) {
        Outcome::Run(Command) => crate::console::run(&Command),
        Outcome::Close => {
            withUi(|Ui| Ui.Open = false);
            setCapture(None);
        }
        Outcome::Nothing => {}
    }
}

fn paint(Target: &Canvas) {
    science_key::gameFrame(Target.Client);
    crate::settingsmenu::tick();
    let Ok(mut Guard) = State.lock() else { return };
    Guard.get_or_insert_with(Ui::new).frame(Target);
}

fn clipboardText() -> String {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return String::new();
        }
        let Handle = GetClipboardData(13);
        let mut Text = String::new();
        if !Handle.is_null() {
            let Data = GlobalLock(Handle) as *const u16;
            if !Data.is_null() {
                let mut Length = 0usize;
                while *Data.add(Length) != 0 && Length < 4096 {
                    Length += 1;
                }
                Text = String::from_utf16_lossy(std::slice::from_raw_parts(Data, Length));
                GlobalUnlock(Handle);
            }
        }
        CloseClipboard();
        Text
    }
}

fn sourceColor(Source: &str) -> Color {
    if Source == CoreSource {
        return Accent;
    }
    let Hash = Source.bytes().fold(5381u32, |Total, Byte| Total.wrapping_mul(33) ^ Byte as u32);
    SourceColors[(Hash as usize) % SourceColors.len()]
}

fn levelColor(Chosen: Level) -> Color {
    match Chosen {
        Level::Debug => DimColor,
        Level::Info => TextColor,
        Level::Warn => WarnColor,
        Level::Error => ErrorColor,
        Level::Crash => CrashColor,
    }
}

fn clean(Text: &str) -> String {
    Text.chars().map(|Letter| if Letter.is_control() { ' ' } else { Letter }).collect()
}

fn wrap(Text: &str, Columns: usize, MaxLines: usize) -> Vec<String> {
    let Columns = Columns.max(8);
    let mut Lines: Vec<String> = Vec::new();
    let mut Current = String::new();
    for Word in clean(Text).split(' ').filter(|Word| !Word.is_empty()) {
        let mut Word: Vec<char> = Word.chars().collect();
        while Word.len() > Columns {
            if !Current.is_empty() {
                Lines.push(std::mem::take(&mut Current));
            }
            Lines.push(Word.drain(..Columns).collect());
        }
        let Needed = Current.chars().count() + if Current.is_empty() { 0 } else { 1 } + Word.len();
        if Needed > Columns && !Current.is_empty() {
            Lines.push(std::mem::take(&mut Current));
        }
        if !Current.is_empty() {
            Current.push(' ');
        }
        Current.extend(Word);
    }
    if !Current.is_empty() {
        Lines.push(Current);
    }
    if Lines.len() > MaxLines {
        Lines.truncate(MaxLines);
        if let Some(Last) = Lines.last_mut() {
            let Kept: String = Last.chars().take(Columns.saturating_sub(3)).collect();
            *Last = format!("{Kept}...");
        }
    }
    Lines
}

fn rowsFor(Entry: &LogEntry, Columns: usize) -> usize {
    let Total = Entry.Source.chars().count() + 3 + Entry.Text.chars().count();
    if Total <= Columns { 1 } else { 1 + (Total - Columns).div_ceil(Columns.saturating_sub(2).max(1)) }
}

impl Ui {
    fn new() -> Ui {
        Ui {
            Open: false,
            Openness: 0.0,
            LastFrame: Instant::now(),
            Started: Instant::now(),
            Lines: VecDeque::new(),
            LastSequence: 0,
            Input: Vec::new(),
            Caret: 0,
            History: Vec::new(),
            Browse: None,
            Scroll: 0,
            VisibleRows: 10,
            Columns: 80,
            Toasts: Vec::new(),
            Shown: None,
            CanvasSize: (0.0, 0.0),
            Verbose: false,
            Font: 0,
            MonoMissing: false,
            MonoLoads: 0,
            Sizes: None,
        }
    }

    fn handle(&mut self, Input: &Captured) -> Outcome {
        match Input {
            Captured::Char(Typed) => {
                if !Typed.is_control() {
                    self.Input.insert(self.Caret.min(self.Input.len()), *Typed);
                    self.Caret = (self.Caret + 1).min(self.Input.len());
                }
            }
            Captured::Wheel(Steps) => self.scrollBy(*Steps * 3),
            Captured::Key { Key: Pressed, Ctrl, .. } => match Pressed {
                Key::Enter => {
                    let Text: String = self.Input.drain(..).collect();
                    self.Caret = 0;
                    self.Browse = None;
                    self.Scroll = 0;
                    if Text.trim().is_empty() {
                        return Outcome::Nothing;
                    }
                    if self.History.last() != Some(&Text) {
                        self.History.push(Text.clone());
                    }
                    return Outcome::Run(Text);
                }
                Key::Escape => return Outcome::Close,
                Key::BackSpace => {
                    if self.Caret > 0 && self.Caret <= self.Input.len() {
                        self.Caret -= 1;
                        self.Input.remove(self.Caret);
                    }
                }
                Key::Delete => {
                    if self.Caret < self.Input.len() {
                        self.Input.remove(self.Caret);
                    }
                }
                Key::Left => self.Caret = self.Caret.saturating_sub(1),
                Key::Right => self.Caret = (self.Caret + 1).min(self.Input.len()),
                Key::Home => self.Caret = 0,
                Key::End => self.Caret = self.Input.len(),
                Key::Up => {
                    if !self.History.is_empty() {
                        let Index = match self.Browse {
                            None => self.History.len() - 1,
                            Some(Index) => Index.saturating_sub(1),
                        };
                        self.Browse = Some(Index);
                        self.Input = self.History[Index].chars().collect();
                        self.Caret = self.Input.len();
                    }
                }
                Key::Down => {
                    if let Some(Index) = self.Browse {
                        if Index + 1 < self.History.len() {
                            self.Browse = Some(Index + 1);
                            self.Input = self.History[Index + 1].chars().collect();
                        } else {
                            self.Browse = None;
                            self.Input.clear();
                        }
                        self.Caret = self.Input.len();
                    }
                }
                Key::PageUp => self.scrollBy(self.VisibleRows.saturating_sub(2).max(1) as i32),
                Key::PageDown => self.scrollBy(-(self.VisibleRows.saturating_sub(2).max(1) as i32)),
                Key::L if *Ctrl => {
                    self.Lines.clear();
                    self.Scroll = 0;
                }
                Key::V if *Ctrl => {
                    for Typed in clean(&clipboardText()).chars() {
                        self.Input.insert(self.Caret.min(self.Input.len()), Typed);
                        self.Caret = (self.Caret + 1).min(self.Input.len());
                    }
                }
                _ => {}
            },
        }
        Outcome::Nothing
    }

    fn scrollBy(&mut self, Rows: i32) {
        let Total: usize = self.Lines.iter().map(|Entry| rowsFor(Entry, self.Columns)).sum();
        let Limit = Total.saturating_sub(self.VisibleRows);
        let Next = (self.Scroll as i64 + Rows as i64).clamp(0, Limit as i64);
        self.Scroll = Next as usize;
    }

    fn pull(&mut self) {
        for Entry in history(self.LastSequence) {
            self.LastSequence = Entry.Sequence;
            if Entry.LogLevel == Level::Debug && !self.Verbose {
                continue;
            }
            if self.Scroll > 0 {
                self.Scroll += rowsFor(&Entry, self.Columns);
            }
            self.Lines.push_back(Entry);
        }
        while self.Lines.len() > LineLimit {
            self.Lines.pop_front();
        }
        for Raised in takeAlerts() {
            self.Toasts.push(Toast { Title: Raised.Title, Source: Raised.Source, Detail: Raised.Detail, Born: Instant::now() });
        }
        while self.Toasts.len() > ToastLimit {
            self.Toasts.remove(0);
        }
    }

    fn currentFont(&mut self) -> usize {
        if !self.MonoMissing {
            let Class = fontClass();
            let mut Found = findObject(Class, MonoFont);
            if Found == 0 {
                Found = loadObject(Class, MonoFont);
                self.MonoLoads += 1;
                if Found != 0 {
                    if self.MonoLoads == 1 {
                        writeLog("overlay: using DroidSansMono");
                    } else {
                        writeLog(&format!("overlay: font reloaded after garbage collection ({} times)", self.MonoLoads - 1));
                    }
                }
            }
            if Found != 0 {
                return Found;
            }
            self.MonoMissing = true;
            writeWarn("overlay: DroidSansMono did not load; using the engine's small font");
        }
        engineFont("SmallFont")
    }

    fn clickAt(&mut self, X: f32, Y: f32) -> bool {
        let (Width, Height) = self.CanvasSize;
        let Some(Shown) = self.Shown.as_mut() else { return false };
        if Shown.Closing.is_some() {
            return false;
        }
        let Some([Left, Top, Size, _]) = Shown.CloseButton else { return false };
        let (PointX, PointY) = (X * Width, Y * Height);
        if PointX >= Left && PointX <= Left + Size && PointY >= Top && PointY <= Top + Size {
            Shown.Closing = Some(Instant::now());
            return true;
        }
        false
    }

    fn metrics(&mut self, Target: &Canvas, Height: f32) -> Option<Metrics> {
        if let Some(Known) = self.Sizes
            && Known.ForHeight == Height
        {
            return Some(Known);
        }
        let (Width1, Height1) = Target.measure(self.Font, 1.0, "M");
        if Width1 <= 0.0 || Height1 <= 0.0 {
            return None;
        }
        let Unit = (Height / 1080.0).max(0.75);
        let TextHeight = 16.0 * Unit;
        let Scale = TextHeight / Height1;
        let Built = Metrics { ForHeight: Height, Unit, Scale, CharWidth: Width1 * Scale, TextHeight, LineHeight: TextHeight * 1.22 };
        writeLog(&format!("overlay font: {:.1} x {:.1} px per glyph at scale 1, drawing at {:.2}", Width1, Height1, Scale));
        self.Sizes = Some(Built);
        Some(Built)
    }

    fn frame(&mut self, Target: &Canvas) {
        let Now = Instant::now();
        let Delta = Now.duration_since(self.LastFrame).as_secs_f32().min(0.1);
        self.LastFrame = Now;
        self.pull();
        let (Width, Height) = Target.size();
        if Width < 64.0 || Height < 64.0 {
            return;
        }
        self.CanvasSize = (Width, Height);
        if self.Shown.as_ref().and_then(|Shown| Shown.Closing).map(|Closing| Now.duration_since(Closing).as_secs_f32() >= NoticeFade).unwrap_or(false) {
            self.Shown = None;
        }
        if self.Openness <= 0.001 && !self.Open && self.Toasts.is_empty() && self.Shown.is_none() {
            return;
        }
        self.Font = self.currentFont();
        if self.Font == 0 {
            return;
        }
        let Some(Sizes) = self.metrics(Target, Height) else { return };
        let Goal = if self.Open { 1.0 } else { 0.0 };
        let Step = Delta / OpenSeconds;
        self.Openness = if self.Openness < Goal { (self.Openness + Step).min(Goal) } else { (self.Openness - Step).max(Goal) };
        if self.Openness > 0.001 {
            self.drawConsole(Target, Width, Height, Sizes);
        }
        self.drawNotice(Target, Width, Height, Sizes, Now);
        self.drawToasts(Target, Width, Height, Sizes, Now);
    }

    fn drawConsole(&mut self, Target: &Canvas, Width: f32, Height: f32, Sizes: Metrics) {
        let Unit = Sizes.Unit;
        let Font = self.Font;
        let Scale = Sizes.Scale;
        let Full = (Height * 0.46).round();
        let Eased = 1.0 - (1.0 - self.Openness).powi(3);
        let Top = -(1.0 - Eased) * Full;
        let Pad = 14.0 * Unit;
        let Line = (1.5 * Unit).max(1.0);
        let centred = |RowTop: f32, RowHeight: f32| RowTop + (RowHeight - Sizes.TextHeight) / 2.0;

        Target.fill(0.0, Top, Width, Full, PanelBack);
        let HeaderHeight = Sizes.LineHeight * 1.7;
        Target.fill(0.0, Top, Width, HeaderHeight, HeaderBack);
        Target.text(Font, Pad, centred(Top, HeaderHeight), Scale, Accent, "SCIENCE!");
        let (Loaded, Failed) = crate::mods::summary();
        let Info = format!("v{}   {} side   {} mod{} loaded   {} failed", crate::Version, crate::runningSide().name(), Loaded, if Loaded == 1 { "" } else { "s" }, Failed);
        Target.text(Font, Pad + 11.0 * Sizes.CharWidth, centred(Top, HeaderHeight), Scale, if Failed > 0 { ErrorColor } else { DimColor }, &Info);
        let Hint = "~ close   PgUp/PgDn scroll   help";
        Target.text(Font, Width - Pad - Hint.len() as f32 * Sizes.CharWidth, centred(Top, HeaderHeight), Scale, DimColor, Hint);
        Target.fill(0.0, Top + HeaderHeight, Width, Line, Accent.fade(0.85));

        let InputHeight = Sizes.LineHeight * 1.7;
        let InputTop = Top + Full - InputHeight;
        Target.fill(0.0, InputTop, Width, InputHeight, InputBack);
        Target.fill(0.0, InputTop, Width, Line, Accent.fade(0.25));
        Target.fill(0.0, Top + Full, Width, Line, Accent.fade(0.5));
        let InputY = centred(InputTop, InputHeight);
        Target.text(Font, Pad, InputY, Scale, Accent, ">");
        let Room = (((Width - Pad * 2.0) / Sizes.CharWidth) as usize).saturating_sub(3).max(8);
        let First = self.Caret.saturating_sub(Room.saturating_sub(1)).min(self.Input.len());
        let Shown: String = self.Input[First..].iter().take(Room).collect();
        Target.text(Font, Pad + 2.0 * Sizes.CharWidth, InputY, Scale, TextColor, &Shown);
        if self.Started.elapsed().as_secs_f32() % 1.0 < 0.55 {
            let CaretX = Pad + (2 + self.Caret - First) as f32 * Sizes.CharWidth;
            Target.fill(CaretX, InputY, (2.0 * Unit).max(1.0), Sizes.TextHeight, Accent);
        }

        let AreaTop = Top + HeaderHeight + Line + Pad * 0.5;
        let AreaBottom = InputTop - Pad * 0.5;
        let Rows = (((AreaBottom - AreaTop) / Sizes.LineHeight).floor() as usize).max(1);
        let Columns = (((Width - Pad * 2.0) / Sizes.CharWidth).floor() as usize).max(20);
        self.VisibleRows = Rows;
        self.Columns = Columns;

        let mut Skip = self.Scroll;
        let mut Drawn = 0usize;
        for Entry in self.Lines.iter().rev() {
            if Drawn >= Rows {
                break;
            }
            let Tag = format!("[{}] ", Entry.Source);
            let TagLength = Tag.chars().count();
            let Body: Vec<char> = clean(&Entry.Text).chars().collect();
            let mut Pieces: Vec<(usize, String)> = Vec::new();
            let FirstRoom = Columns.saturating_sub(TagLength).max(1);
            Pieces.push((0, Body.iter().take(FirstRoom).collect()));
            let mut Offset = FirstRoom.min(Body.len());
            let ContinueRoom = Columns.saturating_sub(2).max(1);
            while Offset < Body.len() {
                let End = (Offset + ContinueRoom).min(Body.len());
                Pieces.push((2, Body[Offset..End].iter().collect()));
                Offset = End;
            }
            for (Index, (Indent, Piece)) in Pieces.iter().enumerate().rev() {
                if Skip > 0 {
                    Skip -= 1;
                    continue;
                }
                if Drawn >= Rows {
                    break;
                }
                let RowY = AreaBottom - (Drawn + 1) as f32 * Sizes.LineHeight;
                let mut X = Pad + *Indent as f32 * Sizes.CharWidth;
                if Index == 0 {
                    Target.text(Font, Pad, RowY, Scale, sourceColor(&Entry.Source), &Tag);
                    X = Pad + TagLength as f32 * Sizes.CharWidth;
                }
                Target.text(Font, X, RowY, Scale, levelColor(Entry.LogLevel), Piece);
                Drawn += 1;
            }
        }
        if self.Scroll > 0 {
            let Notice = format!(" scrolled up {} line{}, PgDn to return ", self.Scroll, if self.Scroll == 1 { "" } else { "s" });
            let NoticeWidth = Notice.len() as f32 * Sizes.CharWidth;
            let NoticeY = AreaBottom - Sizes.LineHeight;
            Target.fill(Width - Pad - NoticeWidth, NoticeY, NoticeWidth, Sizes.LineHeight, Accent.fade(0.9));
            Target.text(Font, Width - Pad - NoticeWidth, NoticeY + (Sizes.LineHeight - Sizes.TextHeight) / 2.0, Scale, Color::hex(0x07110B), &Notice);
        }
    }

    fn drawNotice(&mut self, Target: &Canvas, Width: f32, Height: f32, Sizes: Metrics, Now: Instant) {
        let Font = self.Font;
        let Some(Shown) = self.Shown.as_mut() else { return };
        let Born = *Shown.Born.get_or_insert(Now);
        let Age = Now.duration_since(Born).as_secs_f32().max(0.0);
        let Entering = (Age / 0.2).min(1.0);
        let Eased = 1.0 - (1.0 - Entering).powi(3);
        let Leaving = Shown.Closing.map(|Closing| 1.0 - (Now.duration_since(Closing).as_secs_f32() / NoticeFade).clamp(0.0, 1.0)).unwrap_or(1.0);
        let Alpha = Entering.min(Leaving);
        let Unit = Sizes.Unit;
        let Grow = 1.15;
        let BodyScale = Sizes.Scale * Grow;
        let LineHeight = Sizes.LineHeight * Grow;
        let CharWidth = Sizes.CharWidth * Grow;
        let Pad = 26.0 * Unit;
        let CardWidth = (760.0 * Unit).min(Width - 80.0 * Unit);
        let Columns = ((CardWidth - Pad * 2.0) / CharWidth).floor() as usize;
        let TitleScale = Sizes.Scale * 1.7;
        let TitleHeight = Sizes.TextHeight * 1.7;
        let Paragraphs: Vec<Vec<String>> = Shown.Body.iter().map(|Paragraph| wrap(Paragraph, Columns, 8)).collect();
        let BodyLines: usize = Paragraphs.iter().map(Vec::len).sum();
        let Gap = LineHeight * 0.55;
        let CardHeight = Pad * 2.0 + Sizes.LineHeight + TitleHeight + 16.0 * Unit + BodyLines as f32 * LineHeight + Gap * Paragraphs.len().saturating_sub(1) as f32;
        let X = ((Width - CardWidth) / 2.0).round();
        let Y = ((Height - CardHeight) / 2.0 - 40.0 * Unit + (1.0 - Eased) * 14.0 * Unit).round();
        let Edge = (1.5 * Unit).max(1.0);
        Target.fill(X, Y, CardWidth, CardHeight, NoticeBack.fade(Alpha));
        Target.fill(X, Y, CardWidth, 4.0 * Unit, WarnColor.fade(Alpha));
        Target.fill(X, Y + CardHeight - Edge, CardWidth, Edge, Accent.fade(0.3 * Alpha));
        Target.fill(X, Y, Edge, CardHeight, Accent.fade(0.3 * Alpha));
        Target.fill(X + CardWidth - Edge, Y, Edge, CardHeight, Accent.fade(0.3 * Alpha));
        let ButtonSize = (34.0 * Unit).round();
        let ButtonLeft = X + CardWidth - ButtonSize - 12.0 * Unit;
        let ButtonTop = Y + 14.0 * Unit;
        Shown.CloseButton = Some([ButtonLeft, ButtonTop, ButtonSize, ButtonSize]);
        let Hovered = cursorPosition()
            .map(|(PointX, PointY)| {
                let (PointX, PointY) = (PointX * Width, PointY * Height);
                PointX >= ButtonLeft && PointX <= ButtonLeft + ButtonSize && PointY >= ButtonTop && PointY <= ButtonTop + ButtonSize
            })
            .unwrap_or(false);
        Target.fill(ButtonLeft, ButtonTop, ButtonSize, ButtonSize, if Hovered { Color::hexAlpha(0x2A3540, 255).fade(Alpha) } else { Color::hexAlpha(0x161D24, 255).fade(Alpha) });
        let MarkScale = Sizes.Scale * 1.3;
        let MarkX = ButtonLeft + (ButtonSize - Sizes.CharWidth * 1.3) / 2.0;
        let MarkY = ButtonTop + (ButtonSize - Sizes.TextHeight * 1.3) / 2.0;
        Target.text(Font, MarkX, MarkY, MarkScale, if Hovered { NoticeTitleColor.fade(Alpha) } else { DimColor.fade(Alpha) }, "x");
        let TextX = X + Pad;
        let mut RowY = Y + Pad;
        Target.text(Font, TextX, RowY, Sizes.Scale, Accent.fade(Alpha), "SCIENCE!");
        RowY += Sizes.LineHeight;
        Target.text(Font, TextX, RowY, TitleScale, NoticeTitleColor.fade(Alpha), &Shown.Title);
        RowY += TitleHeight + 16.0 * Unit;
        for (Index, Paragraph) in Paragraphs.iter().enumerate() {
            if Index > 0 {
                RowY += Gap;
            }
            for Line in Paragraph {
                Target.text(Font, TextX, RowY, BodyScale, TextColor.fade(Alpha), Line);
                RowY += LineHeight;
            }
        }
    }

    fn drawToasts(&mut self, Target: &Canvas, Width: f32, Height: f32, Sizes: Metrics, Now: Instant) {
        self.Toasts.retain(|Card| Now.duration_since(Card.Born).as_secs_f32() < ToastLife);
        if self.Toasts.is_empty() {
            return;
        }
        let Unit = Sizes.Unit;
        let Scale = Sizes.Scale;
        let CardWidth = (540.0 * Unit).min(Width - 40.0 * Unit);
        let Pad = 14.0 * Unit;
        let Bar = 4.0 * Unit;
        let Margin = 24.0 * Unit;
        let Columns = ((CardWidth - Pad * 2.0 - Bar) / Sizes.CharWidth).floor() as usize;
        let mut Bottom = Height - Margin;
        for Card in self.Toasts.iter().rev() {
            let Age = Now.duration_since(Card.Born).as_secs_f32();
            let Entering = (Age / 0.22).min(1.0);
            let Eased = 1.0 - (1.0 - Entering).powi(3);
            let Alpha = ((ToastLife - Age) / ToastFade).clamp(0.0, 1.0);
            let Detail = wrap(&Card.Detail, Columns, 4);
            let Rows = 3 + Detail.len();
            let CardHeight = Pad * 2.0 + Rows as f32 * Sizes.LineHeight + 6.0 * Unit;
            let X = Width - Margin - CardWidth + (1.0 - Eased) * (CardWidth + Margin);
            let Y = Bottom - CardHeight;
            Target.fill(X, Y, CardWidth, CardHeight, ToastBack.fade(Alpha));
            Target.fill(X, Y, Bar, CardHeight, ToastBar.fade(Alpha));
            let TextX = X + Bar + Pad;
            let mut RowY = Y + Pad;
            Target.text(self.Font, TextX, RowY, Scale, ToastTitle.fade(Alpha), &Card.Title);
            RowY += Sizes.LineHeight;
            Target.text(self.Font, TextX, RowY, Scale, ToastName.fade(Alpha), &Card.Source);
            RowY += Sizes.LineHeight + 6.0 * Unit;
            for Piece in &Detail {
                Target.text(self.Font, TextX, RowY, Scale, ToastText.fade(Alpha), Piece);
                RowY += Sizes.LineHeight;
            }
            Target.text(self.Font, TextX, RowY, Scale, DimColor.fade(Alpha), "~ opens the console for details");
            Bottom = Y - 10.0 * Unit;
        }
    }
}
