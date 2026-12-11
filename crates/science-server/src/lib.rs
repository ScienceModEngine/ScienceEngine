#![cfg(windows)]
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

mod clients;
mod data;
mod engine;
mod events;
mod join;
mod wire;

use std::sync::atomic::{AtomicUsize, Ordering};

use science::Side;
use science_engine::{address, installDetour};
use science_log::{debug as writeDebug, warn as writeWarn};

pub use events::{Connected, Disconnected, MapLoaded, MapUnloaded, PlayerJoined, PlayerLeft, PlayerSaved, Watcher, WorldLoaded, WorldSaved, WorldUnloaded};
pub use join::{LocalMod, RejectRow, Rejection, RowKind, setAllowWithoutScience, setLocalMods, setRejectHandler};
pub use wire::{MaxMessage, ModeClient, ModeDedicated, ModeListen, ModeStandalone, Receiver, SideClient, SideServer, ToEveryone, ToServer, netMode};

static TickTrampoline: AtomicUsize = AtomicUsize::new(0);

fn hook(Keys: &[&str], Replacement: usize, Slot: &'static AtomicUsize, What: &str) -> bool {
    let Some(Target) = Keys.iter().map(|Key| address(Key)).find(|Found| *Found != 0) else {
        writeWarn(&format!("{What}: not in this build"));
        return false;
    };
    match unsafe { installDetour(Target, Replacement, Slot) } {
        Ok(()) => true,
        Err(Problem) => {
            writeWarn(&format!("{What}: {Problem}"));
            false
        }
    }
}

unsafe extern "system" fn engineTick(This: usize, Delta: f32, Idle: bool) {
    wire::pump();
    clients::tick();
    events::tick();
    join::tick();
    let Original: unsafe extern "system" fn(usize, f32, bool) = unsafe { std::mem::transmute(TickTrampoline.load(Ordering::Acquire)) };
    unsafe { Original(This, Delta, Idle) }
}

pub fn start(Running: Side) {
    engine::setServerSide(Running == Side::Server);
    let mut Ready = hook(&["EngineTick"], engineTick as *const () as usize, &TickTrampoline, "engine tick");
    Ready &= hook(&["AbioticApproveLogin", "ApproveLogin"], join::approveLogin as *const () as usize, &join::ApproveTrampoline, "join check");
    if Running == Side::Client {
        Ready &= hook(&["AbioticLoginOptions", "LoginOptions"], join::loginOptions as *const () as usize, &join::OptionsTrampoline, "login options");
        Ready &= hook(&["NetworkFailure"], join::networkFailure as *const () as usize, &join::NetworkTrampoline, "network failures");
        Ready &= hook(&["TravelFailure"], join::travelFailure as *const () as usize, &join::TravelTrampoline, "travel failures");
    }
    let Saves = hook(&["QueueWorldSave"], data::queueWorldSave as *const () as usize, &data::WorldSaveTrampoline, "world saves") & hook(&["QueuePlayerSave"], data::queuePlayerSave as *const () as usize, &data::PlayerSaveTrampoline, "player saves");
    clients::start();
    writeDebug(&format!("science-server: {}, save data {}", if Ready { "ready" } else { "partly unavailable" }, if Saves { "ready" } else { "unavailable" }));
}

pub fn listen(Owner: &str, Channel: &str, Side: u32, Run: Receiver) {
    wire::listen(Owner, Channel, Side, Run);
}

pub fn send(Owner: &str, Channel: &str, Target: u64, Data: &[u8]) -> bool {
    wire::send(Owner, Channel, Target, Data)
}

pub fn watchEvents(Owner: &str, Run: Watcher) {
    events::watch(Owner, Run);
}

pub fn activeWorldName() -> String {
    events::activeSave(engine::currentWorld())
}

pub fn worldFolderOf(Name: &str) -> Option<std::path::PathBuf> {
    data::folderOf(Name)
}

pub fn currentWorld() -> usize {
    engine::currentWorld()
}

pub fn consoleCommand(Command: &str) -> bool {
    let World = engine::currentWorld();
    if World == 0 {
        return false;
    }
    engine::consoleCommand(World, Command);
    true
}

pub fn removeOwner(Owner: &str) {
    wire::removeOwner(Owner);
    events::removeOwner(Owner);
}

pub fn clientIds() -> Vec<u64> {
    clients::snapshot().into_iter().map(|Entry| Entry.Id).collect()
}

pub fn clientName(Id: u64) -> String {
    clients::name(Id)
}

pub fn clientSaveId(Id: u64) -> String {
    clients::saveId(Id)
}

pub fn clientMods(Id: u64) -> Vec<(String, String)> {
    clients::find(Id).map(|Entry| Entry.Mods).unwrap_or_default()
}

pub fn clientLocal(Id: u64) -> bool {
    clients::find(Id).map(|Entry| Entry.Local).unwrap_or(false)
}

pub fn clientHasScience(Id: u64) -> bool {
    clients::find(Id).map(|Entry| Entry.Science).unwrap_or(false)
}

pub fn clientController(Id: u64) -> usize {
    clients::controller(Id)
}

pub fn clientPlayerState(Id: u64) -> usize {
    clients::playerState(Id)
}

pub fn clientSave(Id: u64) -> usize {
    clients::save(Id)
}

pub fn kick(Id: u64, Reason: &str) -> bool {
    clients::kick(Id, Reason)
}

pub fn serverMods() -> Option<Vec<LocalMod>> {
    join::serverMods()
}

pub fn dataGet(Owner: &str, Client: Option<u64>, Key: &str) -> Option<Vec<u8>> {
    let Player = match Client {
        Some(Id) => Some(clients::saveId(Id)).filter(|Found| !Found.is_empty())?,
        None => String::new(),
    };
    data::get(Owner, Client.map(|_| Player.as_str()), Key)
}

pub fn dataSet(Owner: &str, Client: Option<u64>, Key: &str, Value: &[u8]) -> bool {
    let Player = match Client {
        Some(Id) => match Some(clients::saveId(Id)).filter(|Found| !Found.is_empty()) {
            Some(Found) => Found,
            None => return false,
        },
        None => String::new(),
    };
    data::set(Owner, Client.map(|_| Player.as_str()), Key, Value)
}

pub fn dataRemove(Owner: &str, Client: Option<u64>, Key: &str) -> bool {
    let Player = match Client {
        Some(Id) => match Some(clients::saveId(Id)).filter(|Found| !Found.is_empty()) {
            Some(Found) => Found,
            None => return false,
        },
        None => String::new(),
    };
    data::remove(Owner, Client.map(|_| Player.as_str()), Key)
}
