use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::ffi::c_void;
use std::sync::{Arc, Mutex, OnceLock};

use science_engine::{FString, address, readString, wide};
use science_log::{debug as writeDebug, warn as writeWarn, withSource};

use crate::engine::{Held, controlChannel, currentWorld, netModeOf, serverConnection};

pub const ToServer: u64 = 0;
pub const ToEveryone: u64 = u64::MAX;
pub const SideServer: u32 = 0;
pub const SideClient: u32 = 1;
pub const ModeStandalone: u32 = 0;
pub const ModeDedicated: u32 = 1;
pub const ModeListen: u32 = 2;
pub const ModeClient: u32 = 3;

const OurByte: u8 = 0x53;
const Prefix: &str = "SCI1|";
const ChunkBytes: usize = 360;
pub const MaxMessage: usize = 64 * 1024;
const SendsPerTick: usize = 96;
const Alphabet: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub type Receiver = Arc<dyn Fn(u64, &[u8]) + Send + Sync>;

struct Listener {
    Owner: String,
    Channel: String,
    Side: u32,
    Run: Receiver,
}

enum Outgoing {
    Network { Connection: Held, Text: String },
    Local { Side: u32, Client: u64, Channel: String, Data: Vec<u8> },
}

struct Partial {
    Channel: String,
    Count: usize,
    Parts: Vec<Vec<u8>>,
}

static Listeners: Mutex<Vec<Listener>> = Mutex::new(Vec::new());
static Queue: Mutex<VecDeque<Outgoing>> = Mutex::new(VecDeque::new());
static Partials: Mutex<Option<HashMap<(usize, u64), Partial>>> = Mutex::new(None);
static NextMessage: AtomicU64 = AtomicU64::new(1);
static GameSpecific: AtomicU8 = AtomicU8::new(20);
static Checked: AtomicBool = AtomicBool::new(false);
static MessageOriginal: AtomicUsize = AtomicUsize::new(0);
static PatchedTable: AtomicUsize = AtomicUsize::new(0);
static SlotOffset: OnceLock<Option<usize>> = OnceLock::new();

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualProtect(Address: *mut c_void, Size: usize, Protection: u32, Previous: *mut u32) -> i32;
}

type MessageFn = unsafe extern "system" fn(usize, usize, u8, *const FString);
type SerializeFn = unsafe extern "system" fn(usize, *mut u8, i64);
type StringFn = unsafe extern "system" fn(usize, *mut FString) -> usize;
type BunchNewFn = unsafe extern "system" fn(usize, usize, bool) -> usize;
type BunchDeleteFn = unsafe extern "system" fn(usize, u32) -> usize;
type SendBunchFn = unsafe extern "system" fn(usize, *mut [i32; 2], usize, bool) -> *mut [i32; 2];

pub fn encode(Data: &[u8]) -> String {
    let mut Out = String::with_capacity(Data.len().div_ceil(3) * 4);
    for Group in Data.chunks(3) {
        let Value = (Group[0] as u32) << 16 | (*Group.get(1).unwrap_or(&0) as u32) << 8 | *Group.get(2).unwrap_or(&0) as u32;
        for Index in 0..4 {
            if Index <= Group.len() {
                Out.push(Alphabet[((Value >> (18 - Index * 6)) & 63) as usize] as char);
            } else {
                Out.push('=');
            }
        }
    }
    Out
}

pub fn decode(Text: &str) -> Option<Vec<u8>> {
    let mut Out = Vec::with_capacity(Text.len() / 4 * 3);
    let (mut Value, mut Bits) = (0u32, 0u32);
    for Letter in Text.bytes() {
        if Letter == b'=' {
            break;
        }
        let Digit = Alphabet.iter().position(|Known| *Known == Letter)? as u32;
        Value = (Value << 6) | Digit;
        Bits += 6;
        if Bits >= 8 {
            Bits -= 8;
            Out.push((Value >> Bits) as u8);
        }
    }
    Some(Out)
}

pub fn netMode() -> u32 {
    netModeOf(currentWorld()) as u32
}

