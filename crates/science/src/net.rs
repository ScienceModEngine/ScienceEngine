use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::abi::{self, ModHandle, Text};
use crate::engine::{Object, readText};
use crate::{Mod, link, reportPanic};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NetMode {
    Standalone,
    DedicatedServer,
    ListenServer,
    Client,
}

pub fn mode() -> NetMode {
    match link().map(|Link| unsafe { (Link.Table.netMode)() }).unwrap_or(abi::NetStandalone) {
        abi::NetDedicatedServer => NetMode::DedicatedServer,
        abi::NetListenServer => NetMode::ListenServer,
        abi::NetClient => NetMode::Client,
        _ => NetMode::Standalone,
    }
}

pub fn isServer() -> bool {
    mode() != NetMode::Client
}

pub fn clients() -> Vec<Client> {
    let Some(Link) = link() else { return Vec::new() };
    let mut Buffer = vec![0u64; 64];
    let Count = unsafe { (Link.Table.clientList)(Buffer.as_mut_ptr(), Buffer.len()) };
    if Count > Buffer.len() {
        Buffer = vec![0u64; Count];
        unsafe { (Link.Table.clientList)(Buffer.as_mut_ptr(), Buffer.len()) };
    }
    Buffer.truncate(Count.min(Buffer.len()));
    Buffer.into_iter().map(Client).collect()
}

fn modList(Text: &str) -> Vec<(String, String)> {
    Text.split('~').filter_map(|Item| Item.split_once('@')).map(|(Identity, Version)| (Identity.to_string(), Version.to_string())).collect()
}

