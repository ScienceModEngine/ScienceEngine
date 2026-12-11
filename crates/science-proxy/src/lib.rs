#![cfg(windows)]
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

mod admin;
mod cheats;
mod commands;
mod edition;
mod lifecycle;
mod secret;
mod console;
mod firstrun;
mod gate;
mod loader;
mod mods;
mod official;
mod sandbox;
mod settings;
mod settingsmenu;
mod ui;
mod worldmenu;
mod worlds;

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::AtomicUsize;
use std::time::{Duration, Instant};

use science::Side;
use science_log::{CoreSource, Logger, installCrashHandlers, openLog};

type Module = *mut c_void;
type Pointer = *mut c_void;
type Result32 = i32;
type Bool32 = i32;

const Failure: Result32 = 0x8000_4005_u32 as i32;
const ProcessAttach: u32 = 1;
pub const Version: &str = env!("CARGO_PKG_VERSION");
const ClientExe: &str = "abioticfactor-win64-shipping.exe";
const ServerExe: &str = "abioticfactorserver-win64-shipping.exe";

static RunningSide: OnceLock<Side> = OnceLock::new();

pub fn runningSide() -> Side {
    RunningSide.get().copied().unwrap_or(Side::Client)
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemDirectoryW(Buffer: *mut u16, Size: u32) -> u32;
    fn LoadLibraryW(Name: *const u16) -> Module;
    fn GetProcAddress(Library: Module, Name: *const u8) -> *mut c_void;
    fn GetModuleFileNameW(Library: Module, Buffer: *mut u16, Size: u32) -> u32;
    fn GetModuleHandleW(Name: *const u16) -> Module;
    fn DisableThreadLibraryCalls(Library: Module) -> Bool32;
}

fn systemLibrary(Name: &str) -> Module {
    unsafe {
        let mut Buffer = [0u16; 520];
        let Length = GetSystemDirectoryW(Buffer.as_mut_ptr(), Buffer.len() as u32) as usize;
        let mut FullPath: Vec<u16> = Buffer[..Length.min(Buffer.len())].to_vec();
        FullPath.extend(format!("\\{Name}").encode_utf16());
        FullPath.push(0);
        LoadLibraryW(FullPath.as_ptr())
    }
}

macro_rules! forward {
    ($Library:literal, $Name:ident, fn($($Arg:ident: $Type:ty),*)) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "system" fn $Name($($Arg: $Type),*) -> Result32 {
            static Cache: OnceLock<usize> = OnceLock::new();
            let Address = *Cache.get_or_init(|| unsafe {
                let Library = systemLibrary($Library);
                if Library.is_null() {
                    return 0;
                }
                GetProcAddress(Library, concat!(stringify!($Name), "\0").as_ptr()) as usize
            });
            if Address == 0 {
                return Failure;
            }
            let Real: unsafe extern "system" fn($($Type),*) -> Result32 = unsafe { std::mem::transmute(Address) };
            unsafe { Real($($Arg),*) }
        }
    };
}

