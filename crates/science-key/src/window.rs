use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

use science::Key;
use science_datatype::{Chained, Patch, PatchList, PatchMode, callNext, runFrom, sourceAt};
use science_log::{debug as writeDebug, info as writeLog};

use crate::actions::inputLogging;
use crate::keybinds::fireKeybinds;
use crate::keymap::{keyFromVirtual, scanFromVirtual, virtualFromKey};

const MessageInput: u32 = 0x00FF;
const MessageKillFocus: u32 = 0x0008;
const MessageKeyDown: u32 = 0x0100;
const MessageKeyUp: u32 = 0x0101;
const MessageChar: u32 = 0x0102;
const MessageSysKeyDown: u32 = 0x0104;
const MessageSysKeyUp: u32 = 0x0105;
const MessageSysChar: u32 = 0x0106;
const MessageLeftDown: u32 = 0x0201;
const MessageLeftUp: u32 = 0x0202;
const MessageRightDown: u32 = 0x0204;
const MessageRightUp: u32 = 0x0205;
const MessageMiddleDown: u32 = 0x0207;
const MessageMiddleUp: u32 = 0x0208;
const MessageWheel: u32 = 0x020A;
const MessageExtraDown: u32 = 0x020B;
const MessageExtraUp: u32 = 0x020C;
const WindowProcIndex: i32 = -4;

#[link(name = "user32")]
unsafe extern "system" {
    fn CallWindowProcW(Previous: usize, Window: usize, Message: u32, WParam: usize, LParam: isize) -> isize;
    fn DefWindowProcW(Window: usize, Message: u32, WParam: usize, LParam: isize) -> isize;
    fn GetWindowLongPtrW(Window: usize, Index: i32) -> isize;
    fn SetWindowLongPtrW(Window: usize, Index: i32, Value: isize) -> isize;
    fn EnumWindows(Visit: unsafe extern "system" fn(usize, isize) -> i32, Data: isize) -> i32;
    fn GetWindowThreadProcessId(Window: usize, Process: *mut u32) -> u32;
    fn GetClassNameW(Window: usize, Buffer: *mut u16, Size: i32) -> i32;
    fn IsWindowVisible(Window: usize) -> i32;
    fn GetClientRect(Window: usize, Rect: *mut [i32; 4]) -> i32;
    fn GetCursorPos(Point: *mut [i32; 2]) -> i32;
    fn ScreenToClient(Window: usize, Point: *mut [i32; 2]) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcessId() -> u32;
    fn GetLastError() -> u32;
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyState {
    Pressed,
    Released,
    Repeat,
}

impl KeyState {
    pub fn name(self) -> &'static str {
        match self {
            KeyState::Pressed => "pressed",
            KeyState::Released => "released",
            KeyState::Repeat => "repeat",
        }
    }
}

pub struct KeyCall {
    pub Key: Key,
    pub State: KeyState,
    pub Forwarded: bool,
    Window: usize,
    Message: u32,
    WParam: usize,
    LParam: isize,
    Result: isize,
    Links: Arc<Vec<Patch<KeyCall>>>,
    Position: usize,
}

impl Chained for KeyCall {
    fn links(&self) -> &Arc<Vec<Patch<Self>>> {
        &self.Links
    }

    fn position(&mut self) -> &mut usize {
        &mut self.Position
    }

    fn runReal(&mut self) {
        self.Result = forward(self.Window, self.Message, self.WParam, self.LParam);
        self.Forwarded = true;
    }
}

impl KeyCall {
    pub fn callOriginal(&mut self) {
        callNext(self);
    }

    pub fn source(&self) -> &str {
        sourceAt(&self.Links, self.Position)
    }

    pub fn setKey(&mut self, Wanted: Key) -> bool {
        if self.Key.isMouse() || Wanted.isMouse() {
            return false;
        }
        let Some(Exact) = virtualFromKey(Wanted) else { return false };
        let (Sent, Extended) = match Wanted {
            Key::LeftShift | Key::RightShift => (0x10, false),
            Key::LeftControl => (0x11, false),
            Key::RightControl => (0x11, true),
            Key::LeftAlt => (0x12, false),
            Key::RightAlt => (0x12, true),
            Key::Insert | Key::Delete | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Left | Key::Right | Key::Up | Key::Down | Key::Divide => (Exact, true),
            _ => (Exact, false),
        };
        let Scan = scanFromVirtual(Exact) as isize & 0xFF;
        self.WParam = Sent as usize;
        self.LParam = (self.LParam & !0x01FF_0000) | (Scan << 16) | if Extended { 1 << 24 } else { 0 };
        self.Key = Wanted;
        true
    }
}