pub fn fullChannel(Owner: &str, Channel: &str) -> String {
    if Channel.contains(':') { Channel.to_string() } else { format!("{Owner}:{Channel}") }
}

pub fn listen(Owner: &str, Channel: &str, Side: u32, Run: Receiver) {
    if let Ok(mut List) = Listeners.lock() {
        List.push(Listener { Owner: Owner.to_string(), Channel: fullChannel(Owner, Channel), Side, Run });
    }
}

pub fn removeOwner(Owner: &str) {
    if let Ok(mut List) = Listeners.lock() {
        List.retain(|Entry| Entry.Owner != Owner);
    }
}

pub fn queueNetwork(Connection: usize, Text: String) {
    if let Ok(mut Pending) = Queue.lock() {
        Pending.push_back(Outgoing::Network { Connection: Held::new(Connection), Text });
    }
}

pub fn queueLocal(Side: u32, Client: u64, Channel: String, Data: Vec<u8>) {
    if let Ok(mut Pending) = Queue.lock() {
        Pending.push_back(Outgoing::Local { Side, Client, Channel, Data });
    }
}

pub fn queueMessage(Connection: usize, Channel: &str, Data: &[u8]) {
    let Id = NextMessage.fetch_add(1, Ordering::Relaxed);
    let Count = Data.len().div_ceil(ChunkBytes).max(1);
    for Index in 0..Count {
        let Piece = &Data[(Index * ChunkBytes).min(Data.len())..((Index + 1) * ChunkBytes).min(Data.len())];
        queueNetwork(Connection, format!("{Prefix}M|{Id}|{Index}|{Count}|{Channel}|{}", encode(Piece)));
    }
}

pub fn send(Owner: &str, Channel: &str, Target: u64, Data: &[u8]) -> bool {
    if Data.len() > MaxMessage {
        writeWarn(&format!("{Owner}: message on {Channel} is {} bytes; the limit is {MaxMessage}", Data.len()));
        return false;
    }
    let Full = fullChannel(Owner, Channel);
    let Mode = netMode();
    match Target {
        ToServer => match Mode {
            ModeClient => {
                let Connection = serverConnection(currentWorld());
                if Connection == 0 {
                    return false;
                }
                queueMessage(Connection, &Full, Data);
                true
            }
            ModeDedicated => false,
            _ => {
                queueLocal(SideServer, crate::clients::localClient(), Full, Data.to_vec());
                true
            }
        },
        ToEveryone => {
            if Mode == ModeClient {
                return false;
            }
            for Entry in crate::clients::snapshot() {
                deliver(&Entry, &Full, Data);
            }
            true
        }
        Client => {
            if Mode == ModeClient {
                return false;
            }
            match crate::clients::find(Client) {
                Some(Entry) => {
                    deliver(&Entry, &Full, Data);
                    true
                }
                None => false,
            }
        }
    }
}

fn deliver(Entry: &crate::clients::ClientEntry, Channel: &str, Data: &[u8]) {
    if Entry.Local {
        queueLocal(SideClient, 0, Channel.to_string(), Data.to_vec());
    } else if Entry.Connection.alive() {
        queueMessage(Entry.Connection.Object, Channel, Data);
    }
}

fn dispatch(Side: u32, Client: u64, Channel: &str, Data: &[u8]) {
    let Wanted: Vec<(String, Receiver)> = match Listeners.lock() {
        Ok(List) => List.iter().filter(|Entry| Entry.Side == Side && Entry.Channel == Channel).map(|Entry| (Entry.Owner.clone(), Entry.Run.clone())).collect(),
        Err(_) => return,
    };
    if Wanted.is_empty() {
        writeDebug(&format!("no {} listener for {Channel}", if Side == SideServer { "server" } else { "client" }));
    }
    for (Owner, Run) in Wanted {
        withSource(&Owner, || Run(Client, Data));
    }
}