forward!("dwmapi.dll", DwmFlush, fn());
forward!("dwmapi.dll", DwmIsCompositionEnabled, fn(Enabled: *mut Bool32));
forward!("dwmapi.dll", DwmGetCompositionTimingInfo, fn(Target: Pointer, Info: Pointer));
forward!("dwmapi.dll", DwmSetWindowAttribute, fn(Target: Pointer, Attribute: u32, Value: Pointer, Size: u32));
forward!("dsound.dll", DirectSoundCreate, fn(Device: Pointer, Out: Pointer, Outer: Pointer));
forward!("dsound.dll", DirectSoundEnumerateA, fn(Callback: Pointer, Context: Pointer));
forward!("dsound.dll", DirectSoundEnumerateW, fn(Callback: Pointer, Context: Pointer));
forward!("dsound.dll", DllCanUnloadNow, fn());
forward!("dsound.dll", DllGetClassObject, fn(Class: Pointer, Interface: Pointer, Out: Pointer));
forward!("dsound.dll", DirectSoundCaptureCreate, fn(Device: Pointer, Out: Pointer, Outer: Pointer));
forward!("dsound.dll", DirectSoundCaptureEnumerateA, fn(Callback: Pointer, Context: Pointer));
forward!("dsound.dll", DirectSoundCaptureEnumerateW, fn(Callback: Pointer, Context: Pointer));
forward!("dsound.dll", GetDeviceID, fn(Source: Pointer, Destination: Pointer));
forward!(
    "dsound.dll",
    DirectSoundFullDuplexCreate,
    fn(Capture: Pointer, Render: Pointer, CaptureDesc: Pointer, RenderDesc: Pointer, Window: Pointer, Level: u32, Duplex: Pointer, CaptureBuffer: Pointer, RenderBuffer: Pointer, Outer: Pointer)
);
forward!("dsound.dll", DirectSoundCreate8, fn(Device: Pointer, Out: Pointer, Outer: Pointer));
forward!("dsound.dll", DirectSoundCaptureCreate8, fn(Device: Pointer, Out: Pointer, Outer: Pointer));

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(Library: Module, Reason: u32, Reserved: *mut c_void) -> Bool32 {
    if Reason == ProcessAttach {
        unsafe { DisableThreadLibraryCalls(Library) };
        if !Reserved.is_null() && sideOf(&modulePath(std::ptr::null_mut())).is_some() {
            unsafe { gate::hold(GetModuleHandleW(std::ptr::null()) as usize) };
        }
        let Library = Library as usize;
        if std::thread::Builder::new().name("SCIENCE!".into()).spawn(move || scienceMain(Library)).is_err() {
            gate::release();
        }
    }
    1
}

fn modulePath(Library: Module) -> PathBuf {
    let mut Buffer = vec![0u16; 1024];
    let Length = unsafe { GetModuleFileNameW(Library, Buffer.as_mut_ptr(), Buffer.len() as u32) } as usize;
    PathBuf::from(String::from_utf16_lossy(&Buffer[..Length.min(Buffer.len())]))
}

pub(crate) unsafe fn peHeader(Base: usize) -> Option<(u32, u32)> {
    unsafe {
        if *(Base as *const u16) != 0x5A4D {
            return None;
        }
        let Nt = Base + *((Base + 0x3C) as *const u32) as usize;
        if *(Nt as *const u32) != 0x0000_4550 {
            return None;
        }
        Some((*((Nt + 8) as *const u32), *((Nt + 24 + 56) as *const u32)))
    }
}

static MovieTrampoline: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn skipStartupMovies(_Player: usize) {
    science_log::debug("SkipIntro: the startup movies were not set up");
}

fn sideOf(ExePath: &Path) -> Option<Side> {
    let Name = ExePath.file_name()?.to_string_lossy().to_ascii_lowercase();
    match Name.as_str() {
        ClientExe => Some(Side::Client),
        ServerExe => Some(Side::Server),
        _ => None,
    }
}

