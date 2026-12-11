use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use science::Side;
use science::abi::ModHandle;
use science_loadscreen::{Line, Mark, View};
use science_log::{currentSource, debug as writeDebug, info as writeLog, warn as writeWarn};

pub const StepSymbols: usize = 0;
pub const StepHooks: usize = 1;
pub const StepMods: usize = 2;
pub const StepRegister: usize = 3;
const StepNames: [&str; 4] = ["Reading game symbols", "Installing hooks", "Finding mods", "Registering mods"];
const MinimumShown: Duration = Duration::from_millis(1500);

static Shown: AtomicBool = AtomicBool::new(false);
static Opened: Mutex<Option<Instant>> = Mutex::new(None);
static StepStarted: Mutex<Option<Instant>> = Mutex::new(None);
static PhaseStarted: Mutex<Option<Instant>> = Mutex::new(None);
static EngineReady: AtomicBool = AtomicBool::new(false);
static Working: AtomicUsize = AtomicUsize::new(usize::MAX);
static WorkingName: Mutex<String> = Mutex::new(String::new());
static RegisterCount: Mutex<(usize, usize)> = Mutex::new((0, 0));
static TooEarly: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static InitTrampoline: AtomicUsize = AtomicUsize::new(0);
static Tail: Mutex<(u64, Vec<String>)> = Mutex::new((0, Vec::new()));

fn update(Change: impl FnOnce(&mut View)) {
    if Shown.load(Ordering::Acquire) {
        science_loadscreen::update(Change);
    }
}

fn logTail() -> Vec<String> {
    let Ok(mut Kept) = Tail.lock() else { return Vec::new() };
    for Entry in science_log::history(Kept.0) {
        Kept.0 = Entry.Sequence;
        Kept.1.push(format!("[{}] {}", Entry.Source, Entry.Text));
    }
    let Extra = Kept.1.len().saturating_sub(3);
    Kept.1.drain(..Extra);
    Kept.1.clone()
}

fn quitGame() {
    writeLog("the loader screen was closed during the loader phase: quitting the game");
    std::process::exit(0);
}

pub fn begin(Running: Side) {
    if let Ok(mut Slot) = PhaseStarted.lock() {
        *Slot = Some(Instant::now());
    }
    if Running != Side::Client || !crate::settings::enabledOr("LoaderScreen", true) {
        return;
    }
    let Initial = View {
        Version: format!("v{}", crate::Version),
        Detail: "client".to_string(),
        Steps: StepNames.iter().map(|Name| Line::new(Name, "", Mark::Waiting)).collect(),
        Task: "Starting".to_string(),
        ..View::default()
    };
    if science_loadscreen::open(Initial, quitGame, logTail) {
        Shown.store(true, Ordering::Release);
        if let Ok(mut Slot) = Opened.lock() {
            *Slot = Some(Instant::now());
        }
    } else {
        writeWarn("the loader screen could not open; the loader phase runs without it");
    }
}

pub fn describe(Running: Side, Stamp: u32) {
    update(|Current| Current.Detail = format!("{} side · build {Stamp:08x}", Running.name()));
}

pub fn step(Index: usize) {
    if let Ok(mut Slot) = StepStarted.lock() {
        *Slot = Some(Instant::now());
    }
    update(|Current| {
        if let Some(Entry) = Current.Steps.get_mut(Index) {
            Entry.State = Mark::Running;
        }
        Current.Task = StepNames.get(Index).copied().unwrap_or_default().to_string();
        Current.Count.clear();
        Current.Overall = None;
        Current.Work.clear();
        Current.WorkProgress = None;
    });
}

fn finishStep(Index: usize, State: Mark, Note: &str) {
    let Took = StepStarted.lock().ok().and_then(|Slot| *Slot).map(|Since| Since.elapsed().as_secs_f32()).unwrap_or(0.0);
    let Timing = format!("{Took:.1} s");
    update(|Current| {
        if let Some(Entry) = Current.Steps.get_mut(Index) {
            Entry.State = State;
            Entry.Note = if Note.is_empty() { Timing } else { format!("{Note} · {Timing}") };
        }
    });
}

pub fn done(Index: usize, Note: &str) {
    finishStep(Index, Mark::Done, Note);
}

pub fn failed(Index: usize, Note: &str) {
    finishStep(Index, Mark::Failed, Note);
}

pub fn showMods(Lines: Vec<Line>) {
    update(|Current| Current.Mods = Lines);
}