pub fn serverMods() -> Option<Vec<(String, String)>> {
    let Link = link()?;
    let Text = readText(|Out, Capacity| unsafe { (Link.Table.serverText)(abi::ServerTextMods, Out, Capacity) });
    if Text.is_empty() {
        return None;
    }
    Some(modList(Text.strip_prefix('+').unwrap_or(&Text)))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Client(pub u64);

impl Client {
    fn text(self, What: u32) -> String {
        let Some(Link) = link() else { return String::new() };
        readText(|Out, Capacity| unsafe { (Link.Table.clientText)(self.0, What, Out, Capacity) })
    }

    fn object(self, What: u32) -> Option<Object> {
        let Found = link().map(|Link| unsafe { (Link.Table.clientObject)(self.0, What) }).unwrap_or(0);
        if Found == 0 { None } else { Some(Object(Found)) }
    }

    fn flag(self, What: u32) -> bool {
        link().map(|Link| unsafe { (Link.Table.clientFlag)(self.0, What) }).unwrap_or(false)
    }

    pub fn name(self) -> String {
        self.text(abi::ClientTextName)
    }

    pub fn id(self) -> String {
        self.text(abi::ClientTextSaveId)
    }

    pub fn mods(self) -> Vec<(String, String)> {
        modList(&self.text(abi::ClientTextMods))
    }

    pub fn isLocal(self) -> bool {
        self.flag(abi::ClientFlagLocal)
    }

    pub fn hasScience(self) -> bool {
        self.flag(abi::ClientFlagScience)
    }

    pub fn controller(self) -> Option<Object> {
        self.object(abi::ClientObjectController)
    }

    pub fn playerState(self) -> Option<Object> {
        self.object(abi::ClientObjectPlayerState)
    }

    pub fn save(self) -> Option<Object> {
        self.object(abi::ClientObjectSave)
    }

    pub fn kick(self, Reason: &str) -> bool {
        link().map(|Link| unsafe { (Link.Table.clientKick)(self.0, Text::from(Reason)) }).unwrap_or(false)
    }

    pub fn data(self) -> Data {
        Data { Scope: self.0 }
    }
}

pub struct Data {
    Scope: u64,
}

pub fn world() -> Data {
    Data { Scope: abi::DataWorld }
}

impl Data {
    pub fn get(&self, Key: &str) -> Option<Vec<u8>> {
        let Link = link()?;
        let mut Buffer = vec![0u8; 256];
        let Needed = unsafe { (Link.Table.dataGet)(Link.Handle, self.Scope, Text::from(Key), Buffer.as_mut_ptr(), Buffer.len()) };
        if Needed < 0 {
            return None;
        }
        let Needed = Needed as usize;
        if Needed > Buffer.len() {
            Buffer = vec![0u8; Needed];
            unsafe { (Link.Table.dataGet)(Link.Handle, self.Scope, Text::from(Key), Buffer.as_mut_ptr(), Buffer.len()) };
        }
        Buffer.truncate(Needed);
        Some(Buffer)
    }

    pub fn getText(&self, Key: &str) -> Option<String> {
        self.get(Key).map(|Bytes| String::from_utf8_lossy(&Bytes).into_owned())
    }

    pub fn set(&self, Key: &str, Value: &[u8]) -> bool {
        link().map(|Link| unsafe { (Link.Table.dataSet)(Link.Handle, self.Scope, Text::from(Key), Value.as_ptr(), Value.len()) }).unwrap_or(false)
    }

    pub fn setText(&self, Key: &str, Value: &str) -> bool {
        self.set(Key, Value.as_bytes())
    }

    pub fn remove(&self, Key: &str) -> bool {
        link().map(|Link| unsafe { (Link.Table.dataRemove)(Link.Handle, self.Scope, Text::from(Key)) }).unwrap_or(false)
    }
}

type ServerRun = Box<dyn Fn(Client, &[u8]) + Send + Sync>;
type ClientRun = Box<dyn Fn(&[u8]) + Send + Sync>;
type EventRun = Box<dyn Fn(&GameEvent) + Send + Sync>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameEvent {
    PlayerJoined(Client),
    PlayerLeft(Client),
    PlayerSaved(Client),
    WorldLoaded(String),
    WorldSaved(String),
    WorldUnloaded(String),
    MapLoaded(String),
    MapUnloaded(String),
    Connected,
    Disconnected,
}

impl GameEvent {
    fn from(Code: u32, Who: u64, Detail: String) -> Option<GameEvent> {
        Some(match Code {
            abi::GamePlayerJoined => GameEvent::PlayerJoined(Client(Who)),
            abi::GamePlayerLeft => GameEvent::PlayerLeft(Client(Who)),
            abi::GamePlayerSaved => GameEvent::PlayerSaved(Client(Who)),
            abi::GameWorldLoaded => GameEvent::WorldLoaded(Detail),
            abi::GameWorldSaved => GameEvent::WorldSaved(Detail),
            abi::GameWorldUnloaded => GameEvent::WorldUnloaded(Detail),
            abi::GameMapLoaded => GameEvent::MapLoaded(Detail),
            abi::GameMapUnloaded => GameEvent::MapUnloaded(Detail),
            abi::GameConnected => GameEvent::Connected,
            abi::GameDisconnected => GameEvent::Disconnected,
            _ => return None,
        })
    }
}

unsafe extern "C" fn runServer(UserData: *mut c_void, Sender: u64, Data: *const u8, Size: usize) {
    let Run = unsafe { &*(UserData as *const ServerRun) };
    let Bytes = if Data.is_null() || Size == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(Data, Size) } };
    if let Err(Payload) = catch_unwind(AssertUnwindSafe(|| Run(Client(Sender), Bytes))) {
        reportPanic(Payload.as_ref());
    }
}

unsafe extern "C" fn runClient(UserData: *mut c_void, _Sender: u64, Data: *const u8, Size: usize) {
    let Run = unsafe { &*(UserData as *const ClientRun) };
    let Bytes = if Data.is_null() || Size == 0 { &[][..] } else { unsafe { std::slice::from_raw_parts(Data, Size) } };
    if let Err(Payload) = catch_unwind(AssertUnwindSafe(|| Run(Bytes))) {
        reportPanic(Payload.as_ref());
    }
}

