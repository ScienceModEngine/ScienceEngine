#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CoreSource: &str = "SCIENCE!";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
    Crash,
}

impl Level {
    pub fn label(self) -> &'static str {
        match self {
            Level::Debug => "debug",
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "ERROR",
            Level::Crash => "CRASH",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ScienceError {
    pub Source: String,
    pub Message: String,
}

impl fmt::Display for ScienceError {
    fn fmt(&self, Formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(Formatter, "[{}] {}", self.Source, self.Message)
    }
}

impl std::error::Error for ScienceError {}

struct LogState {
    MainFile: File,
    Folder: PathBuf,
}

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub Sequence: u64,
    pub Time: f64,
    pub LogLevel: Level,
    pub Source: String,
    pub Text: String,
}

#[derive(Clone, Debug)]
pub struct Alert {
    pub Source: String,
    pub Title: String,
    pub Detail: String,
}

struct Memory {
    Entries: VecDeque<LogEntry>,
    NextSequence: u64,
    Alerts: Vec<Alert>,
}

const HistoryLimit: usize = 5000;

static State: OnceLock<Mutex<LogState>> = OnceLock::new();
static Recent: Mutex<Memory> = Mutex::new(Memory { Entries: VecDeque::new(), NextSequence: 1, Alerts: Vec::new() });

thread_local! {
    static SourceStack: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub fn openLog(Folder: &Path) {
    let _ = fs::create_dir_all(Folder);
    if let Ok(MainFile) = OpenOptions::new().create(true).write(true).truncate(true).open(Folder.join("SCIENCE.log")) {
        let _ = State.set(Mutex::new(LogState { MainFile, Folder: Folder.to_path_buf() }));
    }
}

pub fn logFolder() -> Option<PathBuf> {
    State.get().and_then(|Locked| Locked.lock().ok().map(|Opened| Opened.Folder.clone()))
}

fn timestamp() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|Elapsed| Elapsed.as_secs_f64()).unwrap_or(0.0)
}

pub fn currentSource() -> String {
    activeSource().unwrap_or_else(|| CoreSource.to_string())
}

pub fn activeSource() -> Option<String> {
    SourceStack.try_with(|Stack| Stack.try_borrow().ok().and_then(|Stack| Stack.last().cloned())).ok().flatten()
}

pub fn withSource<T>(Source: &str, Run: impl FnOnce() -> T) -> T {
    SourceStack.with(|Stack| Stack.borrow_mut().push(Source.to_string()));
    let Value = Run();
    SourceStack.with(|Stack| Stack.borrow_mut().pop());
    Value
}

pub fn history(Since: u64) -> Vec<LogEntry> {
    Recent.lock().map(|Memory| Memory.Entries.iter().filter(|Entry| Entry.Sequence > Since).cloned().collect()).unwrap_or_default()
}

pub fn alert(Source: &str, Title: &str, Detail: &str) {
    write(Source, Level::Error, &format!("{Title}: {Detail}"));
    if let Ok(mut Memory) = Recent.lock() {
        Memory.Alerts.push(Alert { Source: Source.to_string(), Title: Title.to_string(), Detail: Detail.to_string() });
    }
}

pub fn takeAlerts() -> Vec<Alert> {
    Recent.lock().map(|mut Memory| std::mem::take(&mut Memory.Alerts)).unwrap_or_default()
}

pub fn write(Source: &str, LogLevel: Level, Text: &str) {
    let Time = timestamp();
    if let Ok(mut Memory) = Recent.lock() {
        let Sequence = Memory.NextSequence;
        Memory.NextSequence += 1;
        Memory.Entries.push_back(LogEntry { Sequence, Time, LogLevel, Source: Source.to_string(), Text: Text.to_string() });
        while Memory.Entries.len() > HistoryLimit {
            Memory.Entries.pop_front();
        }
    }
    let Line = format!("[{Time:.3}] [{}] [{Source}] {Text}", LogLevel.label());
    if let Some(Locked) = State.get()
        && let Ok(mut Opened) = Locked.lock()
    {
        let _ = writeln!(Opened.MainFile, "{Line}");
        let _ = Opened.MainFile.flush();
        if LogLevel == Level::Crash {
            let CrashPath = Opened.Folder.join("Crashes");
            let _ = fs::create_dir_all(&CrashPath);
            let _ = fs::write(CrashPath.join(format!("crash-{:.0}.txt", timestamp())), format!("{Line}\n"));
        }
    }
}

