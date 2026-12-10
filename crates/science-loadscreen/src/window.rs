use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::time::Instant;

use crate::LogTail;
use crate::paint::{Align, Canvas, CornerRadius, Face, LogicalHeight, LogicalWidth, TextOp, layout};

type Handle = *mut c_void;
type Procedure = unsafe extern "system" fn(Handle, u32, usize, isize) -> isize;

#[repr(C)]
struct WindowClass {
    Size: u32,
    Style: u32,
    Procedure: Procedure,
    ClassExtra: i32,
    WindowExtra: i32,
    Instance: Handle,
    Icon: Handle,
    Cursor: Handle,
    Background: Handle,
    MenuName: *const u16,
    ClassName: *const u16,
    SmallIcon: Handle,
}

#[repr(C)]
struct Message {
    Window: Handle,
    Code: u32,
    WParam: usize,
    LParam: isize,
    Time: u32,
    PointX: i32,
    PointY: i32,
    Private: u32,
}

#[repr(C)]
struct PaintInfo {
    Dc: Handle,
    Erase: i32,
    Area: [i32; 4],
    Restore: i32,
    IncludeUpdate: i32,
    Reserved: [u8; 32],
}

#[repr(C)]
struct BitmapHeader {
    Size: u32,
    Width: i32,
    Height: i32,
    Planes: u16,
    BitCount: u16,
    Compression: u32,
    ImageSize: u32,
    XPerMeter: i32,
    YPerMeter: i32,
    ColorsUsed: u32,
    ColorsImportant: u32,
    Palette: u32,
}