fn checkMessageType() {
    if Checked.swap(true, Ordering::AcqRel) {
        return;
    }
    let Table = address("ControlMessageNames");
    if Table == 0 {
        return;
    }
    for Index in 0..256usize {
        let Name = unsafe { *((Table + Index * 8) as *const usize) } as *const u16;
        if Name.is_null() {
            continue;
        }
        let mut Length = 0usize;
        while Length < 64 && unsafe { *Name.add(Length) } != 0 {
            Length += 1;
        }
        if String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(Name, Length) }) == "GameSpecific" {
            GameSpecific.store(Index as u8, Ordering::Release);
            writeDebug(&format!("control message GameSpecific is {Index}"));
            return;
        }
    }
    writeWarn("the GameSpecific control message was not found; SCIENCE! messages may not work");
}

pub fn pump() {
    checkMessageType();
    hookGameInstance(crate::engine::gameInstance(currentWorld()));
    let mut Budget = SendsPerTick;
    loop {
        let Next = match Queue.lock() {
            Ok(mut Pending) => match Pending.front() {
                Some(Outgoing::Network { .. }) if Budget == 0 => None,
                _ => Pending.pop_front(),
            },
            Err(_) => None,
        };
        let Some(Item) = Next else { break };
        match Item {
            Outgoing::Network { Connection, Text } => {
                Budget -= 1;
                if Connection.alive() && !unsafe { sendControl(Connection.Object, &Text) } {
                    writeDebug(&format!("a SCIENCE! message could not be sent: {}", if crate::engine::controlChannel(Connection.Object) == 0 { "no control channel" } else { "a send function is missing" }));
                }
            }
            Outgoing::Local { Side, Client, Channel, Data } => dispatch(Side, Client, &Channel, &Data),
        }
    }
}

unsafe fn sendControl(Connection: usize, Text: &str) -> bool {
    let Keys = ["ControlBunchNew", "ControlBunchDelete", "BitWriterSerialize", "ArchiveString", "ChannelSendBunch"];
    let Found: Vec<usize> = Keys.iter().map(|Key| address(Key)).collect();
    if Found.contains(&0) {
        return false;
    }
    let Channel = controlChannel(Connection);
    if Channel == 0 {
        return false;
    }
    unsafe {
        let New: BunchNewFn = std::mem::transmute(Found[0]);
        let Delete: BunchDeleteFn = std::mem::transmute(Found[1]);
        let Write: SerializeFn = std::mem::transmute(Found[2]);
        let WriteString: StringFn = std::mem::transmute(Found[3]);
        let Send: SendBunchFn = std::mem::transmute(Found[4]);
        let mut Storage = vec![0u64; 1024];
        let Bunch = Storage.as_mut_ptr() as usize;
        New(Bunch, Channel, false);
        let mut Kind = GameSpecific.load(Ordering::Acquire);
        Write(Bunch, &mut Kind, 1);
        let mut Byte = OurByte;
        Write(Bunch, &mut Byte, 1);
        let mut Chars = wide(Text);
        let mut Header = FString { Data: Chars.as_mut_ptr(), Num: Chars.len() as i32, Max: Chars.len() as i32 };
        WriteString(Bunch, &mut Header);
        let mut Range = [0i32; 2];
        Send(Channel, &mut Range, Bunch, true);
        Delete(Bunch, 0);
    }
    true
}

fn messageSlot() -> Option<usize> {
    *SlotOffset.get_or_init(|| {
        let (Function, Archive) = (address("ControlReceivedBunch"), address("ArchiveString"));
        if Function == 0 || Archive == 0 {
            return None;
        }
        let Code = unsafe { std::slice::from_raw_parts(Function as *const u8, 0x1800) };
        let mut SeenString = None;
        for Index in 0..Code.len() - 6 {
            if SeenString.is_none() && Code[Index] == 0xE8 {
                let Relative = i32::from_le_bytes([Code[Index + 1], Code[Index + 2], Code[Index + 3], Code[Index + 4]]);
                if (Function + Index + 5).wrapping_add(Relative as isize as usize) == Archive {
                    SeenString = Some(Index);
                }
            }
            if SeenString.is_some_and(|At| Index > At) && Code[Index] == 0xFF && Code[Index + 1] & 0xF8 == 0x90 && Code[Index + 1] & 7 != 4 {
                let Offset = i32::from_le_bytes([Code[Index + 2], Code[Index + 3], Code[Index + 4], Code[Index + 5]]);
                return (Offset > 0 && Offset % 8 == 0).then_some(Offset as usize);
            }
        }
        None
    })
}