unsafe extern "C" fn runEvent(UserData: *mut c_void, Code: u32, Who: u64, Detail: Text) {
    let Run = unsafe { &*(UserData as *const EventRun) };
    let Some(Event) = GameEvent::from(Code, Who, unsafe { Detail.read() }) else { return };
    if let Err(Payload) = catch_unwind(AssertUnwindSafe(|| Run(&Event))) {
        reportPanic(Payload.as_ref());
    }
}

#[derive(Clone)]
pub struct Channel {
    Handle: ModHandle,
    Name: String,
}

impl Channel {
    fn send(&self, Target: u64, Data: &[u8]) -> bool {
        link().map(|Link| unsafe { (Link.Table.netSend)(self.Handle, Text::from(&self.Name), Target, Data.as_ptr(), Data.len()) }).unwrap_or(false)
    }

    pub fn toServer(&self, Data: &[u8]) -> bool {
        self.send(abi::SendToServer, Data)
    }

    pub fn toClient(&self, Target: Client, Data: &[u8]) -> bool {
        Target.0 != abi::SendToServer && Target.0 != abi::SendToEveryone && self.send(Target.0, Data)
    }

    pub fn toEveryone(&self, Data: &[u8]) -> bool {
        self.send(abi::SendToEveryone, Data)
    }

    pub fn onServer(&self, Run: impl Fn(Client, &[u8]) + Send + Sync + 'static) -> bool {
        let Some(Link) = link() else { return false };
        let Boxed: ServerRun = Box::new(Run);
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        unsafe { (Link.Table.netListen)(self.Handle, Text::from(&self.Name), abi::ListenOnServer, runServer, UserData) }
    }

    pub fn onClient(&self, Run: impl Fn(&[u8]) + Send + Sync + 'static) -> bool {
        let Some(Link) = link() else { return false };
        let Boxed: ClientRun = Box::new(Run);
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        unsafe { (Link.Table.netListen)(self.Handle, Text::from(&self.Name), abi::ListenOnClient, runClient, UserData) }
    }
}

impl Mod {
    pub fn channel(&self, Name: &str) -> Channel {
        Channel { Handle: self.Handle, Name: Name.to_string() }
    }

    pub fn onGame(&self, Run: impl Fn(&GameEvent) + Send + Sync + 'static) -> bool {
        let Some(Link) = link() else { return false };
        let Boxed: EventRun = Box::new(Run);
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        unsafe { (Link.Table.onGameEvent)(self.Handle, runEvent, UserData) }
    }

    pub fn onJoin(&self, Run: impl Fn(Client) + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if let GameEvent::PlayerJoined(Who) = Event { Run(*Who) })
    }

    pub fn onLeave(&self, Run: impl Fn(Client) + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if let GameEvent::PlayerLeft(Who) = Event { Run(*Who) })
    }

    pub fn onPlayerSave(&self, Run: impl Fn(Client) + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if let GameEvent::PlayerSaved(Who) = Event { Run(*Who) })
    }

    pub fn onLoad(&self, Run: impl Fn(&str) + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if let GameEvent::WorldLoaded(World) = Event { Run(World) })
    }

    pub fn onSave(&self, Run: impl Fn(&str) + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if let GameEvent::WorldSaved(World) = Event { Run(World) })
    }

    pub fn onUnload(&self, Run: impl Fn(&str) + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if let GameEvent::WorldUnloaded(World) = Event { Run(World) })
    }

    pub fn onMapLoad(&self, Run: impl Fn(&str) + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if let GameEvent::MapLoaded(Map) = Event { Run(Map) })
    }

    pub fn onMapUnload(&self, Run: impl Fn(&str) + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if let GameEvent::MapUnloaded(Map) = Event { Run(Map) })
    }

    pub fn onConnect(&self, Run: impl Fn() + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if *Event == GameEvent::Connected { Run() })
    }

    pub fn onDisconnect(&self, Run: impl Fn() + Send + Sync + 'static) -> bool {
        self.onGame(move |Event| if *Event == GameEvent::Disconnected { Run() })
    }
}