#[repr(C)]
struct MemoryCounters {
    Size: u32,
    PageFaults: u32,
    PeakWorkingSet: usize,
    WorkingSet: usize,
    QuotaPeakPaged: usize,
    QuotaPaged: usize,
    QuotaPeakNonPaged: usize,
    QuotaNonPaged: usize,
    PagefileUsage: usize,
    PeakPagefileUsage: usize,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(Class: *const WindowClass) -> u16;
    fn CreateWindowExW(ExStyle: u32, Class: *const u16, Title: *const u16, Style: u32, X: i32, Y: i32, Width: i32, Height: i32, Parent: Handle, Menu: Handle, Instance: Handle, Param: *mut c_void) -> Handle;
    fn DefWindowProcW(Window: Handle, Code: u32, WParam: usize, LParam: isize) -> isize;
    fn GetMessageW(Out: *mut Message, Window: Handle, Low: u32, High: u32) -> i32;
    fn TranslateMessage(Message: *const Message) -> i32;
    fn DispatchMessageW(Message: *const Message) -> isize;
    fn PostMessageW(Window: Handle, Code: u32, WParam: usize, LParam: isize) -> i32;
    fn DestroyWindow(Window: Handle) -> i32;
    fn PostQuitMessage(Code: i32);
    fn SetTimer(Window: Handle, Id: usize, Milliseconds: u32, Callback: *const c_void) -> usize;
    fn InvalidateRect(Window: Handle, Area: *const [i32; 4], Erase: i32) -> i32;
    fn BeginPaint(Window: Handle, Info: *mut PaintInfo) -> Handle;
    fn EndPaint(Window: Handle, Info: *const PaintInfo) -> i32;
    fn GetSystemMetrics(Index: i32) -> i32;
    fn LoadCursorW(Instance: Handle, Name: *const u16) -> Handle;
    fn ShowWindow(Window: Handle, Command: i32) -> i32;
    fn SetForegroundWindow(Window: Handle) -> i32;
    fn SetWindowRgn(Window: Handle, Region: Handle, Redraw: i32) -> i32;
    fn DrawTextW(Dc: Handle, Text: *const u16, Count: i32, Area: *mut [i32; 4], Format: u32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(Dc: Handle) -> Handle;
    fn CreateDIBSection(Dc: Handle, Info: *const BitmapHeader, Usage: u32, Bits: *mut *mut c_void, Section: Handle, Offset: u32) -> Handle;
    fn SelectObject(Dc: Handle, Object: Handle) -> Handle;
    fn DeleteObject(Object: Handle) -> i32;
    fn DeleteDC(Dc: Handle) -> i32;
    fn BitBlt(Dest: Handle, X: i32, Y: i32, Width: i32, Height: i32, Source: Handle, SourceX: i32, SourceY: i32, Operation: u32) -> i32;
    fn CreateFontW(Height: i32, Width: i32, Escapement: i32, Orientation: i32, Weight: i32, Italic: u32, Underline: u32, StrikeOut: u32, CharSet: u32, Precision: u32, ClipPrecision: u32, Quality: u32, Pitch: u32, Face: *const u16) -> Handle;
    fn SetBkMode(Dc: Handle, Mode: i32) -> i32;
    fn SetTextColor(Dc: Handle, Color: u32) -> u32;
    fn GdiFlush() -> i32;
    fn GetTextFaceW(Dc: Handle, Count: i32, Out: *mut u16) -> i32;
    fn CreateRoundRectRgn(Left: i32, Top: i32, Right: i32, Bottom: i32, Width: i32, Height: i32) -> Handle;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(Name: *const u16) -> Handle;
    fn GetProcAddress(Module: Handle, Name: *const u8) -> *mut c_void;
    fn GetCurrentProcess() -> Handle;
    fn K32GetProcessMemoryInfo(Process: Handle, Counters: *mut MemoryCounters, Size: u32) -> i32;
}

const ClassName: &str = "ScienceLoaderScreen";
const CloseRequest: u32 = 0x8001;
const PopupStyle: u32 = 0x8000_0000;
const AppWindow: u32 = 0x0004_0000;
const HitCaption: isize = 2;
const CopySource: u32 = 0x00CC_0020;
const ClearTypeQuality: u32 = 5;
const Transparent: i32 = 1;
const SingleLine: u32 = 0x20 | 0x04 | 0x800 | 0x8000;
const RightAlign: u32 = 0x02;
const FrameMilliseconds: u32 = 33;
const SansFaces: [&str; 5] = ["Segoe UI", "Arial", "Liberation Sans", "DejaVu Sans", "Tahoma"];
const MonoFaces: [&str; 5] = ["Consolas", "Cascadia Mono", "Courier New", "Liberation Mono", "DejaVu Sans Mono"];

static Window: AtomicUsize = AtomicUsize::new(0);
static Closing: AtomicBool = AtomicBool::new(false);
static UserClose: OnceLock<fn()> = OnceLock::new();
static Tail: OnceLock<LogTail> = OnceLock::new();

struct Surface {
    Dc: Handle,
    Bitmap: Handle,
    Previous: Handle,
    Bits: *mut u32,
    Width: i32,
    Height: i32,
    Scale: f32,
    Fonts: Vec<(Face, Handle)>,
    Started: Instant,
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.Dc, self.Previous);
            DeleteObject(self.Bitmap);
            for (_, Font) in &self.Fonts {
                DeleteObject(*Font);
            }
            DeleteDC(self.Dc);
        }
    }
}

thread_local! {
    static Painter: RefCell<Option<Surface>> = const { RefCell::new(None) };
}