unsafe extern "system" fn gameMessage(This: usize, Connection: usize, Byte: u8, Message: *const FString) {
    if Byte == OurByte {
        received(Connection, &unsafe { readString(Message) });
        return;
    }
    let Original = MessageOriginal.load(Ordering::Acquire);
    if Original != 0 {
        let Call: MessageFn = unsafe { std::mem::transmute(Original) };
        unsafe { Call(This, Connection, Byte, Message) };
    }
}

pub fn hookGameInstance(Instance: usize) {
    if Instance == 0 {
        return;
    }
    let Table = unsafe { *(Instance as *const usize) };
    if Table == 0 || PatchedTable.load(Ordering::Acquire) == Table {
        return;
    }
    PatchedTable.store(Table, Ordering::Release);
    let Some(Offset) = messageSlot() else {
        writeWarn("SCIENCE! messages are off: the game's message handler was not found in this build");
        return;
    };
    let Slot = Table + Offset;
    let Ours = gameMessage as *const () as usize;
    unsafe {
        let Current = *(Slot as *const usize);
        if Current == Ours {
            return;
        }
        MessageOriginal.store(Current, Ordering::Release);
        let mut Previous = 0u32;
        if VirtualProtect(Slot as *mut c_void, 8, 0x04, &mut Previous) == 0 {
            writeWarn("SCIENCE! messages are off: the game instance could not be hooked");
            return;
        }
        *(Slot as *mut usize) = Ours;
        VirtualProtect(Slot as *mut c_void, 8, Previous, &mut Previous);
    }
    writeDebug(&format!("SCIENCE! messages: game instance hooked (slot {Offset:#x})"));
}

fn received(Connection: usize, Message: &str) {
    let Some(Body) = Message.strip_prefix(Prefix) else { return };
    let mut Fields = Body.splitn(2, '|');
    let (Kind, Rest) = (Fields.next().unwrap_or_default(), Fields.next().unwrap_or_default());
    match Kind {
        "M" => chunk(Connection, Rest),
        "W" => crate::join::welcomed(Connection, Rest),
        "H" => crate::join::hello(Connection, Rest),
        _ => writeDebug(&format!("unknown SCIENCE! message kind {Kind}")),
    }
}

fn chunk(Connection: usize, Rest: &str) {
    let Parts: Vec<&str> = Rest.splitn(5, '|').collect();
    if Parts.len() != 5 {
        return;
    }
    let (Some(Id), Some(Index), Some(Count)) = (Parts[0].parse::<u64>().ok(), Parts[1].parse::<usize>().ok(), Parts[2].parse::<usize>().ok()) else { return };
    let (Channel, Payload) = match Parts[3..] {
        [Channel, Payload] => (Channel, Payload),
        _ => return,
    };
    let Some(Data) = decode(Payload) else { return };
    if Count == 0 || Count > MaxMessage.div_ceil(ChunkBytes) || Index >= Count {
        return;
    }
    let Complete = {
        let Ok(mut Guard) = Partials.lock() else { return };
        let Map = Guard.get_or_insert_with(HashMap::new);
        let Entry = Map.entry((Connection, Id)).or_insert_with(|| Partial { Channel: Channel.to_string(), Count, Parts: Vec::new() });
        if Entry.Parts.len() != Index || Entry.Count != Count {
            Map.remove(&(Connection, Id));
            return;
        }
        Entry.Parts.push(Data);
        if Entry.Parts.len() == Entry.Count { Map.remove(&(Connection, Id)) } else { None }
    };
    let Some(Done) = Complete else { return };
    let Joined: Vec<u8> = Done.Parts.concat();
    if netMode() == ModeClient {
        dispatch(SideClient, 0, &Done.Channel, &Joined);
    } else {
        dispatch(SideServer, crate::clients::idForConnection(Connection), &Done.Channel, &Joined);
    }
}