pub struct Logger {
    pub Source: String,
}

impl Logger {
    pub fn new(Source: &str) -> Self {
        Logger { Source: Source.to_string() }
    }

    pub fn debug(&self, Text: &str) {
        write(&self.Source, Level::Debug, Text);
    }

    pub fn info(&self, Text: &str) {
        write(&self.Source, Level::Info, Text);
    }

    pub fn warn(&self, Text: &str) {
        write(&self.Source, Level::Warn, Text);
    }

    pub fn error(&self, Text: &str) {
        write(&self.Source, Level::Error, Text);
    }

    pub fn throwError(&self, Message: &str) -> ScienceError {
        write(&self.Source, Level::Error, Message);
        ScienceError { Source: self.Source.clone(), Message: Message.to_string() }
    }
}

pub fn debug(Text: &str) {
    write(&currentSource(), Level::Debug, Text);
}

pub fn info(Text: &str) {
    write(&currentSource(), Level::Info, Text);
}

pub fn warn(Text: &str) {
    write(&currentSource(), Level::Warn, Text);
}

pub fn error(Text: &str) {
    write(&currentSource(), Level::Error, Text);
}

pub fn throwError(Message: &str) -> ScienceError {
    let Source = currentSource();
    write(&Source, Level::Error, Message);
    ScienceError { Source, Message: Message.to_string() }
}

#[cfg(windows)]
mod crash {
    use super::{CoreSource, Level, activeSource, write};
    use std::ffi::c_void;
    use std::sync::RwLock;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[repr(C)]
    struct ExceptionRecord {
        Code: u32,
        Flags: u32,
        Next: *mut ExceptionRecord,
        Address: *mut c_void,
        ParameterCount: u32,
        Information: [usize; 15],
    }

    #[repr(C)]
    struct ExceptionPointers {
        Record: *mut ExceptionRecord,
        Context: *mut u8,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AddVectoredExceptionHandler(First: u32, Handler: unsafe extern "system" fn(*mut ExceptionPointers) -> i32) -> *mut c_void;
        fn GetModuleHandleExW(Flags: u32, Address: *const c_void, Module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(Module: *mut c_void, Buffer: *mut u16, Size: u32) -> u32;
        fn GetCurrentThreadId() -> u32;
    }

    const FromAddress: u32 = 0x4;
    const UnchangedRefcount: u32 = 0x2;
    const ContinueSearch: i32 = 0;
    const ReportLimit: u32 = 20;
    const ContextRsp: usize = 0x98;
    const ContextRip: usize = 0xF8;
    const StackScanBytes: usize = 0x4000;
    const HeaderBytes: usize = 0x1000;

    static Reported: AtomicU32 = AtomicU32::new(0);
    static Ranges: RwLock<Vec<(usize, usize, String)>> = RwLock::new(Vec::new());

    pub fn registerCode(Owner: &str, Base: usize, Size: usize) {
        if let Ok(mut List) = Ranges.write() {
            List.push((Base, Base + Size, Owner.to_string()));
        }
    }

    fn ownerOf(Address: usize) -> Option<String> {
        let List = Ranges.try_read().ok()?;
        List.iter().find(|(Start, End, _)| Address >= *Start + HeaderBytes && Address < *End).map(|(_, _, Owner)| Owner.clone())
    }

    fn describe(Code: u32) -> Option<&'static str> {
        match Code {
            0xC000_0005 => Some("access violation"),
            0xC000_001D => Some("illegal instruction"),
            0xC000_00FD => Some("stack overflow"),
            0xC000_0094 => Some("integer divide by zero"),
            0xC000_0096 => Some("privileged instruction"),
            _ => None,
        }
    }