pub enum Captured {
    Key { Key: Key, Repeat: bool, Ctrl: bool, Shift: bool, Alt: bool },
    Char(char),
    Wheel(i32),
}

pub type CaptureHandler = Arc<dyn Fn(&Captured) + Send + Sync>;
#[derive(Clone, Copy, Debug)]
pub struct PointerEvent {
    pub X: f32,
    pub Y: f32,
    pub Button: u8,
    pub Down: bool,
}

pub type PointerHandler = Arc<dyn Fn(&PointerEvent) -> bool + Send + Sync>;

const MessageLeftDouble: u32 = 0x0203;
const MessageRightDouble: u32 = 0x0206;
const MessageMiddleDouble: u32 = 0x0209;

static Pointer: RwLock<Option<PointerHandler>> = RwLock::new(None);
static SwallowUp: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
static MouseCaptured: AtomicBool = AtomicBool::new(false);

pub fn setMouseCapture(On: bool) {
    MouseCaptured.store(On, Ordering::Relaxed);
}

pub fn mouseCaptured() -> bool {
    MouseCaptured.load(Ordering::Relaxed)
}
static HookedWindow: AtomicUsize = AtomicUsize::new(0);

pub fn setPointerHandler(Handler: Option<PointerHandler>) {
    if let Ok(mut Current) = Pointer.write() {
        *Current = Handler;
    }
}

fn clientSize(Window: usize) -> Option<(f32, f32)> {
    let mut Rect = [0i32; 4];
    if Window == 0 || unsafe { GetClientRect(Window, &mut Rect) } == 0 {
        return None;
    }
    let (Width, Height) = ((Rect[2] - Rect[0]) as f32, (Rect[3] - Rect[1]) as f32);
    if Width < 1.0 || Height < 1.0 { None } else { Some((Width, Height)) }
}

pub fn cursorPosition() -> Option<(f32, f32)> {
    let Window = HookedWindow.load(Ordering::Relaxed);
    let (Width, Height) = clientSize(Window)?;
    let mut Point = [0i32; 2];
    unsafe {
        if GetCursorPos(&mut Point) == 0 || ScreenToClient(Window, &mut Point) == 0 {
            return None;
        }
    }
    let (X, Y) = (Point[0] as f32 / Width, Point[1] as f32 / Height);
    if (0.0..=1.0).contains(&X) && (0.0..=1.0).contains(&Y) { Some((X, Y)) } else { None }
}

fn pointerEvent(Window: usize, LParam: isize, Button: u8, Down: bool) -> bool {
    let Some(Handler) = Pointer.read().ok().and_then(|Current| Current.clone()) else { return false };
    let Some((Width, Height)) = clientSize(Window) else { return false };
    let X = (LParam & 0xFFFF) as u16 as i16 as f32 / Width;
    let Y = ((LParam >> 16) & 0xFFFF) as u16 as i16 as f32 / Height;
    Handler(&PointerEvent { X, Y, Button, Down })
}

fn pointerButton(Message: u32) -> Option<(u8, bool)> {
    match Message {
        MessageLeftDown | MessageLeftDouble => Some((0, true)),
        MessageLeftUp => Some((0, false)),
        MessageRightDown | MessageRightDouble => Some((1, true)),
        MessageRightUp => Some((1, false)),
        MessageMiddleDown | MessageMiddleDouble => Some((2, true)),
        MessageMiddleUp => Some((2, false)),
        _ => None,
    }
}

fn pointerMessage(Window: usize, Message: u32, LParam: isize) -> Option<isize> {
    let (Button, Down) = pointerButton(Message)?;
    let Slot = &SwallowUp[Button as usize];
    if Down {
        if pointerEvent(Window, LParam, Button, true) || MouseCaptured.load(Ordering::Relaxed) {
            Slot.store(true, Ordering::Relaxed);
            return Some(0);
        }
        return None;
    }
    let Handled = pointerEvent(Window, LParam, Button, false);
    if Slot.swap(false, Ordering::Relaxed) || Handled {
        return Some(0);
    }
    None
}

static Patches: PatchList<KeyCall> = PatchList::new();
static Capture: RwLock<Option<CaptureHandler>> = RwLock::new(None);
static PreviousProc: AtomicUsize = AtomicUsize::new(0);
static SwallowChars: AtomicBool = AtomicBool::new(false);
static DownKeys: [AtomicBool; 128] = [const { AtomicBool::new(false) }; 128];

pub fn isDown(Wanted: Key) -> bool {
    DownKeys.get(Wanted as usize).map(|Flag| Flag.load(Ordering::Relaxed)).unwrap_or(false)
}