fn scienceMain(OurModule: usize) {
    let Opener = gate::Opener;
    let ExePath = modulePath(std::ptr::null_mut());
    let Some(Running) = sideOf(&ExePath) else { return };
    let _ = RunningSide.set(Running);
    let GameDir = ExePath.parent().map(Path::to_path_buf).unwrap_or_default();
    let ScienceDir = GameDir.join("SCIENCE");
    openLog(&ScienceDir);
    installCrashHandlers();
    firstrun::prepare(&ScienceDir);
    let Log = Logger::new(CoreSource);
    Log.info(&format!("SCIENCE! v{Version} ({} side): the hook is in.", Running.name()));
    if gate::holding() {
        Log.debug("the game waits at its entry point until the loader phase is done");
    } else {
        Log.warn("SCIENCE! was not loaded at process start: the loader phase runs alongside the game");
    }
    loader::begin(Running);
    Log.debug(&format!("executable: {}", ExePath.display()));
    Log.debug(&format!("SCIENCE! module: {}", modulePath(OurModule as Module).display()));
    if let Some((_, OwnSize)) = unsafe { peHeader(OurModule) } {
        science_log::registerCode(CoreSource, OurModule, OwnSize as usize);
    }
    let Base = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    let Some((Stamp, Size)) = (unsafe { peHeader(Base) }) else {
        Log.error("could not read the PE header; stopping");
        loader::finish();
        return;
    };
    loader::describe(Running, Stamp);
    Log.debug(&format!("image base {Base:#x}, build stamp {Stamp:08x}, image size {:.1} MB", Size as f64 / 1_048_576.0));
    loader::step(loader::StepSymbols);
    if let Err(Problem) = science_engine::start(&ExePath, Base, Stamp, &ScienceDir) {
        loader::failed(loader::StepSymbols, "failed");
        Log.throwError(&format!("symbols: {Problem}"));
        loader::finish();
        return;
    }
    loader::done(loader::StepSymbols, "");
    loader::step(loader::StepHooks);
    if Running == Side::Client && settings::enabled("SkipIntro") {
        match unsafe { science_engine::installDetour(science_engine::address("MovieSetupFromIni"), skipStartupMovies as *const () as usize, &MovieTrampoline) } {
            Ok(()) => Log.debug("SkipIntro is on: startup movies will be skipped"),
            Err(Problem) => Log.warn(&format!("SkipIntro: {Problem}")),
        }
    }
    if let Err(Problem) = unsafe { science_datatype::installEventHook(science_engine::address("ProcessEvent")) } {
        loader::failed(loader::StepHooks, "failed");
        Log.throwError(&format!("ProcessEvent hook: {Problem}"));
        loader::finish();
        return;
    }
    Log.debug("ProcessEvent hooked");
    match unsafe { science_datatype::installScriptHook(science_engine::address("ScriptFunction")) } {
        Ok(()) => Log.debug("blueprint calls hooked"),
        Err(Problem) => Log.warn(&format!("blueprint call hook: {Problem}; patches see only calls that enter through ProcessEvent")),
    }
    official::start(Running);
    sandbox::start();
    science::linkLoader(&mods::ApiTable, mods::CoreHandle);
    worlds::start();
    if Running == Side::Client {
        science_key::setConfigFolder(&ScienceDir);
        science_key::startActions();
        science_key::startGameMenu();
        settingsmenu::start();
        worldmenu::start();
        secret::start();
        ui::start();
    }
    settingsmenu::setFolder(&ScienceDir);
    admin::start(&ScienceDir);
    commands::start(&ScienceDir);
    science_server::start(Running);
    cheats::start();
    science_assets::start();
    if Running == Side::Client {
        science_server::setRejectHandler(ui::showRejection);
    }
    let StartsWithEngine = loader::hookEngineInit();
    loader::done(loader::StepHooks, "");
    loader::step(loader::StepMods);
    let Found = mods::discover(&ScienceDir, Running);
    loader::done(loader::StepMods, &format!("{Found} to load"));
    loader::step(loader::StepRegister);
    mods::registerAll();
    loader::done(loader::StepRegister, "");
    loader::finish();
    drop(Opener);
    if !StartsWithEngine {
        loader::engineStarting();
    }
    if Running == Side::Server {
        Log.debug("server side: no overlay or keys; read SCIENCE.log");
        return;
    }
    let Waiting = Instant::now();
    let mut Window = science_key::findGameWindow();
    while Window == 0 && Waiting.elapsed() < Duration::from_secs(180) {
        std::thread::sleep(Duration::from_millis(250));
        Window = science_key::findGameWindow();
    }
    if Window == 0 {
        Log.error("the game window never appeared; keys and the console are off");
        return;
    }
    if StartsWithEngine {
        while !lifecycle::isEngineReady() && Waiting.elapsed() < Duration::from_secs(300) {
            std::thread::sleep(Duration::from_millis(100));
        }
        Window = science_key::findGameWindow();
        while Window == 0 && Waiting.elapsed() < Duration::from_secs(300) {
            std::thread::sleep(Duration::from_millis(250));
            Window = science_key::findGameWindow();
        }
    }
    match science_key::installWindowHook(Window) {
        Ok(()) => Log.debug(&format!("game window up after {:.1} s; keys hooked", Waiting.elapsed().as_secs_f64())),
        Err(Problem) => Log.error(&format!("window hook: {Problem}")),
    }
}
