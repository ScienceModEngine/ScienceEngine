use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use science_engine::{FString, address, callNamed, classByPath, classOf, engineClass, findObject, findPropertyDeep, isAlive, objectIndex, writeString};

const SuperOffset: usize = 0x40;

static ServerSide: AtomicBool = AtomicBool::new(false);

pub fn setServerSide(Server: bool) {
    ServerSide.store(Server, Ordering::Release);
}

static Offsets: Mutex<Option<HashMap<(usize, String), Option<usize>>>> = Mutex::new(None);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Held {
    pub Object: usize,
    pub Index: i32,
}

impl Held {
    pub fn new(Object: usize) -> Held {
        Held { Object, Index: objectIndex(Object).unwrap_or(-1) }
    }

    pub fn alive(&self) -> bool {
        self.Object != 0 && isAlive(self.Object, self.Index)
    }
}

pub fn fieldOffset(Object: usize, Name: &str) -> Option<usize> {
    let Class = unsafe { classOf(Object) };
    if Class == 0 {
        return None;
    }
    let Key = (Class, Name.to_string());
    if let Ok(Guard) = Offsets.lock()
        && let Some(Found) = Guard.as_ref().and_then(|Map| Map.get(&Key))
    {
        return *Found;
    }
    let Found = findPropertyDeep(Class, Name).map(|Property| Property.Offset);
    if let Ok(mut Guard) = Offsets.lock() {
        Guard.get_or_insert_with(HashMap::new).insert(Key, Found);
    }
    Found
}

pub fn pointerField(Object: usize, Name: &str) -> usize {
    if Object == 0 {
        return 0;
    }
    fieldOffset(Object, Name).map(|Offset| unsafe { *((Object + Offset) as *const usize) }).unwrap_or(0)
}

pub fn fieldAddress(Object: usize, Name: &str) -> usize {
    if Object == 0 {
        return 0;
    }
    fieldOffset(Object, Name).map(|Offset| Object + Offset).unwrap_or(0)
}

pub fn currentWorld() -> usize {
    let At = address("GWorld");
    if At == 0 { 0 } else { unsafe { *(At as *const usize) } }
}

pub fn netModeOf(World: usize) -> u8 {
    if World == 0 {
        return 0;
    }
    if ServerSide.load(Ordering::Acquire) {
        return 1;
    }
    let Driver = pointerField(World, "NetDriver");
    match (Driver, pointerField(Driver, "ServerConnection")) {
        (0, _) => 0,
        (_, 0) => 2,
        _ => 3,
    }
}

pub fn savedDir() -> PathBuf {
    let Function = address("ProjectSavedDir");
    let Exe = std::env::current_exe().ok().and_then(|Found| Found.parent().map(Path::to_path_buf)).unwrap_or_default();
    if Function == 0 {
        return Exe.join("../../Saved");
    }
    let Call: unsafe extern "system" fn() -> *const FString = unsafe { std::mem::transmute(Function) };
    let Text = unsafe { science_engine::readString(Call()) };
    let Found = PathBuf::from(&Text);
    if Found.is_absolute() { Found } else { Exe.join(Found) }
}

pub fn absoluteSave(SavePath: &str) -> PathBuf {
    let Found = PathBuf::from(SavePath);
    if Found.is_absolute() { Found } else { savedDir().join("SaveGames").join(Found) }
}

pub fn isA(Object: usize, Wanted: usize) -> bool {
    if Object == 0 || Wanted == 0 {
        return false;
    }
    let mut Class = unsafe { classOf(Object) };
    let mut Steps = 0;
    while Class != 0 && Steps < 64 {
        if Class == Wanted {
            return true;
        }
        Class = unsafe { *((Class + SuperOffset) as *const usize) };
        Steps += 1;
    }
    false
}

pub fn isNetConnection(Object: usize) -> bool {
    isA(Object, engineClass("NetConnectionClass"))
}

pub fn gameInstance(World: usize) -> usize {
    pointerField(World, "OwningGameInstance")
}

pub fn serverConnection(World: usize) -> usize {
    pointerField(pointerField(World, "NetDriver"), "ServerConnection")
}

static ControlChannels: Mutex<Vec<(Held, Held)>> = Mutex::new(Vec::new());