fn setDown(Changed: Key, Value: bool) {
    if let Some(Flag) = DownKeys.get(Changed as usize) {
        Flag.store(Value, Ordering::Relaxed);
    }
}

fn modifiers() -> (bool, bool, bool) {
    (
        isDown(Key::LeftControl) || isDown(Key::RightControl),
        isDown(Key::LeftShift) || isDown(Key::RightShift),
        isDown(Key::LeftAlt) || isDown(Key::RightAlt),
    )
}

pub fn setCapture(Handler: Option<CaptureHandler>) {
    if let Ok(mut Current) = Capture.write() {
        *Current = Handler;
    }
}

fn capture() -> Option<CaptureHandler> {
    Capture.read().ok().and_then(|Current| Current.clone())
}

pub fn patchKey(Source: &str, Target: &str, Mode: PatchMode<KeyCall>) -> u64 {
    let ModeName = Mode.name();
    let Id = Patches.add(Source, Target, Mode);
    writeDebug(&format!("key patch {Id} by {Source}: {ModeName} {Target}"));
    Id
}

pub fn unpatchKey(Id: u64) -> bool {
    Patches.remove(Id)
}

pub fn unpatchKeysWhere(Doomed: impl Fn(&Patch<KeyCall>) -> bool) -> usize {
    Patches.removeWhere(Doomed)
}

pub fn keyPatches() -> Vec<Patch<KeyCall>> {
    Patches.all()
}

fn forward(Window: usize, Message: u32, WParam: usize, LParam: isize) -> isize {
    let Previous = PreviousProc.load(Ordering::Acquire);
    if Previous == 0 {
        return unsafe { DefWindowProcW(Window, Message, WParam, LParam) };
    }
    unsafe { CallWindowProcW(Previous, Window, Message, WParam, LParam) }
}

fn dispatch(Window: usize, Message: u32, WParam: usize, LParam: isize, Pressed: Key, State: KeyState) -> Option<isize> {
    if Patches.isEmpty() {
        return None;
    }
    let Links = Patches.matching(Pressed.name(), Pressed.name());
    if Links.is_empty() {
        return None;
    }
    let mut Call = KeyCall { Key: Pressed, State, Forwarded: false, Window, Message, WParam, LParam, Result: 0, Links: Arc::new(Links), Position: 0 };
    runFrom(&mut Call, 0);
    if !Call.Forwarded && State != KeyState::Released {
        SwallowChars.store(true, Ordering::Relaxed);
    }
    Some(Call.Result)
}

fn mouseKey(Message: u32, WParam: usize) -> Option<(Key, bool)> {
    let Extra = if (WParam >> 16) & 0xFFFF == 2 { Key::ThumbMouseButton2 } else { Key::ThumbMouseButton };
    match Message {
        MessageLeftDown => Some((Key::LeftMouseButton, true)),
        MessageLeftUp => Some((Key::LeftMouseButton, false)),
        MessageRightDown => Some((Key::RightMouseButton, true)),
        MessageRightUp => Some((Key::RightMouseButton, false)),
        MessageMiddleDown => Some((Key::MiddleMouseButton, true)),
        MessageMiddleUp => Some((Key::MiddleMouseButton, false)),
        MessageExtraDown => Some((Extra, true)),
        MessageExtraUp => Some((Extra, false)),
        _ => None,
    }
}

fn pressed(Window: usize, Message: u32, WParam: usize, LParam: isize, Pressed: Key, Repeat: bool) -> Option<isize> {
    setDown(Pressed, true);
    SwallowChars.store(false, Ordering::Relaxed);
    let Capturing = capture();
    let Typing = Capturing.is_none() && crate::typing::textFocused();
    if Typing {
        return None;
    }
    if !Repeat && fireKeybinds(Pressed, Capturing.is_some()) {
        SwallowChars.store(true, Ordering::Relaxed);
        return Some(0);
    }
    if let Some(Handler) = Capturing {
        let (Ctrl, Shift, Alt) = modifiers();
        Handler(&Captured::Key { Key: Pressed, Repeat, Ctrl, Shift, Alt });
        return Some(0);
    }
    if inputLogging() && !Repeat {
        writeLog(&format!("key {} pressed", Pressed.name()));
    }
    dispatch(Window, Message, WParam, LParam, Pressed, if Repeat { KeyState::Repeat } else { KeyState::Pressed })
}

