use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use science::Key;
use science::ui::{self, Align, Anchor, Color, Element, Font, Panel, UiEvent};
use science_engine::{Canvas, installDrawHook};
use science_key::{Captured, Chord, addKeybind, setCapture, setPointerHandler};
use science_log::{CoreSource, Level, LogEntry, debug as writeLog, history, takeAlerts, warn as writeWarn};

const Accent: Color = Color::hex(0x5CF29A);
const PanelBack: Color = Color::hex(0x0A0E13).alpha(0.93);
const HeaderBack: Color = Color::hex(0x111821).alpha(0.98);
const InputBack: Color = Color::hex(0x05080B).alpha(0.98);
const TextColor: Color = Color::hex(0xCDD5DF);
const DimColor: Color = Color::hex(0x6F7B88);
const WarnColor: Color = Color::hex(0xFFC857);
const ErrorColor: Color = Color::hex(0xFF5D6C);
const CrashColor: Color = Color::hex(0xFF5DE0);
const ToastBack: Color = Color::hex(0x1A0D11).alpha(0.96);
const ToastBar: Color = Color::hex(0xFF4D5E);
const ToastTitle: Color = Color::hex(0xFF7A86);
const ToastName: Color = Color::hex(0xF4F6F8);
const ToastText: Color = Color::hex(0xC4CAD2);
const NoticeBack: Color = Color::hex(0x0B0F14).alpha(0.97);
const NoticeTitleColor: Color = Color::hex(0xF4F6F8);
const ButtonIdle: Color = Color::hex(0x161D24);
const ButtonHover: Color = Color::hex(0x2A3540);
const SourceColors: [Color; 6] = [
    Color::hex(0x6CC5FF),
    Color::hex(0xB79CFF),
    Color::hex(0xFF9E6C),
    Color::hex(0x7FE3D2),
    Color::hex(0xF2D96B),
    Color::hex(0xFF8FB8),
];
const TextSize: f32 = 16.0;
const LineHeight: f32 = 19.5;
const Pad: f32 = 14.0;
const Edge: f32 = 1.5;
const ToastLife: f32 = 30.0;
const ToastFade: f32 = 0.6;
const ToastLimit: usize = 4;
const ToastWidth: f32 = 540.0;
const ToastMargin: f32 = 24.0;
const LineLimit: usize = 6000;
const OpenSeconds: f32 = 0.16;
const NoticeFade: f32 = 0.15;
const NoticeWidth: f32 = 760.0;
const ConsoleLayer: i32 = 1000;
const NoticeLayer: i32 = 1001;
const ToastLayer: i32 = 1002;

static NoticeCloseWanted: AtomicBool = AtomicBool::new(false);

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

struct NoticeRow {
    Tag: String,
    TagColor: Color,
    Text: String,
}

struct Notice {
    Title: String,
    Body: Vec<String>,
    Rows: Vec<NoticeRow>,
    Hint: String,
    Bar: Color,
    Cursor: bool,
    Born: Option<Instant>,
    Closing: Option<Instant>,
    View: Option<Panel>,
}

struct Toast {
    Title: String,
    Source: String,
    Detail: String,
    Born: Instant,
    View: Option<(Panel, f32)>,
}

#[derive(Clone, PartialEq)]
struct RowState {
    Text: String,
    X: f32,
    Y: f32,
    Paint: [f32; 4],
    Shown: bool,
}

struct Row {
    Item: Element,
    Last: Option<RowState>,
}

struct ConsoleView {
    Root: Panel,
    Background: Element,
    Header: Element,
    HeaderLine: Element,
    Title: Element,
    Info: Element,
    Hint: Element,
    InputPanel: Element,
    InputLine: Element,
    BottomLine: Element,
    Prompt: Element,
    InputText: Element,
    Caret: Element,
    ScrollBack: Element,
    ScrollText: Element,
    Probe: Element,
    Rows: Vec<Row>,
    LastScreen: (f32, f32),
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
    Verbose: bool,
    Console: Option<ConsoleView>,
    CharWidth: f32,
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
    setPointerHandler(Some(Arc::new(|Event: &science_key::PointerEvent| science_ui::pointer(Event))));
    if crate::settings::enabled("ConsoleOnStart") {
        toggle();
    }
    if crate::settings::enabled("PreviewModsNotice") {
        showNotice(crate::official::NoticeTitle, crate::official::NoticeBody);
    }
}