    pub fn moduleAt(Address: usize) -> String {
        let mut Module: *mut c_void = std::ptr::null_mut();
        unsafe {
            if GetModuleHandleExW(FromAddress | UnchangedRefcount, Address as *const c_void, &mut Module) == 0 {
                return format!("{Address:#x} (no module)");
            }
            let mut Buffer = [0u16; 520];
            let Length = GetModuleFileNameW(Module, Buffer.as_mut_ptr(), Buffer.len() as u32) as usize;
            let Full = String::from_utf16_lossy(&Buffer[..Length.min(Buffer.len())]);
            let Name = Full.rsplit(['\\', '/']).next().unwrap_or(&Full).to_string();
            format!("{Name}+{:#x}", Address - Module as usize)
        }
    }

    fn stackBase() -> usize {
        let Base: usize;
        unsafe { std::arch::asm!("mov {}, gs:[0x8]", out(reg) Base, options(nostack, readonly, preserves_flags)) };
        Base
    }

    fn ownerOnStack(Rsp: usize) -> Option<(String, usize)> {
        let Top = stackBase();
        if Rsp == 0 || Top <= Rsp {
            return None;
        }
        let End = Top.min(Rsp + StackScanBytes);
        let mut Slot = Rsp & !7;
        while Slot + 8 <= End {
            let Value = unsafe { *(Slot as *const usize) };
            if let Some(Owner) = ownerOf(Value) {
                return Some((Owner, Value));
            }
            Slot += 8;
        }
        None
    }

    unsafe extern "system" fn onException(Pointers: *mut ExceptionPointers) -> i32 {
        unsafe {
            if Pointers.is_null() || (*Pointers).Record.is_null() {
                return ContinueSearch;
            }
            let Record = &*(*Pointers).Record;
            let Some(Kind) = describe(Record.Code) else { return ContinueSearch };
            let Context = (*Pointers).Context;
            let Rip = if Context.is_null() { Record.Address as usize } else { *(Context.add(ContextRip) as *const usize) };
            let Rsp = if Context.is_null() { 0 } else { *(Context.add(ContextRsp) as *const usize) };
            let Owner = ownerOf(Rip)
                .map(|Owner| format!("in {Owner} code"))
                .or_else(|| activeSource().filter(|Source| Source != CoreSource).map(|Source| format!("while {Source} was running")))
                .or_else(|| ownerOnStack(Rsp).map(|(Owner, Return)| format!("with {Owner} on the stack ({})", moduleAt(Return))));
            let Some(Owner) = Owner else { return ContinueSearch };
            if Reported.fetch_add(1, Ordering::Relaxed) >= ReportLimit {
                return ContinueSearch;
            }
            let Access = if Record.Code == 0xC000_0005 && Record.ParameterCount >= 2 {
                let Verb = match Record.Information[0] {
                    0 => "reading",
                    1 => "writing",
                    _ => "executing",
                };
                format!(", {Verb} {:#x}", Record.Information[1])
            } else {
                String::new()
            };
            let Source = activeSource().unwrap_or_else(|| CoreSource.to_string());
            write(
                &Source,
                Level::Crash,
                &format!("{Kind} ({:#010x}) at {}{Access}, {Owner}, thread {}", Record.Code, moduleAt(Rip), GetCurrentThreadId()),
            );
        }
        ContinueSearch
    }

    pub fn install() {
        unsafe {
            AddVectoredExceptionHandler(1, onException);
        }
        let Previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |Info| {
            let Where = Info.location().map(|Location| format!(" at {}:{}", Location.file(), Location.line())).unwrap_or_default();
            let What = Info.payload().downcast_ref::<&str>().map(|Text| Text.to_string())
                .or_else(|| Info.payload().downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".to_string());
            let Source = activeSource().unwrap_or_else(|| CoreSource.to_string());
            write(&Source, Level::Crash, &format!("panic in {Source}: {What}{Where}"));
            Previous(Info);
        }));
    }
}

#[cfg(windows)]
pub use crash::{install as installCrashHandlers, moduleAt, registerCode};
