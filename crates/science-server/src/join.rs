use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use science_engine::{FString, WideText, readString, replaceString};
use science_log::{debug as writeDebug, info as writeLog, warn as writeWarn};

use crate::engine::{consoleCommand, currentWorld, netModeOf, serverConnection};
use crate::wire::{ModeClient, queueNetwork};

const Marker: &str = "#SCIENCE:2|";
const OldMarker: &str = "#SCIENCE:1|";
const Download: &str = "https://github.com/ScienceModEngine/ScienceEngine/releases/latest";

static AllowWithoutScience: AtomicBool = AtomicBool::new(false);

pub fn setAllowWithoutScience(Allowed: bool) {
    AllowWithoutScience.store(Allowed, Ordering::Release);
}
const WelcomeWait: Duration = Duration::from_secs(12);
pub const LoaderVersion: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug)]
pub struct LocalMod {
    pub Identity: String,
    pub Name: String,
    pub Version: String,
    pub Both: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowKind {
    Missing,
    Version,
    Extra,
}

#[derive(Clone, Debug)]
pub struct RejectRow {
    pub Kind: RowKind,
    pub Name: String,
    pub Detail: String,
}

#[derive(Clone, Debug)]
pub struct Rejection {
    pub Title: String,
    pub Summary: String,
    pub Rows: Vec<RejectRow>,
}

struct Joining {
    Connection: usize,
    Since: Instant,
    Welcomed: bool,
    Reported: bool,
}

static Local: Mutex<Vec<LocalMod>> = Mutex::new(Vec::new());
static Handler: OnceLock<fn(Rejection)> = OnceLock::new();
static Session: Mutex<Option<Joining>> = Mutex::new(None);
static LastRejection: Mutex<Option<(String, Instant)>> = Mutex::new(None);
static ServerMods: Mutex<Option<Vec<LocalMod>>> = Mutex::new(None);
pub static OptionsTrampoline: AtomicUsize = AtomicUsize::new(0);
pub static ApproveTrampoline: AtomicUsize = AtomicUsize::new(0);
pub static NetworkTrampoline: AtomicUsize = AtomicUsize::new(0);
pub static TravelTrampoline: AtomicUsize = AtomicUsize::new(0);

pub fn setLocalMods(List: Vec<LocalMod>) {
    if let Ok(mut Slot) = Local.lock() {
        *Slot = List;
    }
}

pub fn setRejectHandler(Run: fn(Rejection)) {
    let _ = Handler.set(Run);
}

fn bothMods() -> Vec<LocalMod> {
    Local.lock().map(|List| List.iter().filter(|Entry| Entry.Both).cloned().collect()).unwrap_or_default()
}

fn escape(Text: &str) -> String {
    let mut Out = String::with_capacity(Text.len());
    for Letter in Text.chars() {
        match Letter {
            '%' | '~' | '@' | '?' | '|' | '#' | '=' | ' ' | '\n' | '\r' => Out.push_str(&format!("%{:02X}", Letter as u32)),
            _ => Out.push(Letter),
        }
    }
    Out
}

fn unescape(Text: &str) -> String {
    let mut Out = String::with_capacity(Text.len());
    let mut Letters = Text.chars();
    while let Some(Letter) = Letters.next() {
        if Letter == '%' {
            let Code: String = Letters.by_ref().take(2).collect();
            if let Ok(Value) = u32::from_str_radix(&Code, 16)
                && let Some(Decoded) = char::from_u32(Value)
            {
                Out.push(Decoded);
                continue;
            }
            Out.push('%');
            Out.push_str(&Code);
        } else {
            Out.push(Letter);
        }
    }
    Out
}

fn encodeList(List: &[LocalMod]) -> String {
    List.iter().map(|Entry| format!("{}@{}@{}", escape(&Entry.Identity), escape(&Entry.Version), escape(&Entry.Name))).collect::<Vec<_>>().join("~")
}

fn decodeList(Text: &str) -> Vec<LocalMod> {
    Text.split('~')
        .filter(|Item| !Item.is_empty())
        .filter_map(|Item| {
            let mut Parts = Item.split('@');
            let Identity = unescape(Parts.next()?);
            let Version = unescape(Parts.next().unwrap_or_default());
            let Name = unescape(Parts.next().unwrap_or_default());
            Some(LocalMod { Name: if Name.is_empty() { Identity.clone() } else { Name }, Identity, Version, Both: true })
        })
        .collect()
}

fn compare(Server: &[LocalMod], Client: &[LocalMod]) -> Vec<RejectRow> {
    let mut Rows = Vec::new();
    for Wanted in Server {
        match Client.iter().find(|Have| Have.Identity == Wanted.Identity) {
            None => Rows.push(RejectRow { Kind: RowKind::Missing, Name: Wanted.Name.clone(), Detail: format!("{} {}", Wanted.Identity, Wanted.Version) }),
            Some(Have) if Have.Version != Wanted.Version => Rows.push(RejectRow {
                Kind: RowKind::Version,
                Name: Wanted.Name.clone(),
                Detail: format!("you have {}, the server has {}", Have.Version, Wanted.Version),
            }),
            Some(_) => {}
        }
    }
    for Have in Client {
        if !Server.iter().any(|Wanted| Wanted.Identity == Have.Identity) {
            Rows.push(RejectRow { Kind: RowKind::Extra, Name: Have.Name.clone(), Detail: format!("{} {}: not on this server", Have.Identity, Have.Version) });
        }
    }
    Rows
}

fn rowText(Row: &RejectRow) -> String {
    match Row.Kind {
        RowKind::Missing => format!("Missing: {} ({})", Row.Name, Row.Detail),
        RowKind::Version => format!("Different version: {} ({})", Row.Name, Row.Detail),
        RowKind::Extra => format!("Not on this server: {} ({})", Row.Name, Row.Detail),
    }
}

fn option(Options: &str, Key: &str) -> Option<String> {
    Options.split('?').filter_map(|Pair| Pair.split_once('=')).find(|(Name, _)| Name.trim().eq_ignore_ascii_case(Key)).map(|(_, Value)| Value.to_string())
}

fn joinProblem(Options: &str) -> Option<String> {
    let Server = bothMods();
    match option(Options, "SciMods") {
        None if Server.is_empty() && AllowWithoutScience.load(Ordering::Acquire) => None,
        None => {
            let Names: Vec<String> = Server.iter().map(|Entry| format!("{} {}", Entry.Name, Entry.Version)).collect();
            let Mods = if Names.is_empty() { String::new() } else { format!(" You also need these mods: {}.", Names.join(", ")) };
            Some(format!("This server runs SCIENCE! {LoaderVersion}. Install SCIENCE! to join: {Download}.{Mods}"))
        }
        Some(Text) => {
            let ClientVersion = option(Options, "SciVer").unwrap_or_default();
            let Rows = compare(&Server, &decodeList(&Text));
            let SameVersion = ClientVersion == LoaderVersion;
            if Rows.is_empty() && SameVersion {
                return None;
            }
            let mut Message = if SameVersion {
                String::from("Your SCIENCE! mods do not match this server's.")
            } else {
                format!("This server runs SCIENCE! {LoaderVersion}; you have {}. Join with the same SCIENCE! version.", if ClientVersion.is_empty() { "an older version" } else { &ClientVersion })
            };
            for Row in &Rows {
                Message.push('\n');
                Message.push_str(&rowText(Row));
            }
            Message.push('\n');
            Message.push_str(Marker);
            Message.push_str(LoaderVersion);
            Message.push('|');
            Message.push_str(&encodeList(&Server));
            Some(Message)
        }
    }
}

pub unsafe extern "system" fn loginOptions(This: usize, Out: *mut FString) -> *mut FString {
    let Original: unsafe extern "system" fn(usize, *mut FString) -> *mut FString = unsafe { std::mem::transmute(OptionsTrampoline.load(Ordering::Acquire)) };
    let Result = unsafe { Original(This, Out) };
    let Existing = unsafe { readString(Result) };
    let Ours = format!("SciVer={LoaderVersion}?SciMods={}", encodeList(&bothMods()));
    let Combined = if Existing.is_empty() { Ours } else { format!("{Existing}?{Ours}") };
    unsafe { replaceString(Result, &Combined) };
    writeDebug("join: sent the mod list with the login");
    Result
}

pub unsafe extern "system" fn approveLogin(This: usize, Out: *mut FString, Options: *const FString, UniqueId: usize) -> *mut FString {
    let Original: unsafe extern "system" fn(usize, *mut FString, *const FString, usize) -> *mut FString = unsafe { std::mem::transmute(ApproveTrampoline.load(Ordering::Acquire)) };
    let Result = unsafe { Original(This, Out, Options, UniqueId) };
    if unsafe { readString(Result) }.is_empty()
        && let Some(Reason) = joinProblem(&unsafe { readString(Options) })
    {
        writeLog(&format!("refused a player: {}", Reason.lines().next().unwrap_or_default()));
        unsafe { replaceString(Result, &Reason) };
    }
    Result
}

fn takeRejection(Text: &str) -> Option<String> {
    let (At, ServerVersion, List) = match Text.find(Marker) {
        Some(At) => {
            let Rest = &Text[At + Marker.len()..];
            let (Version, List) = Rest.split_once('|').unwrap_or((Rest, ""));
            (At, Version.to_string(), List.to_string())
        }
        None => {
            let At = Text.find(OldMarker)?;
            (At, String::new(), Text[At + OldMarker.len()..].to_string())
        }
    };
    let Human = Text[..At].trim_end().to_string();
    let Server = decodeList(&List);
    let mut Rows = compare(&Server, &bothMods());
    let SameVersion = ServerVersion == LoaderVersion;
    if !SameVersion {
        let Theirs = if ServerVersion.is_empty() { "an older version".to_string() } else { ServerVersion.clone() };
        Rows.insert(0, RejectRow { Kind: RowKind::Version, Name: "SCIENCE!".to_string(), Detail: format!("you have {LoaderVersion}, the server has {Theirs}") });
    }
    if let Ok(mut Last) = LastRejection.lock() {
        if Last.as_ref().map(|(Seen, When)| Seen == Text && When.elapsed() < Duration::from_secs(5)).unwrap_or(false) {
            return Some(Human);
        }
        *Last = Some((Text.to_string(), Instant::now()));
    }
    writeWarn(&format!("the server refused the join: {} mod difference(s)", Rows.len()));
    if let Some(Run) = Handler.get() {
        let Summary = if SameVersion { "Your SCIENCE! mods do not match this server's." } else { "This server runs a different version of SCIENCE!. Both sides need the same version." };
        Run(Rejection { Title: "Can't join this server".to_string(), Summary: Summary.to_string(), Rows });
    }
    Some(Human)
}

pub unsafe extern "system" fn networkFailure(This: usize, World: usize, Driver: usize, Kind: u32, Error: *const FString) {
    let Original: unsafe extern "system" fn(usize, usize, usize, u32, *const FString) = unsafe { std::mem::transmute(NetworkTrampoline.load(Ordering::Acquire)) };
    match takeRejection(&unsafe { readString(Error) }) {
        Some(Human) => {
            let Replacement = WideText::new(&Human);
            unsafe { Original(This, World, Driver, Kind, Replacement.string()) }
        }
        None => unsafe { Original(This, World, Driver, Kind, Error) },
    }
}

pub unsafe extern "system" fn travelFailure(This: usize, World: usize, Kind: u32, Error: *const FString) {
    let Original: unsafe extern "system" fn(usize, usize, u32, *const FString) = unsafe { std::mem::transmute(TravelTrampoline.load(Ordering::Acquire)) };
    match takeRejection(&unsafe { readString(Error) }) {
        Some(Human) => {
            let Replacement = WideText::new(&Human);
            unsafe { Original(This, World, Kind, Replacement.string()) }
        }
        None => unsafe { Original(This, World, Kind, Error) },
    }
}

pub fn sendWelcome(Connection: usize) {
    queueNetwork(Connection, format!("SCI1|W|{LoaderVersion}|{}", encodeList(&bothMods())));
}

pub fn welcomed(Connection: usize, Rest: &str) {
    let (ServerVersion, List) = Rest.split_once('|').unwrap_or((Rest, ""));
    let Server = decodeList(List);
    writeLog(&format!("joined a SCIENCE! server (v{ServerVersion}, {} shared mod(s))", Server.len()));
    if let Ok(mut Slot) = ServerMods.lock() {
        *Slot = Some(Server);
    }
    if let Ok(mut Slot) = Session.lock() {
        *Slot = Some(Joining { Connection, Since: Instant::now(), Welcomed: true, Reported: false });
    }
    queueNetwork(Connection, format!("SCI1|H|{LoaderVersion}|{}", encodeList(&bothMods())));
    crate::events::connected();
}

pub fn hello(Connection: usize, Rest: &str) {
    let (ClientVersion, List) = Rest.split_once('|').unwrap_or((Rest, ""));
    let Mods: Vec<(String, String)> = decodeList(List).into_iter().map(|Entry| (Entry.Identity, Entry.Version)).collect();
    writeDebug(&format!("a player runs SCIENCE! v{ClientVersion} with {} shared mod(s)", Mods.len()));
    crate::clients::markScience(Connection, Mods);
}

pub fn serverMods() -> Option<Vec<LocalMod>> {
    ServerMods.lock().ok().and_then(|Slot| Slot.clone())
}

pub fn tick() {
    let World = currentWorld();
    if netModeOf(World) as u32 != ModeClient {
        if let Ok(mut Slot) = Session.lock() {
            *Slot = None;
        }
        return;
    }
    let Connection = serverConnection(World);
    if Connection == 0 {
        return;
    }
    let Report = {
        let Ok(mut Slot) = Session.lock() else { return };
        let Current = Slot.get_or_insert_with(|| Joining { Connection, Since: Instant::now(), Welcomed: false, Reported: false });
        if Current.Connection != Connection {
            *Current = Joining { Connection, Since: Instant::now(), Welcomed: false, Reported: false };
            if let Ok(mut Mods) = ServerMods.lock() {
                *Mods = None;
            }
        }
        let Late = !Current.Welcomed && !Current.Reported && Current.Since.elapsed() > WelcomeWait;
        if Late {
            Current.Reported = true;
        }
        Late
    };
    if !Report {
        return;
    }
    let Needed = bothMods();
    if Needed.is_empty() {
        writeDebug("this server does not run SCIENCE!; no shared mods are installed, so that is fine");
        crate::events::connected();
        return;
    }
    writeWarn("this server does not run SCIENCE!, but shared mods are installed: leaving");
    if let Some(Run) = Handler.get() {
        Run(Rejection {
            Title: "This server does not run SCIENCE!".to_string(),
            Summary: "These mods must run on the server too. Turn them off in SCIENCE/LoadOrder.ini to play here.".to_string(),
            Rows: Needed.iter().map(|Entry| RejectRow { Kind: RowKind::Extra, Name: Entry.Name.clone(), Detail: format!("{} {}: needs the server", Entry.Identity, Entry.Version) }).collect(),
        });
    }
    consoleCommand(World, "disconnect");
}