pub fn controlChannel(Connection: usize) -> usize {
    if let Ok(mut Known) = ControlChannels.lock() {
        Known.retain(|(Owner, Channel)| Owner.alive() && Channel.alive());
        if let Some((_, Channel)) = Known.iter().find(|(Owner, _)| Owner.Object == Connection) {
            return Channel.Object;
        }
    }
    let At = fieldAddress(Connection, "OpenChannels");
    if At == 0 {
        return 0;
    }
    let (Data, Count) = unsafe { (*(At as *const usize), *((At + 8) as *const i32)) };
    if Data == 0 || Count <= 0 {
        return 0;
    }
    for Index in 0..Count.min(4096) as usize {
        let Channel = unsafe { *((Data + Index * 8) as *const usize) };
        if Channel != 0 && unsafe { science_engine::nameOf(classOf(Channel)) } == "ControlChannel" {
            if let Ok(mut Known) = ControlChannels.lock() {
                Known.push((Held::new(Connection), Held::new(Channel)));
            }
            return Channel;
        }
    }
    0
}

pub fn playerName(PlayerState: usize) -> String {
    callNamed(PlayerState, "GetPlayerName", |_| {}).map(|mut Block| Block.getString("ReturnValue")).unwrap_or_default()
}

pub fn playerSaveId(PlayerState: usize) -> String {
    let Function = address("PlayerSaveId");
    if PlayerState == 0 || Function == 0 {
        return String::new();
    }
    let mut Out = FString { Data: std::ptr::null_mut(), Num: 0, Max: 0 };
    unsafe {
        let Call: unsafe extern "system" fn(*mut FString, usize) -> *mut FString = std::mem::transmute(Function);
        Call(&mut Out, PlayerState);
        let Text = science_engine::readString(&Out);
        science_engine::freeString(&mut Out);
        Text
    }
}

pub fn playerSave(World: usize, SaveId: &str) -> usize {
    let (Function, Instance) = (address("PlayerSaveGet"), gameInstance(World));
    if Function == 0 || Instance == 0 || SaveId.is_empty() {
        return 0;
    }
    let Key = science_engine::WideText::new(SaveId);
    let Call: unsafe extern "system" fn(usize, *const FString, bool) -> usize = unsafe { std::mem::transmute(Function) };
    unsafe { Call(Instance, Key.string(), false) }
}

pub fn worldSavePath(WorldName: &str) -> String {
    let Function = address("WorldSavePath");
    if Function == 0 || WorldName.is_empty() {
        return String::new();
    }
    let (Name, Level) = (science_engine::WideText::new(WorldName), science_engine::WideText::new("MetaData"));
    let mut Out = FString { Data: std::ptr::null_mut(), Num: 0, Max: 0 };
    unsafe {
        let Call: unsafe extern "system" fn(*mut FString, *const FString, *const FString, bool, i32) -> *mut FString = std::mem::transmute(Function);
        Call(&mut Out, Name.string(), Level.string(), false, 0);
        let Text = science_engine::readString(&Out);
        science_engine::freeString(&mut Out);
        Text
    }
}

pub fn consoleCommand(World: usize, Command: &str) {
    let Library = findObject(classByPath(""), "/Script/Engine.Default__KismetSystemLibrary");
    callNamed(Library, "ExecuteConsoleCommand", |Block| {
        Block.setPointer("WorldContextObject", World);
        let Pointer = Block.pointer();
        if let Some(Found) = findPropertyDeep(science_engine::findFunction(Library, "ExecuteConsoleCommand"), "Command") {
            unsafe { writeString(Command, Pointer.add(Found.Offset)) };
        }
    });
}

pub fn kick(World: usize, Controller: usize, Reason: &str) -> bool {
    let Function = address("KickPlayer");
    let Session = pointerField(pointerField(World, "AuthorityGameMode"), "GameSession");
    if Function == 0 || Session == 0 || Controller == 0 {
        return false;
    }
    let mut Text = [0u64; 3];
    unsafe {
        science_engine::writeText(Reason, Text.as_mut_ptr() as *mut u8);
        let Call: unsafe extern "system" fn(usize, usize, *const u64) -> bool = std::mem::transmute(Function);
        Call(Session, Controller, Text.as_ptr())
    }
}
