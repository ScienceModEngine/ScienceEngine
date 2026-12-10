use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use science_engine::{nameOf, readString};
use science_log::{debug as writeDebug, info as writeLog, withSource};

use crate::engine::{Held, currentWorld, fieldAddress, gameInstance, netModeOf, serverConnection};
use crate::wire::ModeClient;

pub const PlayerJoined: u32 = 0;
pub const PlayerLeft: u32 = 1;
pub const PlayerSaved: u32 = 2;
pub const WorldLoaded: u32 = 3;
pub const WorldSaved: u32 = 4;
pub const WorldUnloaded: u32 = 5;
pub const MapLoaded: u32 = 6;
pub const MapUnloaded: u32 = 7;
pub const Connected: u32 = 8;
pub const Disconnected: u32 = 9;

const SaveSettle: Duration = Duration::from_millis(600);
const FrontEndMaps: [&str; 2] = ["MainMenu", "ServerEntry"];

pub type Watcher = Arc<dyn Fn(u32, u64, &str) + Send + Sync>;

#[derive(Default)]
struct Seen {
    World: Option<Held>,
    Map: String,
    ActiveSave: String,
    Connection: usize,
    ConnectedSent: bool,
    SavedAt: Option<Instant>,
}

static Watchers: Mutex<Vec<(String, Watcher)>> = Mutex::new(Vec::new());
static Pending: Mutex<Vec<(u32, u64, String)>> = Mutex::new(Vec::new());
static Tracked: Mutex<Option<Seen>> = Mutex::new(None);

pub fn name(Event: u32) -> &'static str {
    match Event {
        PlayerJoined => "player joined",
        PlayerLeft => "player left",
        PlayerSaved => "player saved",
        WorldLoaded => "world loaded",
        WorldSaved => "world saved",
        WorldUnloaded => "world unloaded",
        MapLoaded => "map loaded",
        MapUnloaded => "map unloaded",
        Connected => "connected",
        Disconnected => "disconnected",
        _ => "unknown",
    }
}

pub fn watch(Owner: &str, Run: Watcher) {
    if let Ok(mut List) = Watchers.lock() {
        List.push((Owner.to_string(), Run));
    }
}

pub fn removeOwner(Owner: &str) {
    if let Ok(mut List) = Watchers.lock() {
        List.retain(|(Existing, _)| Existing != Owner);
    }
}

pub fn emit(Event: u32, Client: u64, Detail: &str) {
    writeDebug(&format!("game event: {}{}", name(Event), if Detail.is_empty() { String::new() } else { format!(" ({Detail})") }));
    let Wanted: Vec<(String, Watcher)> = Watchers.lock().map(|List| List.clone()).unwrap_or_default();
    for (Owner, Run) in Wanted {
        withSource(&Owner, || Run(Event, Client, Detail));
    }
}

pub fn queue(Event: u32, Client: u64, Detail: &str) {
    if let Ok(mut List) = Pending.lock() {
        List.push((Event, Client, Detail.to_string()));
    }
}

pub fn connected() {
    let Send = match Tracked.lock() {
        Ok(mut Guard) => {
            let Current = Guard.get_or_insert_with(Seen::default);
            !std::mem::replace(&mut Current.ConnectedSent, true)
        }
        Err(_) => false,
    };
    if Send {
        queue(Connected, 0, "");
    }
}

pub fn saveHappened() {
    if let Ok(mut Guard) = Tracked.lock() {
        Guard.get_or_insert_with(Seen::default).SavedAt = Some(Instant::now());
    }
}

pub fn activeSave(World: usize) -> String {
    let At = fieldAddress(gameInstance(World), "ActiveWorldSaveName");
    if At == 0 { String::new() } else { unsafe { readString(At as *const science_engine::FString) } }
}

pub fn tick() {
    let World = currentWorld();
    let Mode = netModeOf(World) as u32;
    let mut Fire: Vec<(u32, u64, String)> = Pending.lock().map(|mut List| std::mem::take(&mut *List)).unwrap_or_default();
    if let Ok(mut Guard) = Tracked.lock() {
        let Current = Guard.get_or_insert_with(Seen::default);
        let WorldChanged = World != 0 && Current.World.map(|Known| Known.Object != World || !Known.alive()).unwrap_or(true);
        if WorldChanged {
            if !Current.Map.is_empty() {
                Fire.push((MapUnloaded, 0, std::mem::take(&mut Current.Map)));
            }
            Current.World = Some(Held::new(World));
            Current.Map = unsafe { nameOf(World) };
            writeLog(&format!("map {} ({})", Current.Map, ["singleplayer", "dedicated server", "hosting", "client"].get(Mode as usize).copied().unwrap_or("?")));
            Fire.push((MapLoaded, 0, Current.Map.clone()));
        }
        if World != 0 {
            let Playing = Mode != ModeClient && !FrontEndMaps.iter().any(|Map| Current.Map.eq_ignore_ascii_case(Map));
            let Active = if Playing { activeSave(World) } else { String::new() };
            if Active != Current.ActiveSave {
                let Previous = std::mem::replace(&mut Current.ActiveSave, Active.clone());
                if !Previous.is_empty() {
                    crate::data::closeWorld();
                    Fire.push((WorldUnloaded, 0, Previous));
                }
                if !Active.is_empty() {
                    crate::data::openWorld(&Active);
                    Fire.push((WorldLoaded, 0, Active));
                }
            }
        }
        let Connection = if Mode == ModeClient { serverConnection(World) } else { 0 };
        if Connection != Current.Connection {
            if Current.ConnectedSent {
                Fire.push((Disconnected, 0, String::new()));
            }
            Current.ConnectedSent = false;
            Current.Connection = Connection;
        }
        if Current.SavedAt.map(|When| When.elapsed() >= SaveSettle).unwrap_or(false) {
            Current.SavedAt = None;
            Fire.push((WorldSaved, 0, Current.ActiveSave.clone()));
        }
    }
    for (Event, Client, Detail) in Fire {
        emit(Event, Client, &Detail);
    }
}
