use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};


use science_datatype::{EventCall, PatchMode, patchEvent};
use science_log::{CoreSource, info as writeLog};

use crate::engine::{Held, currentWorld, isNetConnection, netModeOf, playerName, playerSaveId, pointerField};
use crate::wire::ModeClient;

#[derive(Clone)]
pub struct ClientEntry {
    pub Id: u64,
    pub Controller: Held,
    pub Connection: Held,
    pub Local: bool,
    pub Name: String,
    pub SaveId: String,
    pub Science: bool,
    pub Mods: Vec<(String, String)>,
}

static Clients: Mutex<Vec<ClientEntry>> = Mutex::new(Vec::new());
static NextId: AtomicU64 = AtomicU64::new(1);

pub fn start() {
    patchEvent(
        CoreSource,
        "*:K2_PostLogin",
        PatchMode::Extend(Arc::new(|Call: &mut EventCall| {
            if let Some(Controller) = Call.read::<usize>("NewPlayer") {
                joined(Controller);
            }
        })),
    );
    patchEvent(
        CoreSource,
        "*:K2_OnLogout",
        PatchMode::Extend(Arc::new(|Call: &mut EventCall| {
            if let Some(Controller) = Call.read::<usize>("ExitingController") {
                left(Controller);
            }
        })),
    );
}

fn joined(Controller: usize) {
    let World = currentWorld();
    if Controller == 0 || netModeOf(World) as u32 == ModeClient {
        return;
    }
    if snapshot().iter().any(|Entry| Entry.Controller.Object == Controller && Entry.Controller.alive()) {
        return;
    }
    let Player = pointerField(Controller, "Player");
    let Remote = isNetConnection(Player);
    let State = pointerField(Controller, "PlayerState");
    let Entry = ClientEntry {
        Id: NextId.fetch_add(1, Ordering::Relaxed),
        Controller: Held::new(Controller),
        Connection: if Remote { Held::new(Player) } else { Held { Object: 0, Index: -1 } },
        Local: !Remote,
        Name: playerName(State),
        SaveId: playerSaveId(State),
        Science: !Remote,
        Mods: Vec::new(),
    };
    writeLog(&format!("player joined: {} ({}, {})", Entry.Name, if Entry.SaveId.is_empty() { "no save id" } else { &Entry.SaveId }, if Remote { "remote" } else { "local" }));
    let (Id, Connection, Name) = (Entry.Id, Entry.Connection.Object, Entry.Name.clone());
    if let Ok(mut List) = Clients.lock() {
        List.push(Entry);
    }
    if Remote {
        crate::join::sendWelcome(Connection);
    }
    crate::events::emit(crate::events::PlayerJoined, Id, &Name);
}

fn left(Controller: usize) {
    let Removed: Vec<ClientEntry> = match Clients.lock() {
        Ok(mut List) => {
            let (Gone, Kept): (Vec<ClientEntry>, Vec<ClientEntry>) = List.drain(..).partition(|Entry| Entry.Controller.Object == Controller);
            *List = Kept;
            Gone
        }
        Err(_) => return,
    };
    for Entry in Removed {
        writeLog(&format!("player left: {}", Entry.Name));
        crate::events::emit(crate::events::PlayerLeft, Entry.Id, &Entry.Name);
    }
}

pub fn tick() {
    let Lost: Vec<ClientEntry> = match Clients.lock() {
        Ok(mut List) => {
            let (Gone, Kept): (Vec<ClientEntry>, Vec<ClientEntry>) = List.drain(..).partition(|Entry| !Entry.Controller.alive());
            *List = Kept;
            Gone
        }
        Err(_) => return,
    };
    for Entry in Lost {
        crate::events::emit(crate::events::PlayerLeft, Entry.Id, &Entry.Name);
    }
}

pub fn snapshot() -> Vec<ClientEntry> {
    Clients.lock().map(|List| List.clone()).unwrap_or_default()
}

pub fn find(Id: u64) -> Option<ClientEntry> {
    Clients.lock().ok().and_then(|List| List.iter().find(|Entry| Entry.Id == Id).cloned())
}

pub fn localClient() -> u64 {
    Clients.lock().ok().and_then(|List| List.iter().find(|Entry| Entry.Local).map(|Entry| Entry.Id)).unwrap_or(0)
}

pub fn idForSave(SaveId: &str) -> u64 {
    Clients.lock().ok().and_then(|List| List.iter().find(|Entry| Entry.SaveId == SaveId).map(|Entry| Entry.Id)).unwrap_or(0)
}

pub fn idForConnection(Connection: usize) -> u64 {
    Clients.lock().ok().and_then(|List| List.iter().find(|Entry| Entry.Connection.Object == Connection).map(|Entry| Entry.Id)).unwrap_or(0)
}

pub fn markScience(Connection: usize, Mods: Vec<(String, String)>) {
    if let Ok(mut List) = Clients.lock()
        && let Some(Entry) = List.iter_mut().find(|Entry| Entry.Connection.Object == Connection)
    {
        Entry.Science = true;
        Entry.Mods = Mods;
    }
}

pub fn name(Id: u64) -> String {
    let Some(Entry) = find(Id) else { return String::new() };
    if !Entry.Controller.alive() {
        return Entry.Name;
    }
    let Fresh = playerName(pointerField(Entry.Controller.Object, "PlayerState"));
    if Fresh.is_empty() || Fresh == Entry.Name {
        return Entry.Name;
    }
    if let Ok(mut List) = Clients.lock()
        && let Some(Stored) = List.iter_mut().find(|Stored| Stored.Id == Id)
    {
        Stored.Name = Fresh.clone();
    }
    Fresh
}

pub fn saveId(Id: u64) -> String {
    let Some(Entry) = find(Id) else { return String::new() };
    if !Entry.SaveId.is_empty() || !Entry.Controller.alive() {
        return Entry.SaveId;
    }
    let Fresh = playerSaveId(pointerField(Entry.Controller.Object, "PlayerState"));
    if let Ok(mut List) = Clients.lock()
        && let Some(Stored) = List.iter_mut().find(|Stored| Stored.Id == Id)
    {
        Stored.SaveId = Fresh.clone();
    }
    Fresh
}

pub fn controller(Id: u64) -> usize {
    find(Id).filter(|Entry| Entry.Controller.alive()).map(|Entry| Entry.Controller.Object).unwrap_or(0)
}

pub fn playerState(Id: u64) -> usize {
    pointerField(controller(Id), "PlayerState")
}

pub fn save(Id: u64) -> usize {
    crate::engine::playerSave(currentWorld(), &saveId(Id))
}

pub fn kick(Id: u64, Reason: &str) -> bool {
    let Some(Entry) = find(Id) else { return false };
    if Entry.Local || !Entry.Controller.alive() {
        return false;
    }
    writeLog(&format!("kicking {}: {Reason}", Entry.Name));
    crate::engine::kick(currentWorld(), Entry.Controller.Object, Reason)
}
