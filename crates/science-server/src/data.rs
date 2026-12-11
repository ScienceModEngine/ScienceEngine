use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use science_engine::{FString, readString};
use science_log::{debug as writeDebug, warn as writeWarn};

const Magic: &[u8; 8] = b"SCIDATA1";
const MaxValue: usize = 1 << 20;

pub static WorldSaveTrampoline: AtomicUsize = AtomicUsize::new(0);
pub static PlayerSaveTrampoline: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct Store {
    Entries: BTreeMap<String, Vec<u8>>,
    Dirty: bool,
}

#[derive(Default)]
struct Stores {
    Folder: Option<PathBuf>,
    World: Option<Store>,
    Players: HashMap<String, Store>,
}

static State: Mutex<Option<Stores>> = Mutex::new(None);

fn fileFor(Folder: &Path, Player: Option<&str>) -> PathBuf {
    let Name = match Player {
        None => "World.scidata".to_string(),
        Some(Id) => format!("Player_{}.scidata", Id.chars().filter(|Letter| Letter.is_ascii_alphanumeric() || matches!(Letter, '-' | '_' | '.')).collect::<String>()),
    };
    Folder.join("SCIENCE").join(Name)
}

fn readStore(File: &Path) -> Store {
    let mut Loaded = Store::default();
    let Ok(Bytes) = std::fs::read(File) else { return Loaded };
    if Bytes.len() < 12 || &Bytes[..8] != Magic {
        writeWarn(&format!("{} is not SCIENCE! save data; ignoring it", File.display()));
        return Loaded;
    }
    let mut At = 12usize;
    let Count = u32::from_le_bytes([Bytes[8], Bytes[9], Bytes[10], Bytes[11]]) as usize;
    for _ in 0..Count {
        let Some(KeySize) = Bytes.get(At..At + 2).map(|Raw| u16::from_le_bytes([Raw[0], Raw[1]]) as usize) else { break };
        At += 2;
        let Some(Key) = Bytes.get(At..At + KeySize).map(|Raw| String::from_utf8_lossy(Raw).into_owned()) else { break };
        At += KeySize;
        let Some(Size) = Bytes.get(At..At + 4).map(|Raw| u32::from_le_bytes([Raw[0], Raw[1], Raw[2], Raw[3]]) as usize) else { break };
        At += 4;
        let Some(Value) = Bytes.get(At..At + Size) else { break };
        At += Size;
        Loaded.Entries.insert(Key, Value.to_vec());
    }
    Loaded
}

fn writeStore(File: &Path, Saved: &Store) -> bool {
    let mut Bytes = Magic.to_vec();
    Bytes.extend((Saved.Entries.len() as u32).to_le_bytes());
    for (Key, Value) in &Saved.Entries {
        Bytes.extend((Key.len() as u16).to_le_bytes());
        Bytes.extend(Key.as_bytes());
        Bytes.extend((Value.len() as u32).to_le_bytes());
        Bytes.extend(Value);
    }
    if let Some(Parent) = File.parent() {
        let _ = std::fs::create_dir_all(Parent);
    }
    let Staging = File.with_extension("scidata.new");
    if let Err(Problem) = std::fs::write(&Staging, &Bytes).and_then(|_| std::fs::rename(&Staging, File)) {
        writeWarn(&format!("could not save {}: {Problem}", File.display()));
        return false;
    }
    true
}

fn worldFolder(SavePath: &str) -> Option<PathBuf> {
    let Normal = SavePath.replace('\\', "/");
    let Parts: Vec<&str> = Normal.split('/').collect();
    let At = Parts.iter().rposition(|Part| Part.eq_ignore_ascii_case("Worlds"))?;
    Parts.get(At + 1).filter(|Name| !Name.is_empty() && !Name.contains('.'))?;
    Some(crate::engine::absoluteSave(&Parts[..At + 2].join("/")))
}

fn withStore<T>(Player: Option<&str>, Run: impl FnOnce(&mut Store) -> T) -> Option<T> {
    let mut Guard = State.lock().ok()?;
    let Current = Guard.get_or_insert_with(Stores::default);
    let Folder = Current.Folder.clone();
    let Target = match Player {
        None => Current.World.get_or_insert_with(|| Folder.as_deref().map(|Found| readStore(&fileFor(Found, None))).unwrap_or_default()),
        Some(Id) => Current.Players.entry(Id.to_string()).or_insert_with(|| Folder.as_deref().map(|Found| readStore(&fileFor(Found, Some(Id)))).unwrap_or_default()),
    };
    Some(Run(Target))
}