fn wide(Text: &str) -> Vec<u16> {
    Text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn dpiAware() {
    unsafe {
        let User = GetModuleHandleW(wide("user32.dll").as_ptr());
        if User.is_null() {
            return;
        }
        let Address = GetProcAddress(User, c"SetThreadDpiAwarenessContext".as_ptr() as *const u8);
        if !Address.is_null() {
            let Call: unsafe extern "system" fn(isize) -> isize = std::mem::transmute(Address);
            Call(-4);
        }
    }
}

fn pickFont(Dc: Handle, Faces: &[&str], Size: f32, Weight: i32) -> Handle {
    let mut Fallback: Handle = std::ptr::null_mut();
    for Name in Faces {
        let Font = unsafe { CreateFontW(-(Size.round() as i32), 0, 0, 0, Weight, 0, 0, 0, 1, 0, 0, ClearTypeQuality, 0, wide(Name).as_ptr()) };
        if Font.is_null() {
            continue;
        }
        let mut Buffer = [0u16; 64];
        let Previous = unsafe { SelectObject(Dc, Font) };
        let Length = unsafe { GetTextFaceW(Dc, Buffer.len() as i32, Buffer.as_mut_ptr()) }.max(1) as usize - 1;
        unsafe { SelectObject(Dc, Previous) };
        if String::from_utf16_lossy(&Buffer[..Length.min(Buffer.len())]).eq_ignore_ascii_case(Name) {
            if !Fallback.is_null() {
                unsafe { DeleteObject(Fallback) };
            }
            return Font;
        }
        if Fallback.is_null() {
            Fallback = Font;
        } else {
            unsafe { DeleteObject(Font) };
        }
    }
    Fallback
}

fn makeSurface(Width: i32, Height: i32, Scale: f32) -> Option<Surface> {
    unsafe {
        let Dc = CreateCompatibleDC(std::ptr::null_mut());
        if Dc.is_null() {
            return None;
        }
        let Header = BitmapHeader { Size: 40, Width, Height: -Height, Planes: 1, BitCount: 32, Compression: 0, ImageSize: 0, XPerMeter: 0, YPerMeter: 0, ColorsUsed: 0, ColorsImportant: 0, Palette: 0 };
        let mut Bits: *mut c_void = std::ptr::null_mut();
        let Bitmap = CreateDIBSection(Dc, &Header, 0, &mut Bits, std::ptr::null_mut(), 0);
        if Bitmap.is_null() || Bits.is_null() {
            DeleteDC(Dc);
            return None;
        }
        let Previous = SelectObject(Dc, Bitmap);
        SetBkMode(Dc, Transparent);
        let Fonts = vec![
            (Face::Title, pickFont(Dc, &SansFaces, 54.0 * Scale, 800)),
            (Face::Body, pickFont(Dc, &SansFaces, 16.0 * Scale, 400)),
            (Face::Strong, pickFont(Dc, &SansFaces, 16.5 * Scale, 600)),
            (Face::Small, pickFont(Dc, &SansFaces, 13.5 * Scale, 400)),
            (Face::Mono, pickFont(Dc, &MonoFaces, 13.0 * Scale, 400)),
        ];
        Some(Surface { Dc, Bitmap, Previous, Bits: Bits as *mut u32, Width, Height, Scale, Fonts, Started: Instant::now() })
    }
}

fn workingSet() -> u64 {
    let mut Counters: MemoryCounters = unsafe { std::mem::zeroed() };
    Counters.Size = std::mem::size_of::<MemoryCounters>() as u32;
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut Counters, Counters.Size) } == 0 {
        return 0;
    }
    Counters.WorkingSet as u64
}

fn drawTexts(Target: &Surface, Texts: &[TextOp]) {
    for Op in Texts {
        let Some((_, Font)) = Target.Fonts.iter().find(|(Kind, _)| *Kind == Op.Font) else { continue };
        if Font.is_null() {
            continue;
        }
        let Encoded: Vec<u16> = Op.Text.encode_utf16().collect();
        let mut Area = Op.Rect;
        let Format = SingleLine | if Op.Align == Align::Right { RightAlign } else { 0 };
        unsafe {
            SelectObject(Target.Dc, *Font);
            SetTextColor(Target.Dc, Op.Color.colorRef());
            DrawTextW(Target.Dc, Encoded.as_ptr(), Encoded.len() as i32, &mut Area, Format);
        }
    }
}

fn paint(Target: Handle) {
    let mut Info: PaintInfo = unsafe { std::mem::zeroed() };
    let Dc = unsafe { BeginPaint(Target, &mut Info) };
    Painter.with(|Slot| {
        let Borrowed = Slot.borrow();
        let Some(Surface) = Borrowed.as_ref() else { return };
        let Some(Shown) = crate::snapshot() else { return };
        unsafe { GdiFlush() };
        let Pixels = unsafe { std::slice::from_raw_parts_mut(Surface.Bits, (Surface.Width * Surface.Height) as usize) };
        let mut Canvas = Canvas { Pixels, Width: Surface.Width, Height: Surface.Height, Texts: Vec::new() };
        let Footer = Tail.get().map(|Read| Read()).unwrap_or_default();
        layout(&mut Canvas, &Shown, Surface.Scale, Surface.Started.elapsed().as_secs_f32(), &Footer, workingSet());
        let Texts = std::mem::take(&mut Canvas.Texts);
        drawTexts(Surface, &Texts);
        unsafe {
            GdiFlush();
            BitBlt(Dc, 0, 0, Surface.Width, Surface.Height, Surface.Dc, 0, 0, CopySource);
        }
    });
    unsafe { EndPaint(Target, &Info) };
}