pub fn modState(Row: usize, State: Mark, Note: &str) {
    update(|Current| {
        if let Some(Entry) = Current.Mods.get_mut(Row) {
            Entry.State = State;
            Entry.Note = Note.to_string();
        }
    });
}

pub fn registering(Done: usize, Total: usize, Handle: ModHandle, Name: &str) {
    Working.store(Handle, Ordering::Release);
    if let Ok(mut Slot) = WorkingName.lock() {
        *Slot = Name.to_string();
    }
    if let Ok(mut Slot) = RegisterCount.lock() {
        *Slot = (Done, Total);
    }
    update(|Current| {
        Current.Count = if Total == 0 { "none".to_string() } else { format!("{} / {Total}", (Done + 1).min(Total)) };
        Current.Overall = Some(if Total == 0 { 1.0 } else { Done as f32 / Total as f32 });
        Current.Work = Name.to_string();
        Current.WorkProgress = None;
    });
}

pub fn registered() {
    Working.store(usize::MAX, Ordering::Release);
}

pub fn modWork(Handle: ModHandle, Step: Option<String>, Progress: Option<f32>) {
    if Working.load(Ordering::Acquire) != Handle {
        return;
    }
    let Name = WorkingName.lock().map(|Slot| Slot.clone()).unwrap_or_default();
    if let Some(Text) = &Step {
        writeDebug(&format!("register: {Text}"));
    }
    let (Done, Total) = RegisterCount.lock().map(|Slot| *Slot).unwrap_or((0, 0));
    update(|Current| {
        if let Some(Text) = Step {
            Current.Work = format!("{Name}: {Text}");
            Current.WorkProgress = None;
        }
        if let Some(Amount) = Progress {
            let Amount = Amount.clamp(0.0, 1.0);
            Current.WorkProgress = Some(Amount);
            if Total > 0 {
                Current.Overall = Some((Done as f32 + Amount) / Total as f32);
            }
        }
    });
}

pub fn finish() {
    let Took = PhaseStarted.lock().ok().and_then(|Slot| *Slot).map(|Since| Since.elapsed().as_secs_f32()).unwrap_or(0.0);
    writeLog(&format!("loader phase done in {Took:.1} s; the game starts now"));
    if !Shown.load(Ordering::Acquire) {
        return;
    }
    update(|Current| {
        Current.Task = "Starting Abiotic Factor".to_string();
        Current.Count.clear();
        Current.Overall = Some(1.0);
        Current.Work.clear();
        Current.WorkProgress = None;
    });
    let Since = Opened.lock().ok().and_then(|Slot| *Slot).map(|When| When.elapsed()).unwrap_or(MinimumShown);
    if Since < MinimumShown {
        std::thread::sleep(MinimumShown - Since);
    }
    science_loadscreen::close();
    Shown.store(false, Ordering::Release);
}

unsafe extern "system" fn engineInit(This: usize) -> i32 {
    engineStarting();
    let Original: unsafe extern "system" fn(usize) -> i32 = unsafe { std::mem::transmute(InitTrampoline.load(Ordering::Acquire)) };
    let Result = unsafe { Original(This) };
    crate::lifecycle::engineReady();
    Result
}

pub fn hookEngineInit() -> bool {
    let Target = science_engine::address("EngineLoopInit");
    if Target == 0 {
        writeWarn("FEngineLoop::Init is not in this build: mods start right after the loader phase");
        return false;
    }
    match unsafe { science_engine::installDetour(Target, engineInit as *const () as usize, &InitTrampoline) } {
        Ok(()) => true,
        Err(Problem) => {
            writeWarn(&format!("engine start hook: {Problem}; mods start right after the loader phase"));
            false
        }
    }
}

pub fn engineStarting() {
    if EngineReady.swap(true, Ordering::AcqRel) {
        return;
    }
    writeDebug("the engine core is ready: starting mods");
    crate::mods::mountContent();
    science_assets::sweep();
    crate::mods::startAll();
}

pub fn engineReady() -> bool {
    EngineReady.load(Ordering::Acquire)
}

pub fn tooEarly(What: &str) -> bool {
    if engineReady() {
        return false;
    }
    let Source = currentSource();
    let First = TooEarly.lock().map(|mut Slot| Slot.get_or_insert_with(HashSet::new).insert(format!("{Source}|{What}"))).unwrap_or(false);
    if First {
        writeWarn(&format!("{What} is not available while mods register: the engine has not started yet. Do this in Start."));
    }
    true
}