fn fullKey(Owner: &str, Key: &str) -> String {
    format!("{Owner}/{Key}")
}

pub fn get(Owner: &str, Player: Option<&str>, Key: &str) -> Option<Vec<u8>> {
    withStore(Player, |Found| Found.Entries.get(&fullKey(Owner, Key)).cloned()).flatten()
}

pub fn set(Owner: &str, Player: Option<&str>, Key: &str, Value: &[u8]) -> bool {
    if Key.is_empty() || Key.len() > 200 || Value.len() > MaxValue {
        return false;
    }
    withStore(Player, |Found| {
        Found.Entries.insert(fullKey(Owner, Key), Value.to_vec());
        Found.Dirty = true;
    })
    .is_some()
}

pub fn remove(Owner: &str, Player: Option<&str>, Key: &str) -> bool {
    withStore(Player, |Found| {
        let Removed = Found.Entries.remove(&fullKey(Owner, Key)).is_some();
        Found.Dirty |= Removed;
        Removed
    })
    .unwrap_or(false)
}

pub fn folderOf(Name: &str) -> Option<PathBuf> {
    worldFolder(&crate::engine::worldSavePath(Name))
}

pub fn openWorld(Name: &str) {
    let Folder = worldFolder(&crate::engine::worldSavePath(Name));
    writeDebug(&format!("save data: world {Name} in {}", Folder.as_ref().map(|Found| Found.display().to_string()).unwrap_or_else(|| "a folder not known yet".to_string())));
    if let Ok(mut Guard) = State.lock() {
        *Guard = Some(Stores { Folder, World: None, Players: HashMap::new() });
    }
}

pub fn closeWorld() {
    if let Ok(mut Guard) = State.lock() {
        *Guard = None;
    }
}

fn flush(Player: Option<&str>, AllPlayers: bool) {
    let Ok(mut Guard) = State.lock() else { return };
    let Some(Current) = Guard.as_mut() else { return };
    let Some(Folder) = Current.Folder.clone() else { return };
    let mut Written = 0;
    if Player.is_none()
        && let Some(World) = Current.World.as_mut().filter(|World| World.Dirty)
        && writeStore(&fileFor(&Folder, None), World)
    {
        World.Dirty = false;
        Written += 1;
    }
    for (Id, Stored) in Current.Players.iter_mut().filter(|(Id, Stored)| Stored.Dirty && (AllPlayers || Some(Id.as_str()) == Player)) {
        if writeStore(&fileFor(&Folder, Some(Id)), Stored) {
            Stored.Dirty = false;
            Written += 1;
        }
    }
    if Written > 0 {
        writeDebug(&format!("save data: wrote {Written} file(s) with the game's save"));
    }
}

fn saveOwner(Save: usize) -> String {
    let At = crate::engine::fieldAddress(Save, "SaveIdentifier");
    let Identifier = if At == 0 { String::new() } else { unsafe { readString(At as *const FString) } };
    Identifier.strip_prefix("Player_").unwrap_or(&Identifier).to_string()
}

pub unsafe extern "system" fn queueWorldSave(This: usize, Save: usize) {
    let Original: unsafe extern "system" fn(usize, usize) = unsafe { std::mem::transmute(WorldSaveTrampoline.load(Ordering::Acquire)) };
    unsafe { Original(This, Save) };
    flush(None, true);
    crate::events::saveHappened();
}

pub unsafe extern "system" fn queuePlayerSave(This: usize, Save: usize) {
    let Original: unsafe extern "system" fn(usize, usize) = unsafe { std::mem::transmute(PlayerSaveTrampoline.load(Ordering::Acquire)) };
    unsafe { Original(This, Save) };
    let Owner = saveOwner(Save);
    writeDebug(&format!("game save: player {Owner}"));
    if !Owner.is_empty() {
        flush(Some(&Owner), false);
        crate::events::queue(crate::events::PlayerSaved, crate::clients::idForSave(&Owner), &Owner);
    }
}