unsafe extern "system" fn procedure(Target: Handle, Code: u32, WParam: usize, LParam: isize) -> isize {
    match Code {
        0x0084 => HitCaption,
        0x0014 => 1,
        0x000F => {
            paint(Target);
            0
        }
        0x0113 => {
            unsafe { InvalidateRect(Target, std::ptr::null(), 0) };
            0
        }
        CloseRequest => {
            unsafe { DestroyWindow(Target) };
            0
        }
        0x0010 => {
            if Closing.load(Ordering::Acquire) {
                unsafe { DestroyWindow(Target) };
            } else if let Some(Quit) = UserClose.get() {
                Quit();
            }
            0
        }
        0x0002 => {
            Window.store(0, Ordering::Release);
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(Target, Code, WParam, LParam) },
    }
}

pub fn run(Ready: Sender<bool>, OnUserClose: fn(), LogLines: LogTail) {
    let _ = UserClose.set(OnUserClose);
    let _ = Tail.set(LogLines);
    dpiAware();
    let ScreenWidth = unsafe { GetSystemMetrics(0) }.max(800);
    let ScreenHeight = unsafe { GetSystemMetrics(1) }.max(600);
    let Scale = (ScreenHeight as f32 / 1080.0).clamp(0.75, 2.0).min(ScreenWidth as f32 * 0.8 / LogicalWidth);
    let (Width, Height) = ((LogicalWidth * Scale).round() as i32, (LogicalHeight * Scale).round() as i32);
    let Instance = unsafe { GetModuleHandleW(std::ptr::null()) };
    let Name = wide(ClassName);
    let Class = WindowClass {
        Size: std::mem::size_of::<WindowClass>() as u32,
        Style: 0,
        Procedure: procedure,
        ClassExtra: 0,
        WindowExtra: 0,
        Instance,
        Icon: std::ptr::null_mut(),
        Cursor: unsafe { LoadCursorW(std::ptr::null_mut(), 32512 as *const u16) },
        Background: std::ptr::null_mut(),
        MenuName: std::ptr::null(),
        ClassName: Name.as_ptr(),
        SmallIcon: std::ptr::null_mut(),
    };
    unsafe { RegisterClassExW(&Class) };
    let Title = wide("SCIENCE!");
    let Created = unsafe {
        CreateWindowExW(AppWindow, Name.as_ptr(), Title.as_ptr(), PopupStyle, (ScreenWidth - Width) / 2, (ScreenHeight - Height) / 2, Width, Height, std::ptr::null_mut(), std::ptr::null_mut(), Instance, std::ptr::null_mut())
    };
    let Built = if Created.is_null() { None } else { makeSurface(Width, Height, Scale) };
    if Built.is_none() {
        if !Created.is_null() {
            unsafe { DestroyWindow(Created) };
        }
        let _ = Ready.send(false);
        return;
    }
    Painter.with(|Slot| *Slot.borrow_mut() = Built);
    Window.store(Created as usize, Ordering::Release);
    Closing.store(false, Ordering::Release);
    unsafe {
        let Corner = (CornerRadius * Scale * 2.0).round() as i32;
        SetWindowRgn(Created, CreateRoundRectRgn(0, 0, Width + 1, Height + 1, Corner, Corner), 1);
        ShowWindow(Created, 5);
        SetForegroundWindow(Created);
        SetTimer(Created, 1, FrameMilliseconds, std::ptr::null());
    }
    let _ = Ready.send(true);
    let mut Pending: Message = unsafe { std::mem::zeroed() };
    while unsafe { GetMessageW(&mut Pending, std::ptr::null_mut(), 0, 0) } > 0 {
        unsafe {
            TranslateMessage(&Pending);
            DispatchMessageW(&Pending);
        }
    }
    Painter.with(|Slot| *Slot.borrow_mut() = None);
}

pub fn requestClose() -> bool {
    Closing.store(true, Ordering::Release);
    let Current = Window.load(Ordering::Acquire);
    Current != 0 && unsafe { PostMessageW(Current as Handle, CloseRequest, 0, 0) } != 0
}