fn released(Window: usize, Message: u32, WParam: usize, LParam: isize, Released: Key) -> Option<isize> {
    setDown(Released, false);
    if inputLogging() {
        writeLog(&format!("key {} released", Released.name()));
    }
    if capture().is_some() || crate::typing::textFocused() {
        return None;
    }
    dispatch(Window, Message, WParam, LParam, Released, KeyState::Released)
}

fn handle(Window: usize, Message: u32, WParam: usize, LParam: isize) -> Option<isize> {
    if capture().is_none()
        && let Some(Result) = pointerMessage(Window, Message, LParam)
    {
        return Some(Result);
    }
    match Message {
        MessageKeyDown | MessageSysKeyDown => {
            let Pressed = keyFromVirtual(WParam as u32, LParam)?;
            pressed(Window, Message, WParam, LParam, Pressed, (LParam >> 30) & 1 == 1)
        }
        MessageKeyUp | MessageSysKeyUp => {
            let Released = keyFromVirtual(WParam as u32, LParam)?;
            released(Window, Message, WParam, LParam, Released)
        }
        MessageChar | MessageSysChar => {
            if SwallowChars.load(Ordering::Relaxed) {
                return Some(0);
            }
            let Handler = capture()?;
            if let Some(Typed) = char::from_u32(WParam as u32) {
                Handler(&Captured::Char(Typed));
            }
            Some(0)
        }
        MessageWheel => {
            let Delta = ((WParam >> 16) & 0xFFFF) as u16 as i16 as i32;
            if let Some(Handler) = capture() {
                Handler(&Captured::Wheel(Delta / 120));
                return Some(0);
            }
            let Scrolled = if Delta > 0 { Key::MouseScrollUp } else { Key::MouseScrollDown };
            if fireKeybinds(Scrolled, false) {
                return Some(0);
            }
            dispatch(Window, Message, WParam, LParam, Scrolled, KeyState::Pressed)
        }
        MessageInput => {
            if capture().is_some() || MouseCaptured.load(Ordering::Relaxed) {
                Some(unsafe { DefWindowProcW(Window, Message, WParam, LParam) })
            } else {
                None
            }
        }
        MessageKillFocus => {
            for Flag in DownKeys.iter() {
                Flag.store(false, Ordering::Relaxed);
            }
            None
        }
        _ => {
            let (Button, Down) = mouseKey(Message, WParam)?;
            if Down {
                if capture().is_some() {
                    setDown(Button, true);
                    return Some(0);
                }
                pressed(Window, Message, WParam, LParam, Button, false)
            } else {
                released(Window, Message, WParam, LParam, Button)
            }
        }
    }
}

unsafe extern "system" fn windowProc(Window: usize, Message: u32, WParam: usize, LParam: isize) -> isize {
    match catch_unwind(AssertUnwindSafe(|| handle(Window, Message, WParam, LParam))) {
        Ok(Some(Result)) => Result,
        _ => forward(Window, Message, WParam, LParam),
    }
}

pub fn installWindowHook(Window: usize) -> Result<(), String> {
    if Window == 0 {
        return Err("no window".into());
    }
    if PreviousProc.load(Ordering::Acquire) != 0 {
        return Ok(());
    }
    let Current = unsafe { GetWindowLongPtrW(Window, WindowProcIndex) };
    if Current == 0 {
        return Err(format!("reading the window procedure failed ({})", unsafe { GetLastError() }));
    }
    PreviousProc.store(Current as usize, Ordering::Release);
    let Replaced = unsafe { SetWindowLongPtrW(Window, WindowProcIndex, windowProc as *const () as usize as isize) };
    if Replaced == 0 {
        PreviousProc.store(0, Ordering::Release);
        return Err(format!("replacing the window procedure failed ({})", unsafe { GetLastError() }));
    }
    PreviousProc.store(Replaced as usize, Ordering::Release);
    HookedWindow.store(Window, Ordering::Relaxed);
    Ok(())
}

unsafe extern "system" fn visitWindow(Window: usize, Data: isize) -> i32 {
    unsafe {
        let mut Process = 0u32;
        GetWindowThreadProcessId(Window, &mut Process);
        if Process != GetCurrentProcessId() || IsWindowVisible(Window) == 0 {
            return 1;
        }
        let mut Buffer = [0u16; 64];
        let Length = GetClassNameW(Window, Buffer.as_mut_ptr(), Buffer.len() as i32).max(0) as usize;
        if String::from_utf16_lossy(&Buffer[..Length]) == "UnrealWindow" {
            *(Data as *mut usize) = Window;
            return 0;
        }
    }
    1
}

pub fn findGameWindow() -> usize {
    let mut Found: usize = 0;
    unsafe { EnumWindows(visitWindow, &mut Found as *mut usize as isize) };
    Found
}
