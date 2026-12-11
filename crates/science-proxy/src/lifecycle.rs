use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use science::abi::{self, Trigger};
use science_log::{debug as writeDebug, withSource};

struct Opaque(*mut c_void);
unsafe impl Send for Opaque {}
unsafe impl Sync for Opaque {}

struct Listener {
    Owner: String,
    Kind: u32,
    Run: Trigger,
    Data: Opaque,
}

static Listeners: Mutex<Vec<Listener>> = Mutex::new(Vec::new());
static ReadyDone: AtomicBool = AtomicBool::new(false);
static EngineDone: AtomicBool = AtomicBool::new(false);

fn happened(Kind: u32) -> bool {
    match Kind {
        abi::LoaderReady => ReadyDone.load(Ordering::Acquire),
        abi::LoaderEngineReady => EngineDone.load(Ordering::Acquire),
        _ => false,
    }
}

fn repeats(Kind: u32) -> bool {
    Kind == abi::LoaderTitleScreen
}

pub fn known(Kind: u32) -> bool {
    matches!(Kind, abi::LoaderReady | abi::LoaderEngineReady | abi::LoaderTitleScreen)
}

pub fn subscribe(Owner: &str, Kind: u32, Run: Trigger, Data: *mut c_void) -> bool {
    if !known(Kind) {
        return false;
    }
    if happened(Kind) {
        withSource(Owner, || unsafe { Run(Data) });
        return true;
    }
    if let Ok(mut List) = Listeners.lock() {
        List.push(Listener { Owner: Owner.to_string(), Kind, Run, Data: Opaque(Data) });
    }
    true
}

pub fn removeOwner(Owner: &str) {
    if let Ok(mut List) = Listeners.lock() {
        List.retain(|Item| Item.Owner != Owner);
    }
}

fn fire(Kind: u32, Label: &str) {
    match Kind {
        abi::LoaderReady => ReadyDone.store(true, Ordering::Release),
        abi::LoaderEngineReady => EngineDone.store(true, Ordering::Release),
        _ => {}
    }
    let Due: Vec<(String, Trigger, usize)> = {
        let Ok(mut List) = Listeners.lock() else { return };
        let Found = List.iter().filter(|Item| Item.Kind == Kind).map(|Item| (Item.Owner.clone(), Item.Run, Item.Data.0 as usize)).collect();
        if !repeats(Kind) {
            List.retain(|Item| Item.Kind != Kind);
        }
        Found
    };
    writeDebug(&format!("{Label}: {} listener(s)", Due.len()));
    for (Owner, Run, Data) in Due {
        withSource(&Owner, || unsafe { Run(Data as *mut c_void) });
    }
}

pub fn ready() {
    fire(abi::LoaderReady, "all mods started");
}

pub fn isEngineReady() -> bool {
    EngineDone.load(Ordering::Acquire)
}

pub fn engineReady() {
    if !EngineDone.load(Ordering::Acquire) {
        fire(abi::LoaderEngineReady, "the engine is ready");
    }
}

pub fn titleScreen() {
    engineReady();
    fire(abi::LoaderTitleScreen, "title screen");
}