pub fn isOpen() -> bool {
    withUi(|Ui| Ui.Open).unwrap_or(false)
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

fn present(Shown: Notice) {
    withUi(|Ui| {
        if let Some(Old) = Ui.Shown.take().and_then(|Old| Old.View) {
            Old.destroy();
        }
        NoticeCloseWanted.store(false, Ordering::Relaxed);
        Ui.Shown = Some(Shown);
    });
}

pub fn showNotice(Title: &str, Body: &[&str]) {
    present(Notice {
        Title: Title.to_string(),
        Body: Body.iter().map(|Line| Line.to_string()).collect(),
        Rows: Vec::new(),
        Hint: String::new(),
        Bar: WarnColor,
        Cursor: false,
        Born: None,
        Closing: None,
        View: None,
    });
}

pub fn showRejection(Refused: science_server::Rejection) {
    let Rows = Refused
        .Rows
        .iter()
        .map(|Row| {
            let (Tag, TagColor) = match Row.Kind {
                science_server::RowKind::Missing => ("MISSING", ErrorColor),
                science_server::RowKind::Version => ("VERSION", WarnColor),
                science_server::RowKind::Extra => ("EXTRA", SourceColors[0]),
            };
            NoticeRow { Tag: Tag.to_string(), TagColor, Text: format!("{}  {}", Row.Name, Row.Detail) }
        })
        .collect();
    present(Notice {
        Title: Refused.Title,
        Body: vec![Refused.Summary],
        Rows,
        Hint: "MISSING: install it. VERSION: get the server's version. EXTRA: turn it off in SCIENCE/LoadOrder.ini.".to_string(),
        Bar: ErrorColor,
        Cursor: true,
        Born: None,
        Closing: None,
        View: None,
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
    if let Ok(mut Guard) = State.lock() {
        Guard.get_or_insert_with(Ui::new).update();
    }
    science_ui::frame(Target);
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

fn ease(Value: f32) -> f32 {
    1.0 - (1.0 - Value.clamp(0.0, 1.0)).powi(3)
}

fn label(Root: Panel, Name: &str, Content: &str, Size: f32, Paint: Color) -> Element {
    Root.text(Name, Content).font(Font::Mono).fontSize(Size).color(Paint)
}

fn colorValues(Paint: Color) -> [f32; 4] {
    [Paint.R, Paint.G, Paint.B, Paint.A]
}

impl ConsoleView {
    fn build() -> ConsoleView {
        let Root = ui::panel("console").anchor(Anchor::TopLeft).layer(ConsoleLayer);
        ConsoleView {
            Background: Root.rect("background").color(PanelBack),
            Header: Root.rect("header").color(HeaderBack),
            HeaderLine: Root.rect("header-line").color(Accent.alpha(0.85)),
            Title: label(Root, "title", "SCIENCE!", TextSize, Accent),
            Info: label(Root, "info", "", TextSize, DimColor),
            Hint: label(Root, "hint", "~ close   PgUp/PgDn scroll   help", TextSize, DimColor).align(Align::End, Align::Start),
            InputPanel: Root.rect("input").color(InputBack),
            InputLine: Root.rect("input-line").color(Accent.alpha(0.25)),
            BottomLine: Root.rect("bottom-line").color(Accent.alpha(0.5)),
            Prompt: label(Root, "prompt", ">", TextSize, Accent),
            InputText: label(Root, "input-text", "", TextSize, TextColor),
            Caret: Root.rect("caret").color(Accent),
            ScrollBack: Root.rect("scroll-back").color(Accent.alpha(0.9)).hide(),
            ScrollText: label(Root, "scroll-text", "", TextSize, Color::hex(0x07110B)).hide(),
            Probe: label(Root, "probe", "MMMMMMMMMM", TextSize, Color::Clear),
            Rows: Vec::new(),
            Root,
            LastScreen: (0.0, 0.0),
        }
    }

    fn layout(&mut self, Width: f32, Height: f32) {
        if self.LastScreen == (Width, Height) {
            return;
        }
        self.LastScreen = (Width, Height);
        let Full = (Height * 0.46).round();
        let Header = LineHeight * 1.7;
        let Input = LineHeight * 1.7;
        let InputTop = Full - Input;
        let centred = |Top: f32, Space: f32| Top + (Space - TextSize) / 2.0;
        self.Root.size(Width, Full + Edge);
        self.Background.bounds(0.0, 0.0, Width, Full);
        self.Header.bounds(0.0, 0.0, Width, Header);
        self.HeaderLine.bounds(0.0, Header, Width, Edge);
        self.Title.bounds(Pad, centred(0.0, Header), 200.0, TextSize);
        self.Hint.bounds(Pad, centred(0.0, Header), Width - Pad * 2.0, TextSize);
        self.InputPanel.bounds(0.0, InputTop, Width, Input);
        self.InputLine.bounds(0.0, InputTop, Width, Edge);
        self.BottomLine.bounds(0.0, Full, Width, Edge);
        self.Prompt.bounds(Pad, centred(InputTop, Input), 20.0, TextSize);
        self.InputText.bounds(Pad, centred(InputTop, Input), Width - Pad * 2.0, TextSize);
        self.Probe.bounds(0.0, -200.0, 400.0, TextSize);
    }
}

fn buildNotice(Shown: &Notice, CharWidth: f32) -> Panel {
    let Root = ui::panel("notice").anchor(Anchor::Center).layer(NoticeLayer);
    let Grow = 1.15;
    let BodySize = TextSize * Grow;
    let BodyLine = LineHeight * Grow;
    let PadNotice = 26.0;
    let TitleSize = TextSize * 1.7;
    let Columns = ((NoticeWidth - PadNotice * 2.0) / (CharWidth * Grow)).floor() as usize;
    let Paragraphs: Vec<Vec<String>> = Shown.Body.iter().map(|Paragraph| wrap(Paragraph, Columns, 8)).collect();
    let BodyLines: usize = Paragraphs.iter().map(Vec::len).sum();
    let Gap = BodyLine * 0.55;
    let TagWidth = CharWidth * Grow * 9.0;
    let RowColumns = ((NoticeWidth - PadNotice * 2.0 - TagWidth) / (CharWidth * Grow)).floor() as usize;
    let ShownRows: Vec<(&NoticeRow, Vec<String>)> = Shown.Rows.iter().take(12).map(|Row| (Row, wrap(&Row.Text, RowColumns, 2))).collect();
    let RowLines: usize = ShownRows.iter().map(|(_, Lines)| Lines.len()).sum::<usize>() + usize::from(Shown.Rows.len() > 12);
    let HintLines = if Shown.Hint.is_empty() { Vec::new() } else { wrap(&Shown.Hint, Columns, 4) };
    let RowBlock = if RowLines > 0 { Gap + RowLines as f32 * BodyLine } else { 0.0 };
    let HintBlock = if HintLines.is_empty() { 0.0 } else { Gap + HintLines.len() as f32 * LineHeight };
    let Height = PadNotice * 2.0 + LineHeight + TitleSize + 16.0 + BodyLines as f32 * BodyLine + Gap * Paragraphs.len().saturating_sub(1) as f32 + RowBlock + HintBlock;
    Root.size(NoticeWidth, Height).cursor(Shown.Cursor);
    Root.rect("background").bounds(0.0, 0.0, NoticeWidth, Height).color(NoticeBack).border(Edge, Accent.alpha(0.3));
    Root.rect("bar").bounds(0.0, 0.0, NoticeWidth, 4.0).color(Shown.Bar);
    label(Root, "label", "SCIENCE!", TextSize, Accent).bounds(PadNotice, PadNotice, 200.0, TextSize);
    label(Root, "title", &Shown.Title, TitleSize, NoticeTitleColor).bounds(PadNotice, PadNotice + LineHeight, NoticeWidth - PadNotice * 2.0 - 50.0, TitleSize);
    let mut RowY = PadNotice + LineHeight + TitleSize + 16.0;
    for (Index, Paragraph) in Paragraphs.iter().enumerate() {
        if Index > 0 {
            RowY += Gap;
        }
        for Line in Paragraph {
            label(Root, "body", Line, BodySize, TextColor).bounds(PadNotice, RowY, NoticeWidth - PadNotice * 2.0, BodySize);
            RowY += BodyLine;
        }
    }
    if RowLines > 0 {
        RowY += Gap;
    }
    for (Row, Lines) in &ShownRows {
        label(Root, "tag", &Row.Tag, BodySize, Row.TagColor).bounds(PadNotice, RowY, TagWidth, BodySize);
        for Line in Lines {
            label(Root, "row", Line, BodySize, NoticeTitleColor).bounds(PadNotice + TagWidth, RowY, NoticeWidth - PadNotice * 2.0 - TagWidth, BodySize);
            RowY += BodyLine;
        }
    }
    if Shown.Rows.len() > 12 {
        label(Root, "more", &format!("and {} more", Shown.Rows.len() - 12), BodySize, DimColor).bounds(PadNotice + TagWidth, RowY, NoticeWidth - PadNotice * 2.0 - TagWidth, BodySize);
        RowY += BodyLine;
    }
    if !HintLines.is_empty() {
        RowY += Gap;
        for Line in &HintLines {
            label(Root, "hint", Line, TextSize, DimColor).bounds(PadNotice, RowY, NoticeWidth - PadNotice * 2.0, TextSize);
            RowY += LineHeight;
        }
    }
    let ButtonSize = 34.0;
    let Button = Root.rect("close").bounds(NoticeWidth - ButtonSize - 12.0, 14.0, ButtonSize, ButtonSize).color(ButtonIdle);
    let Mark = label(Root, "close-mark", "x", TextSize * 1.3, DimColor).bounds(NoticeWidth - ButtonSize - 12.0, 14.0, ButtonSize, ButtonSize).align(Align::Center, Align::Center);
    Button.on(move |Event| match Event {
        UiEvent::HoverStart => {
            Button.color(ButtonHover);
            Mark.color(NoticeTitleColor);
        }
        UiEvent::HoverEnd => {
            Button.color(ButtonIdle);
            Mark.color(DimColor);
        }
        UiEvent::Click(0) => NoticeCloseWanted.store(true, Ordering::Relaxed),
        _ => {}
    });
    Root
}

fn buildToast(Card: &Toast, CharWidth: f32) -> (Panel, f32) {
    let Root = ui::panel("toast").anchor(Anchor::BottomRight).layer(ToastLayer);
    let PadToast = 14.0;
    let Bar = 4.0;
    let Columns = ((ToastWidth - PadToast * 2.0 - Bar) / CharWidth).floor() as usize;
    let Detail = wrap(&Card.Detail, Columns, 4);
    let Height = PadToast * 2.0 + (3 + Detail.len()) as f32 * LineHeight + 6.0;
    Root.size(ToastWidth, Height);
    Root.rect("background").bounds(0.0, 0.0, ToastWidth, Height).color(ToastBack);
    Root.rect("bar").bounds(0.0, 0.0, Bar, Height).color(ToastBar);
    let TextX = Bar + PadToast;
    let mut RowY = PadToast;
    label(Root, "title", &Card.Title, TextSize, ToastTitle).bounds(TextX, RowY, ToastWidth - TextX - PadToast, TextSize);
    RowY += LineHeight;
    label(Root, "name", &Card.Source, TextSize, ToastName).bounds(TextX, RowY, ToastWidth - TextX - PadToast, TextSize);
    RowY += LineHeight + 6.0;
    for Line in &Detail {
        label(Root, "detail", Line, TextSize, ToastText).bounds(TextX, RowY, ToastWidth - TextX - PadToast, TextSize);
        RowY += LineHeight;
    }
    label(Root, "footer", "~ opens the console for details", TextSize, DimColor).bounds(TextX, RowY, ToastWidth - TextX - PadToast, TextSize);
    Root.show();
    (Root, Height)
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
            Verbose: false,
            Console: None,
            CharWidth: TextSize * 0.5,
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
            self.Toasts.push(Toast { Title: Raised.Title, Source: Raised.Source, Detail: Raised.Detail, Born: Instant::now(), View: None });
        }
        while self.Toasts.len() > ToastLimit {
            let Old = self.Toasts.remove(0);
            if let Some((View, _)) = Old.View {
                View.destroy();
            }
        }
    }

    fn update(&mut self) {
        let Now = Instant::now();
        let Delta = Now.duration_since(self.LastFrame).as_secs_f32().min(0.1);
        self.LastFrame = Now;
        self.pull();
        let (Width, Height, _) = ui::screen();
        let Goal = if self.Open { 1.0 } else { 0.0 };
        let Step = Delta / OpenSeconds;
        self.Openness = if self.Openness < Goal { (self.Openness + Step).min(Goal) } else { (self.Openness - Step).max(Goal) };
        if self.Openness > 0.001 || self.Console.is_some() {
            self.updateConsole(Width, Height);
        }
        self.updateNotice(Now);
        self.updateToasts(Now);
    }

    fn updateConsole(&mut self, Width: f32, Height: f32) {
        let View = self.Console.get_or_insert_with(ConsoleView::build);
        if self.Openness <= 0.001 {
            View.Root.hide();
            return;
        }
        View.layout(Width, Height);
        let Measured = View.Probe.textSize().0;
        if Measured > 0.0 {
            self.CharWidth = Measured / 10.0;
        }
        let CharWidth = self.CharWidth;
        let Full = (Height * 0.46).round();
        View.Root.position(0.0, -(1.0 - ease(self.Openness)) * Full).show();
        let (Loaded, Failed) = crate::mods::summary();
        View.Info
            .bounds(Pad + 11.0 * CharWidth, (LineHeight * 1.7 - TextSize) / 2.0, Width, TextSize)
            .text(&format!("v{}   {} side   {} mod{} loaded   {} failed", crate::Version, crate::runningSide().name(), Loaded, if Loaded == 1 { "" } else { "s" }, Failed))
            .color(if Failed > 0 { ErrorColor } else { DimColor });
        let Input = LineHeight * 1.7;
        let InputTop = Full - Input;
        let Room = (((Width - Pad * 2.0) / CharWidth) as usize).saturating_sub(3).max(8);
        let First = self.Caret.saturating_sub(Room.saturating_sub(1)).min(self.Input.len());
        let Shown: String = self.Input[First..].iter().take(Room).collect();
        View.InputText.bounds(Pad + 2.0 * CharWidth, InputTop + (Input - TextSize) / 2.0, Width - Pad * 3.0, TextSize).text(&Shown);
        let Blink = self.Started.elapsed().as_secs_f32() % 1.0 < 0.55;
        View.Caret.bounds(Pad + (2 + self.Caret - First) as f32 * CharWidth, InputTop + (Input - TextSize) / 2.0, 2.0, TextSize).visible(Blink);
        let AreaTop = LineHeight * 1.7 + Edge + Pad * 0.5;
        let AreaBottom = InputTop - Pad * 0.5;
        let Rows = (((AreaBottom - AreaTop) / LineHeight).floor() as usize).max(1);
        let Columns = (((Width - Pad * 2.0) / CharWidth).floor() as usize).max(20);
        self.VisibleRows = Rows;
        self.Columns = Columns;
        let mut Wanted: Vec<RowState> = Vec::new();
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
                let RowY = AreaBottom - (Drawn + 1) as f32 * LineHeight;
                if Index == 0 {
                    Wanted.push(RowState { Text: Tag.clone(), X: Pad, Y: RowY, Paint: colorValues(sourceColor(&Entry.Source)), Shown: true });
                    Wanted.push(RowState { Text: Piece.clone(), X: Pad + TagLength as f32 * CharWidth, Y: RowY, Paint: colorValues(levelColor(Entry.LogLevel)), Shown: true });
                } else {
                    Wanted.push(RowState { Text: Piece.clone(), X: Pad + *Indent as f32 * CharWidth, Y: RowY, Paint: colorValues(levelColor(Entry.LogLevel)), Shown: true });
                }
                Drawn += 1;
            }
        }
        while View.Rows.len() < Wanted.len() {
            let Item = label(View.Root, "row", "", TextSize, TextColor);
            View.Rows.push(Row { Item, Last: None });
        }
        for (Index, Slot) in View.Rows.iter_mut().enumerate() {
            let Next = Wanted.get(Index).cloned().unwrap_or(RowState { Text: String::new(), X: 0.0, Y: 0.0, Paint: [0.0; 4], Shown: false });
            if Slot.Last.as_ref() == Some(&Next) {
                continue;
            }
            if Next.Shown {
                let [R, G, B, A] = Next.Paint;
                Slot.Item.bounds(Next.X, Next.Y, Width, TextSize).text(&Next.Text).color(Color::rgba(R, G, B, A)).show();
            } else {
                Slot.Item.hide();
            }
            Slot.Last = Some(Next);
        }
        if self.Scroll > 0 {
            let Notice = format!(" scrolled up {} line{}, PgDn to return ", self.Scroll, if self.Scroll == 1 { "" } else { "s" });
            let ScrollWidth = Notice.chars().count() as f32 * CharWidth;
            View.ScrollBack.bounds(Width - Pad - ScrollWidth, AreaBottom - LineHeight, ScrollWidth, LineHeight).show();
            View.ScrollText.bounds(Width - Pad - ScrollWidth, AreaBottom - LineHeight + (LineHeight - TextSize) / 2.0, ScrollWidth, TextSize).text(&Notice).show();
        } else {
            View.ScrollBack.hide();
            View.ScrollText.hide();
        }
    }

    fn updateNotice(&mut self, Now: Instant) {
        if NoticeCloseWanted.swap(false, Ordering::Relaxed)
            && let Some(Shown) = self.Shown.as_mut()
        {
            Shown.Closing.get_or_insert(Now);
        }
        let CharWidth = self.CharWidth;
        let Some(Shown) = self.Shown.as_mut() else { return };
        if Shown.View.is_none() {
            Shown.View = Some(buildNotice(Shown, CharWidth));
        }
        let Some(View) = Shown.View else { return };
        let Born = *Shown.Born.get_or_insert(Now);
        let Entering = (Now.duration_since(Born).as_secs_f32() / 0.2).min(1.0);
        let Leaving = Shown.Closing.map(|Closing| 1.0 - (Now.duration_since(Closing).as_secs_f32() / NoticeFade).clamp(0.0, 1.0)).unwrap_or(1.0);
        View.position(0.0, -40.0 + (1.0 - ease(Entering)) * 14.0).alpha(Entering.min(Leaving)).show();
        if Leaving <= 0.0 {
            View.destroy();
            self.Shown = None;
        }
    }

    fn updateToasts(&mut self, Now: Instant) {
        let CharWidth = self.CharWidth;
        let mut Bottom = 0.0f32;
        for Card in self.Toasts.iter_mut().rev() {
            let Age = Now.duration_since(Card.Born).as_secs_f32();
            if Card.View.is_none() {
                Card.View = Some(buildToast(Card, CharWidth));
            }
            let Some((View, Height)) = Card.View else { continue };
            let Entering = ease((Age / 0.22).min(1.0));
            let Alpha = ((ToastLife - Age) / ToastFade).clamp(0.0, 1.0);
            View.position(-ToastMargin + (1.0 - Entering) * (ToastWidth + ToastMargin), -ToastMargin - Bottom).alpha(Alpha);
            Bottom += Height + 10.0;
        }
        self.Toasts.retain(|Card| {
            let Keep = Now.duration_since(Card.Born).as_secs_f32() < ToastLife;
            if !Keep && let Some((View, _)) = Card.View {
                View.destroy();
            }
            Keep
        });
    }
}
