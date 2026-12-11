use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use science::abi::{self, Api, CallHandle, Handler, ModHandle, ModInfo, PropertyInfo, Text, Trigger};
use science::{Key, Side};
use science_datatype::{EventCall, PatchMode, patchEvent, unpatchEventsWhere};
use science_key::{ActionCall, Chord, KeyCall, KeyState, addKeybind, isDown, patchKey, unpatchKeysWhere};
use science_loadscreen::{Line, Mark};
use science_log::{Level, alert, debug as writeDebug, info as writeLog, warn as writeWarn, withSource, write};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(Name: *const u16, File: *mut c_void, Flags: u32) -> *mut c_void;
    fn GetProcAddress(Library: *mut c_void, Name: *const u8) -> *mut c_void;
    fn FreeLibrary(Library: *mut c_void) -> i32;
    fn GetLastError() -> u32;
    fn FormatMessageW(Flags: u32, Source: *const c_void, Code: u32, Language: u32, Buffer: *mut u16, Size: u32, Arguments: *mut c_void) -> u32;
}

const AlteredSearchPath: u32 = 0x8;
const FromSystem: u32 = 0x1000;
const IgnoreInserts: u32 = 0x200;
const FailTitle: &str = "Mod failed to load";

#[derive(Clone, Default)]
pub struct ModRecord {
    pub Identity: String,
    pub Name: String,
    pub Version: String,
    pub Side: Option<Side>,
    pub File: PathBuf,
    pub Loaded: bool,
    pub Problem: Option<String>,
    pub Skipped: Option<String>,
    pub Sdk: String,
}

static Records: RwLock<Vec<ModRecord>> = RwLock::new(Vec::new());
static FailReasons: RwLock<Vec<(ModHandle, String)>> = RwLock::new(Vec::new());

pub fn records() -> Vec<ModRecord> {
    Records.read().map(|List| List.clone()).unwrap_or_default()
}

pub fn summary() -> (usize, usize) {
    let List = records();
    (List.iter().filter(|Record| Record.Loaded).count(), List.iter().filter(|Record| Record.Problem.is_some()).count())
}

fn wide(Text: &str) -> Vec<u16> {
    Text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn windowsMessage(Code: u32) -> String {
    let mut Buffer = [0u16; 512];
    let Length = unsafe { FormatMessageW(FromSystem | IgnoreInserts, std::ptr::null(), Code, 0, Buffer.as_mut_ptr(), Buffer.len() as u32, std::ptr::null_mut()) } as usize;
    let Text = String::from_utf16_lossy(&Buffer[..Length.min(Buffer.len())]).trim().to_string();
    if Text.is_empty() { format!("error {Code}") } else { format!("{Text} (error {Code})") }
}

fn modFiles(Folder: &Path) -> Vec<PathBuf> {
    let mut Found = Vec::new();
    let Ok(Entries) = std::fs::read_dir(Folder) else { return Found };
    for Entry in Entries.flatten() {
        let EntryPath = Entry.path();
        if EntryPath.is_dir() {
            if let Some(FolderName) = EntryPath.file_name() {
                let Inner = EntryPath.join(format!("{}.dll", FolderName.to_string_lossy()));
                if Inner.is_file() {
                    Found.push(Inner);
                }
            }
        } else if EntryPath.extension().map(|Extension| Extension.eq_ignore_ascii_case("dll")).unwrap_or(false) {
            Found.push(EntryPath);
        }
    }
    Found.sort();
    Found
}

fn validIdentity(Identity: &str) -> bool {
    !Identity.is_empty()
        && Identity.len() <= 64
        && Identity.chars().all(|Letter| Letter.is_ascii_lowercase() || Letter.is_ascii_digit() || matches!(Letter, '.' | '_' | '-'))
}

fn runsOn(Declared: Side, Running: Side) -> bool {
    Declared == Side::Both || Declared == Running || (Declared == Side::Server && Running == Side::Client)
}

fn record(Entry: ModRecord) -> ModHandle {
    let Ok(mut List) = Records.write() else { return usize::MAX };
    List.push(Entry);
    List.len() - 1
}

fn failed(Label: &str, File: &Path, Reason: String) {
    record(ModRecord {
        Identity: Label.to_string(),
        Name: Label.to_string(),
        Version: String::new(),
        Side: None,
        File: File.to_path_buf(),
        Loaded: false,
        Problem: Some(Reason.clone()),
        Skipped: None,
        ..Default::default()
    });
    alert(Label, FailTitle, &Reason);
}

struct Candidate {
    Library: usize,
    File: PathBuf,
    Identity: String,
    Name: String,
    Version: String,
    Declared: Side,
    Start: usize,
    Register: usize,
    Sdk: String,
    Needs: Vec<Need>,
}

struct Ready {
    Entry: Candidate,
    Handle: ModHandle,
    Failed: bool,
}

static Pending: Mutex<Vec<Ready>> = Mutex::new(Vec::new());

#[derive(Clone)]
struct Need {
    Identity: String,
    Compare: String,
    Wanted: String,
    Optional: bool,
}

fn parseNeed(Spec: &str, Optional: bool) -> Option<Need> {
    let Trimmed = Spec.trim();
    let Split = Trimmed.find(|Letter: char| Letter.is_whitespace() || "<>=^".contains(Letter));
    let (Identity, Rest) = match Split {
        Some(Index) => (Trimmed[..Index].trim(), Trimmed[Index..].trim()),
        None => (Trimmed, ""),
    };
    if Identity.is_empty() {
        return None;
    }
    let Operator: String = Rest.chars().take_while(|Letter| "<>=^".contains(*Letter)).collect();
    let Wanted = Rest[Operator.len()..].trim().to_string();
    let Compare = if Operator.is_empty() && !Wanted.is_empty() { "=".to_string() } else { Operator };
    Some(Need { Identity: Identity.to_string(), Compare, Wanted, Optional })
}

fn versionParts(Text: &str) -> Vec<u64> {
    Text.split(['.', '-', '+']).take(3).map(|Part| Part.trim().parse::<u64>().unwrap_or(0)).collect::<Vec<_>>()
}

fn versionOrder(Left: &str, Right: &str) -> std::cmp::Ordering {
    let (mut Have, mut Want) = (versionParts(Left), versionParts(Right));
    Have.resize(3, 0);
    Want.resize(3, 0);
    Have.cmp(&Want)
}

fn satisfies(Have: &str, Wanted: &Need) -> bool {
    use std::cmp::Ordering::{Equal, Greater, Less};
    if Wanted.Wanted.is_empty() {
        return true;
    }
    let Order = versionOrder(Have, &Wanted.Wanted);
    match Wanted.Compare.as_str() {
        ">=" => Order != Less,
        ">" => Order == Greater,
        "<=" => Order != Greater,
        "<" => Order == Less,
        "^" => Order != Less && versionParts(Have).first() == versionParts(&Wanted.Wanted).first(),
        _ => Order == Equal,
    }
}

fn describeNeed(Wanted: &Need) -> String {
    if Wanted.Wanted.is_empty() { Wanted.Identity.clone() } else { format!("{} {} {}", Wanted.Identity, Wanted.Compare, Wanted.Wanted) }
}

fn inspect(File: &Path, Running: Side) -> Option<Candidate> {
    let Label = File.file_stem().map(|Stem| Stem.to_string_lossy().into_owned()).unwrap_or_else(|| "mod".to_string());
    let WidePath = wide(&File.to_string_lossy());
    let Library = unsafe { LoadLibraryExW(WidePath.as_ptr(), std::ptr::null_mut(), AlteredSearchPath) };
    if Library.is_null() {
        let Code = unsafe { GetLastError() };
        failed(&Label, File, format!("Windows could not load {}: {}", File.display(), windowsMessage(Code)));
        return None;
    }
    let InfoAddress = unsafe { GetProcAddress(Library, c"scienceModInfo".as_ptr() as *const u8) };
    let StartAddress = unsafe { GetProcAddress(Library, c"scienceModStart".as_ptr() as *const u8) };
    let DependsAddress = unsafe { GetProcAddress(Library, c"scienceModDepends".as_ptr() as *const u8) };
    let RegisterAddress = unsafe { GetProcAddress(Library, c"scienceModRegister".as_ptr() as *const u8) };
    let SdkAddress = unsafe { GetProcAddress(Library, c"scienceModSdk".as_ptr() as *const u8) };
    if InfoAddress.is_null() || StartAddress.is_null() {
        unsafe { FreeLibrary(Library) };
        failed(&Label, File, "not a SCIENCE! mod: it has no scienceModInfo/scienceModStart exports (declare it with science::scienceMod!)".to_string());
        return None;
    }
    let Info: ModInfo = unsafe {
        let Call: unsafe extern "C" fn() -> ModInfo = std::mem::transmute(InfoAddress);
        Call()
    };
    if Info.Abi < abi::MinimumAbi || Info.Abi > abi::AbiVersion {
        unsafe { FreeLibrary(Library) };
        failed(&Label, File, format!("built for mod ABI v{}, this SCIENCE! supports v{} to v{}; rebuild it against science {}", Info.Abi, abi::MinimumAbi, abi::AbiVersion, crate::Version));
        return None;
    }
    let (Identity, Name, Version) = unsafe { (Info.Identity.read(), Info.Name.read(), Info.Version.read()) };
    if !validIdentity(&Identity) {
        unsafe { FreeLibrary(Library) };
        failed(&Label, File, format!("mod identity \"{Identity}\" is invalid: use 1-64 lowercase letters, digits, '.', '_' or '-' (for example author.modname)"));
        return None;
    }
    let Some(Declared) = Side::fromCode(Info.Side) else {
        unsafe { FreeLibrary(Library) };
        failed(&Identity, File, format!("unknown side code {}", Info.Side));
        return None;
    };
    let mut Needs = Vec::new();
    if !DependsAddress.is_null() {
        unsafe {
            let Call: unsafe extern "C" fn(*mut usize) -> *const abi::Dependency = std::mem::transmute(DependsAddress);
            let mut Count = 0usize;
            let List = Call(&mut Count);
            for Index in 0..Count.min(256) {
                if List.is_null() {
                    break;
                }
                let Entry = *List.add(Index);
                match parseNeed(&Entry.Spec.read(), Entry.Optional) {
                    Some(Parsed) => Needs.push(Parsed),
                    None => writeWarn(&format!("{Identity}: ignored an empty dependency")),
                }
            }
        }
    }
    if !runsOn(Declared, Running) {
        unsafe { FreeLibrary(Library) };
        let Why = format!("{} mod, this is the {}", Declared.name(), Running.name());
        writeDebug(&format!("skipped {Identity} {Version}: {Why}"));
        record(ModRecord { Identity, Name, Version, Side: Some(Declared), File: File.to_path_buf(), Loaded: false, Problem: None, Skipped: Some(Why), ..Default::default() });
        return None;
    }
    let Sdk = if SdkAddress.is_null() {
        String::new()
    } else {
        unsafe {
            let Call: unsafe extern "C" fn() -> Text = std::mem::transmute(SdkAddress);
            Call().read()
        }
    };
    if Sdk != crate::Version {
        let Built = if Sdk.is_empty() { "an older SCIENCE!".to_string() } else { format!("SCIENCE! {Sdk}") };
        if versionOrder(&Sdk, crate::Version) == std::cmp::Ordering::Greater {
            writeWarn(&format!("{Identity} was built for {Built}, newer than this SCIENCE! {}; update SCIENCE! if it misbehaves", crate::Version));
        } else {
            writeWarn(&format!("{Identity} was built for {Built}; it loads on SCIENCE! {}, but changes since then may break it", crate::Version));
        }
    }
    Some(Candidate { Library: Library as usize, File: File.to_path_buf(), Identity, Name, Version, Declared, Start: StartAddress as usize, Register: RegisterAddress as usize, Sdk, Needs })
}

fn rejected(Entry: &Candidate, Reason: String) {
    record(ModRecord {
        Identity: Entry.Identity.clone(),
        Name: Entry.Name.clone(),
        Version: Entry.Version.clone(),
        Side: Some(Entry.Declared),
        File: Entry.File.clone(),
        Loaded: false,
        Problem: Some(Reason.clone()),
        Skipped: None,
        ..Default::default()
    });
    alert(&Entry.Identity, FailTitle, &Reason);
}

fn readLoadOrder(PathFound: &Path) -> Vec<(String, bool)> {
    std::fs::read_to_string(PathFound)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|Line| !Line.is_empty() && !Line.starts_with(';') && !Line.starts_with('['))
        .map(|Line| match Line.split_once('=') {
            Some((Identity, State)) => (Identity.trim().to_string(), !State.trim().eq_ignore_ascii_case("off")),
            None => (Line.to_string(), true),
        })
        .collect()
}

fn writeLoadOrder(PathFound: &Path, Entries: &[(String, bool)]) {
    let mut Text = String::from(crate::firstrun::LoadOrderHeader);
    for (Identity, On) in Entries {
        Text.push_str(&format!("{Identity}={}\n", if *On { "on" } else { "off" }));
    }
    let _ = std::fs::write(PathFound, Text);
}

pub fn discover(ScienceDir: &Path, Running: Side) -> usize {
    let Folder = ScienceDir.join("Mods");
    let _ = std::fs::create_dir_all(&Folder);
    let Files = modFiles(&Folder);
    writeDebug(&format!("{} mod file(s) in {}", Files.len(), Folder.display()));
    let OrderPath = ScienceDir.join("LoadOrder.ini");
    let mut Order = readLoadOrder(&OrderPath);
    let mut Candidates: Vec<Candidate> = Vec::new();
    for File in &Files {
        let Some(Found) = inspect(File, Running) else { continue };
        if let Some(Other) = Candidates.iter().find(|Existing| Existing.Identity == Found.Identity) {
            let Reason = format!("another mod already uses this identity ({})", Other.File.display());
            rejected(&Found, Reason);
            continue;
        }
        Candidates.push(Found);
    }
    let mut Discovered: Vec<String> = Candidates.iter().map(|Entry| Entry.Identity.clone()).chain(records().into_iter().filter(|Entry| Entry.Skipped.is_some()).map(|Entry| Entry.Identity)).collect();
    Discovered.sort();
    let mut Added = false;
    for Identity in Discovered {
        if !Order.iter().any(|(Known, _)| *Known == Identity) {
            Order.push((Identity, true));
            Added = true;
        }
    }
    if Added || !OrderPath.exists() {
        writeLoadOrder(&OrderPath, &Order);
    }
    let priority = |Identity: &str| Order.iter().position(|(Known, _)| Known == Identity).unwrap_or(usize::MAX);
    Candidates.sort_by_key(|Entry| priority(&Entry.Identity));
    let (Enabled, Disabled): (Vec<Candidate>, Vec<Candidate>) = Candidates.into_iter().partition(|Entry| Order.iter().find(|(Known, _)| *Known == Entry.Identity).map(|(_, On)| *On).unwrap_or(true));
    for Entry in Disabled {
        unsafe { FreeLibrary(Entry.Library as *mut c_void) };
        writeDebug(&format!("skipped {}: off in LoadOrder.ini", Entry.Identity));
        record(ModRecord { Identity: Entry.Identity, Name: Entry.Name, Version: Entry.Version, Side: Some(Entry.Declared), File: Entry.File, Loaded: false, Problem: None, Skipped: Some("off in LoadOrder.ini".to_string()), ..Default::default() });
    }
    let Candidates = Enabled;
    let Skipped: Vec<ModRecord> = records().into_iter().filter(|Entry| Entry.Skipped.is_some()).collect();
    let mut Order: Vec<usize> = Vec::new();
    let mut Placed = vec![false; Candidates.len()];
    let mut Dropped = vec![false; Candidates.len()];
    let mut Progress = true;
    while Progress {
        Progress = false;
        for Index in 0..Candidates.len() {
            if Placed[Index] || Dropped[Index] {
                continue;
            }
            let Entry = &Candidates[Index];
            let mut Problem: Option<String> = None;
            let mut Waiting = false;
            for Wanted in &Entry.Needs {
                match Candidates.iter().position(|Other| Other.Identity == Wanted.Identity) {
                    Some(Other) if Dropped[Other] => {
                        if !Wanted.Optional {
                            Problem = Some(format!("needs {}, which failed to load", describeNeed(Wanted)));
                        }
                    }
                    Some(Other) if !satisfies(&Candidates[Other].Version, Wanted) => {
                        if !Wanted.Optional {
                            Problem = Some(format!("needs {}, but version {} is installed", describeNeed(Wanted), Candidates[Other].Version));
                        }
                    }
                    Some(Other) if !Placed[Other] => Waiting = true,
                    Some(_) => {}
                    None => {
                        if Wanted.Optional {
                            continue;
                        }
                        Problem = Some(match Skipped.iter().find(|Entry| Entry.Identity == Wanted.Identity) {
                            Some(Other) if Other.Skipped.as_deref() == Some("off in LoadOrder.ini") => format!("needs {}, which is off in LoadOrder.ini", describeNeed(Wanted)),
                            Some(Other) => format!("needs {}, which does not run on the {} ({})", describeNeed(Wanted), Running.name(), Other.Skipped.clone().unwrap_or_default()),
                            None => format!("needs {}, which is not installed", describeNeed(Wanted)),
                        });
                    }
                }
                if Problem.is_some() {
                    break;
                }
            }
            if let Some(Reason) = Problem {
                Dropped[Index] = true;
                Progress = true;
                rejected(&Candidates[Index], Reason);
            } else if !Waiting {
                Placed[Index] = true;
                Order.push(Index);
                Progress = true;
            }
        }
    }
    for Index in 0..Candidates.len() {
        if !Placed[Index] && !Dropped[Index] {
            let Waiting: Vec<String> = Candidates[Index].Needs.iter().filter(|Wanted| Candidates.iter().position(|Other| Other.Identity == Wanted.Identity).map(|Other| !Placed[Other]).unwrap_or(false)).map(|Wanted| Wanted.Identity.clone()).collect();
            rejected(&Candidates[Index], format!("dependency cycle with {}", Waiting.join(", ")));
        }
    }
    let mut Slots: Vec<Option<Candidate>> = Candidates.into_iter().map(Some).collect();
    let mut Queue = Vec::new();
    for Index in Order {
        let Some(Entry) = Slots[Index].take() else { continue };
        let Handle = record(ModRecord {
            Identity: Entry.Identity.clone(),
            Name: Entry.Name.clone(),
            Version: Entry.Version.clone(),
            Side: Some(Entry.Declared),
            File: Entry.File.clone(),
            Loaded: false,
            Problem: None,
            Skipped: None,
            Sdk: Entry.Sdk.clone(),
        });
        Queue.push(Ready { Entry, Handle, Failed: false });
    }
    let Count = Queue.len();
    if let Ok(mut Slot) = Pending.lock() {
        *Slot = Queue;
    }
    crate::loader::showMods(records().iter().map(screenLine).collect());
    Count
}

fn screenLine(Entry: &ModRecord) -> Line {
    let Name = if Entry.Name.is_empty() { Entry.Identity.clone() } else { Entry.Name.clone() };
    match (&Entry.Problem, &Entry.Skipped) {
        (Some(Problem), _) => Line::new(&Name, Problem, Mark::Failed),
        (None, Some(Why)) => Line::new(&Name, Why, Mark::Skipped),
        _ if !Entry.Sdk.is_empty() && Entry.Sdk != crate::Version => Line::new(&Name, &format!("{} · for SCIENCE! {}", Entry.Version, Entry.Sdk), Mark::Waiting),
        _ if Entry.Sdk.is_empty() => Line::new(&Name, &format!("{} · older SCIENCE!", Entry.Version), Mark::Waiting),
        _ => Line::new(&Name, &Entry.Version, Mark::Waiting),
    }
}

fn brokenNeed(Entry: &Candidate, Broken: &[String]) -> Option<String> {
    Entry.Needs.iter().find(|Wanted| !Wanted.Optional && Broken.contains(&Wanted.Identity)).map(describeNeed)
}

pub fn registerAll() {
    let Ok(mut Queue) = Pending.lock() else { return };
    let Total = Queue.len();
    let mut Broken: Vec<String> = Vec::new();
    for (Index, Item) in Queue.iter_mut().enumerate() {
        crate::loader::registering(Index, Total, Item.Handle, &Item.Entry.Name);
        if let Some(Need) = brokenNeed(&Item.Entry, &Broken) {
            Broken.push(Item.Entry.Identity.clone());
            failMod(Item, format!("needs {Need}, which failed to load"));
            continue;
        }
        crate::loader::modState(Item.Handle, Mark::Running, "registering");
        if registerOne(Item) {
            crate::loader::modState(Item.Handle, Mark::Done, &Item.Entry.Version);
        } else {
            Broken.push(Item.Entry.Identity.clone());
        }
    }
    crate::loader::registering(Total, Total, usize::MAX, "");
    crate::loader::registered();
    let Ready = Queue.iter().filter(|Item| !Item.Failed).count();
    writeDebug(&format!("{Ready} of {Total} mod(s) registered"));
}

fn registerOne(Item: &mut Ready) -> bool {
    let Identity = Item.Entry.Identity.clone();
    if let Some((_, Size)) = unsafe { crate::peHeader(Item.Entry.Library) } {
        science_log::registerCode(&Identity, Item.Entry.Library, Size as usize);
    }
    let BundleFile = Item.Entry.File.with_extension("sciasset");
    if BundleFile.exists() {
        match science_ui::registerBundle(&Identity, &BundleFile) {
            Ok(Count) => writeDebug(&format!("{Identity}: {Count} compiled asset(s) in {}", BundleFile.display())),
            Err(Problem) => writeWarn(&format!("{Identity}: {Problem}")),
        }
        compileShaders(Item.Handle, &Identity);
    }
    if Item.Entry.Register == 0 {
        return true;
    }
    let (Handle, Address) = (Item.Handle, Item.Entry.Register);
    let Registered = withSource(&Identity, || unsafe {
        let Register: unsafe extern "C" fn(*const Api, ModHandle) -> bool = std::mem::transmute(Address);
        Register(&ApiTable, Handle)
    });
    if Registered {
        writeDebug(&format!("registered {Identity}"));
        return true;
    }
    let Reason = takeFailReason(Handle).unwrap_or_else(|| "its register function returned false".to_string());
    failMod(Item, Reason);
    false
}

pub fn mountContent() {
    let Ok(Queue) = Pending.lock() else { return };
    for (Index, Item) in Queue.iter().enumerate().filter(|(_, Item)| !Item.Failed) {
        let Some(Folder) = Item.Entry.File.parent() else { continue };
        let Stem = Item.Entry.File.file_stem().map(|Stem| Stem.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let InOwnFolder = Folder.file_name().map(|Name| Name.to_string_lossy().to_ascii_lowercase() == Stem).unwrap_or(false);
        if InOwnFolder {
            science_assets::mount(&Item.Entry.Identity, &Folder.join("content"), 1000 + Index as u32);
        }
    }
}

pub fn startAll() {
    let Ok(mut Queue) = Pending.lock() else { return };
    let mut Broken: Vec<String> = Queue.iter().filter(|Item| Item.Failed).map(|Item| Item.Entry.Identity.clone()).collect();
    for Item in Queue.iter_mut().filter(|Item| !Item.Failed) {
        if let Some(Need) = brokenNeed(&Item.Entry, &Broken) {
            Broken.push(Item.Entry.Identity.clone());
            failMod(Item, format!("needs {Need}, which failed to start"));
            continue;
        }
        if !startOne(Item) {
            Broken.push(Item.Entry.Identity.clone());
        }
    }
    drop(Queue);
    shareModList();
    crate::worlds::afterModsStarted();
    let (Loaded, FailedCount) = summary();
    writeLog(&format!("mods: {Loaded} loaded, {FailedCount} failed"));
    crate::lifecycle::ready();
}

fn startOne(Item: &mut Ready) -> bool {
    let Identity = Item.Entry.Identity.clone();
    let (Handle, Address) = (Item.Handle, Item.Entry.Start);
    let Started = withSource(&Identity, || unsafe {
        let Start: unsafe extern "C" fn(*const Api, ModHandle) -> bool = std::mem::transmute(Address);
        Start(&ApiTable, Handle)
    });
    if Started {
        update(Handle, |Record| Record.Loaded = true);
        writeLog(&format!("loaded {Identity} {} ({}, {} side)", Item.Entry.Version, Item.Entry.Name, Item.Entry.Declared.name()));
        return true;
    }
    let Reason = takeFailReason(Handle).unwrap_or_else(|| "its start function returned false".to_string());
    failMod(Item, Reason);
    false
}

fn compileShaders(Handle: ModHandle, Identity: &str) {
    let Shaders = science_ui::bundleShaders(Identity);
    if Shaders.is_empty() || crate::runningSide() == Side::Server {
        return;
    }
    let Total = Shaders.len();
    let mut Ready = 0;
    for (Index, (Path, Source)) in Shaders.into_iter().enumerate() {
        crate::loader::modWork(Handle, Some(format!("compiling {Path}")), Some(Index as f32 / Total as f32));
        match science_shader::register(&science_ui::shaderKey(Identity, &Path), &Source) {
            Ok(_) => Ready += 1,
            Err(Problem) => write(Identity, Level::Error, &format!("shader {Path} did not compile:\n{Problem}")),
        }
    }
    writeDebug(&format!("{Identity}: {Ready} of {Total} shader(s) compiled"));
}

fn shareModList() {
    let Loaded: Vec<science_server::LocalMod> = records()
        .into_iter()
        .filter(|Entry| Entry.Loaded)
        .map(|Entry| science_server::LocalMod { Both: Entry.Side == Some(Side::Both), Identity: Entry.Identity, Name: Entry.Name, Version: Entry.Version })
        .collect();
    writeDebug(&format!("{} mod(s) must match between server and client", Loaded.iter().filter(|Entry| Entry.Both).count()));
    science_server::setLocalMods(Loaded);
    science_server::setAllowWithoutScience(crate::settings::enabled("AllowPlayersWithoutScience"));
}

fn failMod(Item: &mut Ready, Reason: String) {
    Item.Failed = true;
    let Identity = Item.Entry.Identity.clone();
    crate::lifecycle::removeOwner(&Identity);
    let Removed = unpatchEventsWhere(|Existing| Existing.Source == Identity) + unpatchKeysWhere(|Existing| Existing.Source == Identity);
    if Removed > 0 {
        writeWarn(&format!("removed {Removed} patch(es) left by {Identity}"));
    }
    if let Ok(mut Published) = Interfaces.write() {
        Published.retain(|Entry| Entry.Owner != Identity);
    }
    science_ui::removeOwner(&Identity);
    science_server::removeOwner(&Identity);
    crate::worlds::removeOwner(&Identity);
    science_shader::removeOwner(&format!("mod:{Identity}:"));
    science_assets::removeOwner(&Identity);
    if let Ok(mut List) = TableRuns.lock() {
        List.retain(|Item| Item.Owner != Identity);
    }
    let Restored = science_engine::removeTableOwner(&Identity);
    if Restored > 0 {
        writeWarn(&format!("undid {Restored} table change(s) made by {Identity}"));
    }
    update(Item.Handle, |Record| Record.Problem = Some(Reason.clone()));
    crate::loader::modState(Item.Handle, Mark::Failed, &Reason);
    alert(&Identity, FailTitle, &Reason);
}

struct PublishedInterface {
    Owner: String,
    Name: String,
    Version: u32,
    Table: usize,
}

static Interfaces: RwLock<Vec<PublishedInterface>> = RwLock::new(Vec::new());

fn update(Handle: ModHandle, Change: impl FnOnce(&mut ModRecord)) {
    if let Ok(mut List) = Records.write()
        && let Some(Entry) = List.get_mut(Handle)
    {
        Change(Entry);
    }
}

fn takeFailReason(Handle: ModHandle) -> Option<String> {
    let Ok(mut List) = FailReasons.write() else { return None };
    let Index = List.iter().rposition(|(Owner, _)| *Owner == Handle)?;
    Some(List.remove(Index).1)
}

pub const CoreHandle: ModHandle = usize::MAX;

fn displayNameOf(Handle: ModHandle) -> String {
    if Handle == CoreHandle {
        return science_log::CoreSource.to_string();
    }
    Records.read().ok().and_then(|List| List.get(Handle).map(|Entry| if Entry.Name.is_empty() { Entry.Identity.clone() } else { Entry.Name.clone() })).unwrap_or_else(|| "Mods".to_string())
}

fn sourceOf(Handle: ModHandle) -> String {
    if Handle == CoreHandle {
        return science_log::CoreSource.to_string();
    }
    Records.read().ok().and_then(|List| List.get(Handle).map(|Entry| Entry.Identity.clone())).unwrap_or_else(|| "unknown-mod".to_string())
}

struct Opaque(*mut c_void);
unsafe impl Send for Opaque {}
unsafe impl Sync for Opaque {}

enum CallRef {
    Event(*mut EventCall),
    Key(*mut KeyCall),
}

fn stateCode(State: Option<KeyState>) -> u32 {
    match State {
        Some(KeyState::Pressed) => abi::StatePressed,
        Some(KeyState::Released) => abi::StateReleased,
        Some(KeyState::Repeat) => abi::StateRepeat,
        None => abi::StateNone,
    }
}

unsafe extern "C" fn apiLog(Mod: ModHandle, Code: u32, Message: Text) {
    let Chosen = match Code {
        abi::LevelWarn => Level::Warn,
        abi::LevelError => Level::Error,
        abi::LevelCrash => Level::Crash,
        abi::LevelDebug => Level::Debug,
        _ => Level::Info,
    };
    write(&sourceOf(Mod), Chosen, &unsafe { Message.read() });
}

unsafe extern "C" fn apiAlert(Mod: ModHandle, Title: Text, Detail: Text) {
    alert(&sourceOf(Mod), &unsafe { Title.read() }, &unsafe { Detail.read() });
}

unsafe extern "C" fn apiFail(Mod: ModHandle, Reason: Text) {
    if let Ok(mut List) = FailReasons.write() {
        List.push((Mod, unsafe { Reason.read() }));
    }
}

fn eventHandler(Run: Handler, Data: Arc<Opaque>) -> science_datatype::Handler<EventCall> {
    Arc::new(move |Call: &mut EventCall| {
        let mut Reference = CallRef::Event(Call as *mut EventCall);
        unsafe { Run(Data.0, &mut Reference as *mut CallRef as CallHandle) }
    })
}

fn keyHandler(Run: Handler, Data: Arc<Opaque>) -> science_datatype::Handler<KeyCall> {
    Arc::new(move |Call: &mut KeyCall| {
        let mut Reference = CallRef::Key(Call as *mut KeyCall);
        unsafe { Run(Data.0, &mut Reference as *mut CallRef as CallHandle) }
    })
}

unsafe extern "C" fn apiPatch(Mod: ModHandle, Kind: u32, Target: Text, Mode: u32, Run: Option<Handler>, UserData: *mut c_void) -> u64 {
    let Source = sourceOf(Mod);
    let Pattern = unsafe { Target.read() };
    if Pattern.is_empty() {
        return 0;
    }
    let Data = Arc::new(Opaque(UserData));
    match Kind {
        abi::KindEvent => {
            let Chosen = match (Mode, Run) {
                (abi::ModeRemove, _) => PatchMode::Remove,
                (abi::ModeExtend, Some(Run)) => PatchMode::Extend(eventHandler(Run, Data)),
                (abi::ModeOverride, Some(Run)) => PatchMode::Override(eventHandler(Run, Data)),
                _ => return 0,
            };
            patchEvent(&Source, &Pattern, Chosen)
        }
        abi::KindKey => {
            let Chosen = match (Mode, Run) {
                (abi::ModeRemove, _) => PatchMode::Remove,
                (abi::ModeExtend, Some(Run)) => PatchMode::Extend(keyHandler(Run, Data)),
                (abi::ModeOverride, Some(Run)) => PatchMode::Override(keyHandler(Run, Data)),
                _ => return 0,
            };
            patchKey(&Source, &Pattern, Chosen)
        }
        _ => 0,
    }
}

unsafe extern "C" fn apiUnpatch(Mod: ModHandle, Id: u64) -> bool {
    let Source = sourceOf(Mod);
    unpatchEventsWhere(|Existing| Existing.Id == Id && Existing.Source == Source) + unpatchKeysWhere(|Existing| Existing.Id == Id && Existing.Source == Source) > 0
}

unsafe extern "C" fn apiKeybind(Mod: ModHandle, Section: Text, Name: Text, Default: Text, Run: Trigger, UserData: *mut c_void) -> bool {
    if crate::runningSide() == Side::Server {
        return true;
    }
    let Source = sourceOf(Mod);
    let (Section, Name, Default) = unsafe { (Section.read(), Name.read(), Default.read()) };
    let Section = if Section.trim().is_empty() { displayNameOf(Mod) } else { Section.trim().to_string() };
    let Some(Chosen) = Chord::parse(&Default) else {
        writeWarn(&format!("{Source}: keybind {Name} has an unknown default \"{Default}\""));
        return false;
    };
    let Data = Arc::new(Opaque(UserData));
    addKeybind(&Source, &Name, &Section, Chosen, Arc::new(move || unsafe { Run(Data.0) }));
    true
}

unsafe extern "C" fn apiKeyDown(Wanted: Text) -> bool {
    Key::fromName(&unsafe { Wanted.read() }).map(isDown).unwrap_or(false)
}

unsafe extern "C" fn apiCallOriginal(Call: CallHandle) {
    if Call.is_null() {
        return;
    }
    match unsafe { &*(Call as *mut CallRef) } {
        CallRef::Event(Event) => unsafe { (**Event).callOriginal() },
        CallRef::Key(Pressed) => unsafe { (**Pressed).callOriginal() },
    }
}

unsafe extern "C" fn apiCallText(Call: CallHandle, Field: u32, Out: *mut u8, Capacity: usize) -> usize {
    if Call.is_null() {
        return 0;
    }
    let Value: String = match unsafe { &*(Call as *mut CallRef) } {
        CallRef::Event(Event) => {
            let Event = unsafe { &**Event };
            match Field {
                abi::FieldTarget => Event.Target.to_string(),
                abi::FieldObject => Event.objectName(),
                abi::FieldKey => Event.actionKeyName().unwrap_or_default(),
                abi::FieldAction => Event.actionName().unwrap_or_default(),
                abi::FieldSource => Event.source().to_string(),
                _ => String::new(),
            }
        }
        CallRef::Key(Pressed) => {
            let Pressed = unsafe { &**Pressed };
            match Field {
                abi::FieldTarget | abi::FieldKey => Pressed.Key.name().to_string(),
                abi::FieldSource => Pressed.source().to_string(),
                _ => String::new(),
            }
        }
    };
    if !Out.is_null() {
        let Count = Value.len().min(Capacity);
        unsafe { std::ptr::copy_nonoverlapping(Value.as_ptr(), Out, Count) };
    }
    Value.len()
}

unsafe extern "C" fn apiCallSetText(Call: CallHandle, Field: u32, Value: Text) -> bool {
    if Call.is_null() || Field != abi::FieldKey {
        return false;
    }
    let Some(Wanted) = Key::fromName(&unsafe { Value.read() }) else { return false };
    match unsafe { &*(Call as *mut CallRef) } {
        CallRef::Event(Event) => unsafe { (**Event).setActionKey(Wanted) },
        CallRef::Key(Pressed) => unsafe { (**Pressed).setKey(Wanted) },
    }
}

unsafe extern "C" fn apiCallParam(Call: CallHandle, Name: Text, Size: *mut usize) -> *mut u8 {
    if Call.is_null() {
        return std::ptr::null_mut();
    }
    match unsafe { &*(Call as *mut CallRef) } {
        CallRef::Event(Event) => match unsafe { (**Event).paramPointer(&Name.read()) } {
            Some((Pointer, Found)) => {
                if !Size.is_null() {
                    unsafe { *Size = Found.Size };
                }
                Pointer
            }
            None => std::ptr::null_mut(),
        },
        CallRef::Key(_) => std::ptr::null_mut(),
    }
}

unsafe extern "C" fn apiCallState(Call: CallHandle) -> u32 {
    if Call.is_null() {
        return abi::StateNone;
    }
    match unsafe { &*(Call as *mut CallRef) } {
        CallRef::Event(Event) => stateCode(unsafe { (**Event).actionState() }),
        CallRef::Key(Pressed) => stateCode(Some(unsafe { (**Pressed).State })),
    }
}

fn copyOut(Value: &str, Out: *mut u8, Capacity: usize) -> usize {
    if !Out.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(Value.as_ptr(), Out, Value.len().min(Capacity)) };
    }
    Value.len()
}

unsafe extern "C" fn apiSymbol(Name: Text) -> usize {
    let Requested = unsafe { Name.read() };
    match science_engine::lookupSymbol(&Requested) {
        Ok(Address) => Address,
        Err(Problem) => {
            writeWarn(&format!("symbol lookup: {Problem}"));
            0
        }
    }
}

unsafe extern "C" fn apiImageBase() -> usize {
    science_engine::imageBase()
}

unsafe extern "C" fn apiHookNative(Target: usize, Replacement: usize, Original: *mut usize) -> bool {
    if Original.is_null() || Target == 0 || Replacement == 0 {
        return false;
    }
    let Slot = unsafe { &*(Original as *const std::sync::atomic::AtomicUsize) };
    match unsafe { science_engine::installDetour(Target, Replacement, Slot) } {
        Ok(()) => {
            writeDebug(&format!("native hook installed at {}", science_log::moduleAt(Target)));
            true
        }
        Err(Problem) => {
            writeWarn(&format!("native hook: {Problem}"));
            false
        }
    }
}

unsafe extern "C" fn apiIsGameThread() -> bool {
    science_engine::isInGameThread()
}

unsafe extern "C" fn apiRunOnGameThread(Run: Trigger, UserData: *mut c_void) {
    let Data = Opaque(UserData);
    let Source = science_log::currentSource();
    science_engine::runOnGameThread(move || {
        let Kept = Data;
        withSource(&Source, || unsafe { Run(Kept.0) });
    });
}

unsafe extern "C" fn apiFindObject(Class: Text, Path: Text) -> usize {
    if crate::loader::tooEarly("finding objects") {
        return 0;
    }
    let (Class, Path) = unsafe { (Class.read(), Path.read()) };
    science_engine::findObject(science_engine::classByPath(&Class), Path.trim())
}

unsafe extern "C" fn apiLoadObject(Class: Text, Path: Text) -> usize {
    if crate::loader::tooEarly("loading objects") {
        return 0;
    }
    let (Class, Path) = unsafe { (Class.read(), Path.read()) };
    let ClassObject = science_engine::classByPath(&Class);
    let Found = science_engine::findObject(ClassObject, Path.trim());
    if Found != 0 {
        return Found;
    }
    let Loaded = science_engine::loadObject(ClassObject, Path.trim());
    if science_engine::isInGameThread() {
        flushTableSetups();
    }
    Loaded
}

fn live(Object: usize) -> bool {
    Object != 0 && (science_engine::address("GUObjectArray") == 0 || science_engine::objectIndex(Object).is_some())
}

unsafe extern "C" fn apiObjectText(Object: usize, What: u32, Out: *mut u8, Capacity: usize) -> usize {
    if !live(Object) {
        return 0;
    }
    let Value = match What {
        abi::ObjectName => unsafe { science_engine::nameOf(Object) },
        abi::ObjectClassName => unsafe { science_engine::nameOf(science_engine::classOf(Object)) },
        _ => String::new(),
    };
    copyOut(&Value, Out, Capacity)
}

unsafe extern "C" fn apiObjectLink(Object: usize, What: u32) -> usize {
    if !live(Object) {
        return 0;
    }
    match What {
        abi::ObjectLinkClass => unsafe { science_engine::classOf(Object) },
        abi::ObjectLinkOuter => unsafe { science_engine::outerOf(Object) },
        abi::ObjectLinkSuper => unsafe { science_engine::superOf(Object) },
        abi::ObjectLinkAlive => Object,
        _ => 0,
    }
}

unsafe extern "C" fn apiFieldList(Struct: usize, Out: *mut abi::FieldEntry, Capacity: usize) -> usize {
    if !live(Struct) {
        return 0;
    }
    let Fields = unsafe { science_engine::fieldsRaw(Struct) };
    if !Out.is_null() {
        for (Index, (Raw, Found)) in Fields.iter().take(Capacity).enumerate() {
            unsafe {
                *Out.add(Index) = abi::FieldEntry { Field: Raw.Field, Name: Raw.Name, Type: Raw.Type, Offset: Found.Offset, Size: Found.Size, Flags: Found.Flags, ArrayDim: Raw.ArrayDim, BitMask: Found.BitMask };
            }
        }
    }
    Fields.len()
}

unsafe extern "C" fn apiChildList(Struct: usize, Out: *mut usize, Capacity: usize) -> usize {
    if !live(Struct) {
        return 0;
    }
    let Children = unsafe { science_engine::childrenOf(Struct) };
    if !Out.is_null() {
        for (Index, Child) in Children.iter().take(Capacity).enumerate() {
            unsafe { *Out.add(Index) = *Child };
        }
    }
    Children.len()
}

unsafe extern "C" fn apiPatchMemory(Address: usize, Bytes: *const u8, Size: usize) -> bool {
    if Bytes.is_null() || Size == 0 {
        return false;
    }
    unsafe { science_engine::patchMemory(Address, std::slice::from_raw_parts(Bytes, Size)) }
}

unsafe extern "C" fn apiFindFunction(Object: usize, Name: Text) -> usize {
    if !live(Object) {
        return 0;
    }
    science_engine::findFunction(Object, &unsafe { Name.read() })
}

unsafe extern "C" fn apiCallFunction(Object: usize, Function: usize, Params: *mut u8) {
    if !live(Object) || !live(Function) {
        return;
    }
    unsafe { science_engine::callFunction(Object, Function, Params) }
}

unsafe extern "C" fn apiProperty(Struct: usize, Name: Text, Out: *mut PropertyInfo) -> bool {
    if Struct == 0 || Out.is_null() {
        return false;
    }
    let Some(Found) = science_engine::findPropertyDeep(Struct, &unsafe { Name.read() }) else { return false };
    let mut Info = PropertyInfo::empty();
    Info.Offset = Found.Offset;
    Info.Size = Found.Size;
    Info.Flags = Found.Flags;
    Info.BitMask = Found.BitMask;
    let Bytes = Found.TypeName.as_bytes();
    let Length = Bytes.len().min(Info.TypeName.len());
    Info.TypeName[..Length].copy_from_slice(&Bytes[..Length]);
    Info.TypeLength = Length as u8;
    unsafe { *Out = Info };
    true
}

unsafe extern "C" fn apiStructSize(Struct: usize) -> usize {
    unsafe { science_engine::structSize(Struct) }
}

unsafe extern "C" fn apiInitStruct(Struct: usize, Memory: *mut u8) {
    if Struct != 0 && !Memory.is_null() {
        unsafe { science_engine::initializeStruct(Struct, Memory) }
    }
}

unsafe extern "C" fn apiDestroyStruct(Struct: usize, Memory: *mut u8) {
    if Struct != 0 && !Memory.is_null() {
        unsafe { science_engine::destroyStruct(Struct, Memory) }
    }
}

unsafe extern "C" fn apiMakeName(Value: Text) -> u64 {
    if crate::loader::tooEarly("making names") {
        return 0;
    }
    science_engine::makeFName(&unsafe { Value.read() })
}

unsafe extern "C" fn apiNameText(Name: u64, Out: *mut u8, Capacity: usize) -> usize {
    if crate::loader::tooEarly("reading names") {
        return 0;
    }
    let Held = Name;
    let Value = unsafe { science_engine::fnameToString(&Held as *const u64 as usize) };
    copyOut(&Value, Out, Capacity)
}

unsafe extern "C" fn apiMakeString(Value: Text, Out: *mut u8) {
    if !Out.is_null() && !crate::loader::tooEarly("making strings") {
        unsafe { science_engine::writeString(&Value.read(), Out) }
    }
}

unsafe extern "C" fn apiMakeText(Value: Text, Out: *mut u8) {
    if !Out.is_null() && !crate::loader::tooEarly("making text") {
        unsafe { science_engine::writeText(&Value.read(), Out) }
    }
}

unsafe extern "C" fn apiPublish(Mod: ModHandle, Name: Text, Version: u32, Table: *const c_void) -> bool {
    let Owner = sourceOf(Mod);
    let Name = unsafe { Name.read() };
    if Name.is_empty() || Table.is_null() {
        return false;
    }
    let Ok(mut Published) = Interfaces.write() else { return false };
    Published.retain(|Item| !(Item.Owner == Owner && Item.Name == Name));
    Published.push(PublishedInterface { Owner: Owner.clone(), Name: Name.clone(), Version, Table: Table as usize });
    writeDebug(&format!("{Owner} published {Name} v{Version}"));
    true
}

unsafe extern "C" fn apiLookup(Mod: ModHandle, Identity: Text, Name: Text, Version: *mut u32) -> *const c_void {
    let (Identity, Name) = unsafe { (Identity.read(), Name.read()) };
    let Found = Interfaces.read().ok().and_then(|Published| Published.iter().find(|Item| Item.Owner == Identity && Item.Name == Name).map(|Item| (Item.Table, Item.Version)));
    match Found {
        Some((Table, Published)) => {
            if !Version.is_null() {
                unsafe { *Version = Published };
            }
            writeDebug(&format!("{} imported {Identity}/{Name} v{Published}", sourceOf(Mod)));
            Table as *const c_void
        }
        None => std::ptr::null(),
    }
}

unsafe extern "C" fn apiModLoaded(Identity: Text, Out: *mut u8, Capacity: usize) -> usize {
    let Identity = unsafe { Identity.read() };
    let Found = records().into_iter().find(|Entry| Entry.Identity == Identity && Entry.Problem.is_none() && Entry.Skipped.is_none()).map(|Entry| Entry.Version);
    match Found {
        Some(Version) => copyOut(if Version.is_empty() { "0.0.0" } else { &Version }, Out, Capacity),
        None => 0,
    }
}

unsafe extern "C" fn apiAddSetting(Mod: ModHandle, Spec: *const abi::SettingSpec) -> bool {
    if Spec.is_null() {
        return false;
    }
    match crate::settingsmenu::add(&sourceOf(Mod), &displayNameOf(Mod), unsafe { &*Spec }) {
        Ok(()) => true,
        Err(Problem) => {
            writeWarn(&format!("{}: {Problem}", sourceOf(Mod)));
            false
        }
    }
}

unsafe extern "C" fn apiSettingValue(Mod: ModHandle, Name: Text) -> f32 {
    crate::settingsmenu::value(&sourceOf(Mod), &unsafe { Name.read() })
}

unsafe extern "C" fn apiOnSetting(Mod: ModHandle, Name: Text, Run: abi::ValueHandler, UserData: *mut c_void) -> bool {
    crate::settingsmenu::onChange(&sourceOf(Mod), &unsafe { Name.read() }, Run, UserData)
}

unsafe extern "C" fn apiUiCreatePanel(Mod: ModHandle, Name: Text) -> u64 {
    if crate::runningSide() == Side::Server {
        return 0;
    }
    science_ui::createPanel(&sourceOf(Mod), &unsafe { Name.read() })
}

unsafe extern "C" fn apiUiCreateElement(Mod: ModHandle, Panel: u64, Kind: u32, Name: Text) -> u64 {
    science_ui::createElement(&sourceOf(Mod), Panel, Kind, &unsafe { Name.read() })
}

unsafe extern "C" fn apiUiDestroy(Mod: ModHandle, Target: u64) -> bool {
    science_ui::destroy(&sourceOf(Mod), Target)
}

unsafe extern "C" fn apiUiSet(Mod: ModHandle, Target: u64, Property: u32, Values: *const f32, Count: usize, Value: Text) -> bool {
    let Numbers: &[f32] = if Values.is_null() || Count == 0 { &[] } else { unsafe { std::slice::from_raw_parts(Values, Count.min(64)) } };
    science_ui::set(&sourceOf(Mod), Target, Property, Numbers, &unsafe { Value.read() })
}

unsafe extern "C" fn apiUiGet(Mod: ModHandle, Target: u64, Property: u32, Out: *mut f32, Capacity: usize) -> usize {
    let Found = science_ui::get(&sourceOf(Mod), Target, Property);
    if !Out.is_null() {
        for (Index, Value) in Found.iter().take(Capacity).enumerate() {
            unsafe { *Out.add(Index) = *Value };
        }
    }
    Found.len()
}

unsafe extern "C" fn apiUiOnEvent(Mod: ModHandle, Target: u64, Run: abi::UiHandler, UserData: *mut c_void) -> bool {
    science_ui::onEvent(&sourceOf(Mod), Target, Run, UserData)
}

unsafe extern "C" fn apiUiScreen(Out: *mut f32) -> bool {
    if Out.is_null() {
        return false;
    }
    let Found = science_ui::screen();
    for (Index, Value) in Found.iter().enumerate() {
        unsafe { *Out.add(Index) = *Value };
    }
    true
}

unsafe extern "C" fn apiLoadingStep(Mod: ModHandle, Step: Text) {
    crate::loader::modWork(Mod, Some(unsafe { Step.read() }), None);
}

unsafe extern "C" fn apiLoadingProgress(Mod: ModHandle, Fraction: f32) {
    crate::loader::modWork(Mod, None, Some(Fraction));
}

fn validChannel(Name: &str) -> bool {
    !Name.is_empty() && Name.len() <= 96 && Name.chars().all(|Letter| Letter.is_ascii_alphanumeric() || matches!(Letter, '.' | '_' | '-' | ':'))
}

fn bytesOf<'a>(Data: *const u8, Size: usize) -> &'a [u8] {
    if Data.is_null() || Size == 0 { &[] } else { unsafe { std::slice::from_raw_parts(Data, Size) } }
}

fn onGameThread(Run: impl FnOnce() + Send + 'static) {
    if science_engine::isInGameThread() {
        Run();
    } else {
        science_engine::runOnGameThread(Run);
    }
}

unsafe extern "C" fn apiNetMode() -> u32 {
    science_server::netMode()
}

unsafe extern "C" fn apiNetSend(Mod: ModHandle, Channel: Text, Target: u64, Data: *const u8, Size: usize) -> bool {
    let Name = unsafe { Channel.read() };
    if !validChannel(&Name) {
        writeWarn(&format!("{}: channel name \"{Name}\" must be letters, digits, '.', '_', '-' or ':'", sourceOf(Mod)));
        return false;
    }
    science_server::send(&sourceOf(Mod), &Name, Target, bytesOf(Data, Size))
}

unsafe extern "C" fn apiNetListen(Mod: ModHandle, Channel: Text, Side: u32, Run: abi::NetHandler, UserData: *mut c_void) -> bool {
    let Name = unsafe { Channel.read() };
    if !validChannel(&Name) {
        writeWarn(&format!("{}: channel name \"{Name}\" must be letters, digits, '.', '_', '-' or ':'", sourceOf(Mod)));
        return false;
    }
    let Data = Arc::new(Opaque(UserData));
    science_server::listen(&sourceOf(Mod), &Name, Side, Arc::new(move |Client: u64, Bytes: &[u8]| unsafe { Run(Data.0, Client, Bytes.as_ptr(), Bytes.len()) }));
    true
}

unsafe extern "C" fn apiClientList(Out: *mut u64, Capacity: usize) -> usize {
    let Ids = science_server::clientIds();
    if !Out.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(Ids.as_ptr(), Out, Ids.len().min(Capacity)) };
    }
    Ids.len()
}

unsafe extern "C" fn apiClientText(Client: u64, What: u32, Out: *mut u8, Capacity: usize) -> usize {
    let Value = match What {
        abi::ClientTextName => science_server::clientName(Client),
        abi::ClientTextSaveId => science_server::clientSaveId(Client),
        abi::ClientTextMods => science_server::clientMods(Client).into_iter().map(|(Identity, Version)| format!("{Identity}@{Version}")).collect::<Vec<_>>().join("~"),
        _ => String::new(),
    };
    copyOut(&Value, Out, Capacity)
}

unsafe extern "C" fn apiClientObject(Client: u64, What: u32) -> usize {
    match What {
        abi::ClientObjectController => science_server::clientController(Client),
        abi::ClientObjectPlayerState => science_server::clientPlayerState(Client),
        abi::ClientObjectSave => science_server::clientSave(Client),
        _ => 0,
    }
}

unsafe extern "C" fn apiClientFlag(Client: u64, What: u32) -> bool {
    match What {
        abi::ClientFlagLocal => science_server::clientLocal(Client),
        abi::ClientFlagScience => science_server::clientHasScience(Client),
        _ => false,
    }
}

unsafe extern "C" fn apiClientKick(Client: u64, Reason: Text) -> bool {
    let Reason = unsafe { Reason.read() };
    onGameThread(move || {
        science_server::kick(Client, &Reason);
    });
    true
}

unsafe extern "C" fn apiOnGameEvent(Mod: ModHandle, Run: abi::GameEventHandler, UserData: *mut c_void) -> bool {
    let Data = Arc::new(Opaque(UserData));
    science_server::watchEvents(&sourceOf(Mod), Arc::new(move |Event: u32, Client: u64, Detail: &str| unsafe { Run(Data.0, Event, Client, Text::from(Detail)) }));
    true
}

fn scopeOf(Scope: u64) -> Option<u64> {
    if Scope == abi::DataWorld { None } else { Some(Scope) }
}

unsafe extern "C" fn apiDataGet(Mod: ModHandle, Scope: u64, Key: Text, Out: *mut u8, Capacity: usize) -> isize {
    match science_server::dataGet(&sourceOf(Mod), scopeOf(Scope), &unsafe { Key.read() }) {
        Some(Value) => {
            if !Out.is_null() {
                unsafe { std::ptr::copy_nonoverlapping(Value.as_ptr(), Out, Value.len().min(Capacity)) };
            }
            Value.len() as isize
        }
        None => -1,
    }
}

unsafe extern "C" fn apiDataSet(Mod: ModHandle, Scope: u64, Key: Text, Data: *const u8, Size: usize) -> bool {
    science_server::dataSet(&sourceOf(Mod), scopeOf(Scope), &unsafe { Key.read() }, bytesOf(Data, Size))
}

unsafe extern "C" fn apiDataRemove(Mod: ModHandle, Scope: u64, Key: Text) -> bool {
    science_server::dataRemove(&sourceOf(Mod), scopeOf(Scope), &unsafe { Key.read() })
}

unsafe extern "C" fn apiServerText(What: u32, Out: *mut u8, Capacity: usize) -> usize {
    if What != abi::ServerTextMods {
        return 0;
    }
    match science_server::serverMods() {
        Some(List) => copyOut(&format!("+{}", List.into_iter().map(|Entry| format!("{}@{}", Entry.Identity, Entry.Version)).collect::<Vec<_>>().join("~")), Out, Capacity),
        None => 0,
    }
}

unsafe extern "C" fn apiCurrentWorld() -> usize {
    if crate::loader::tooEarly("the world") { 0 } else { science_server::currentWorld() }
}

unsafe extern "C" fn apiConsoleCommand(Command: Text) -> bool {
    if crate::loader::tooEarly("console commands") {
        return false;
    }
    let Command = unsafe { Command.read() };
    onGameThread(move || {
        science_server::consoleCommand(&Command);
    });
    true
}

unsafe extern "C" fn apiLoadingShader(Mod: ModHandle, Name: Text, Source: Text) -> bool {
    let (Owner, Name, Source) = (sourceOf(Mod), unsafe { Name.read() }, unsafe { Source.read() });
    if crate::runningSide() == Side::Server {
        return true;
    }
    match science_shader::register(&science_ui::shaderKey(&Owner, &Name), &Source) {
        Ok(_) => {
            writeDebug(&format!("{Owner}: shader {Name} compiled"));
            true
        }
        Err(Problem) => {
            write(&Owner, Level::Error, &format!("shader {Name} did not compile:\n{Problem}"));
            false
        }
    }
}

fn imageKey(Owner: &str, Reference: &str) -> String {
    match Reference.strip_prefix("mod:") {
        Some(Path) => format!("mod:{Owner}:{Path}"),
        None => Reference.to_string(),
    }
}

unsafe extern "C" fn apiAssetReplaceTexture(Mod: ModHandle, Target: Text, Image: Text) -> bool {
    let Owner = sourceOf(Mod);
    if crate::runningSide() == Side::Server {
        return true;
    }
    science_assets::replaceTexture(&Owner, &unsafe { Target.read() }, &imageKey(&Owner, &unsafe { Image.read() }))
}

unsafe extern "C" fn apiAssetOnLoad(Mod: ModHandle, Target: Text, Run: abi::ObjectHandler, UserData: *mut c_void) -> bool {
    let Data = Arc::new(Opaque(UserData));
    science_assets::onLoad(&sourceOf(Mod), &unsafe { Target.read() }, Arc::new(move |Object: usize| unsafe { Run(Data.0, Object) }))
}

unsafe extern "C" fn apiObjectKeep(Object: usize, Keep: bool) -> bool {
    if Object == 0 || crate::loader::tooEarly("keeping objects") {
        return false;
    }
    if Keep { science_engine::addToRoot(Object) } else { science_engine::removeFromRoot(Object) }
}

unsafe extern "C" fn apiUiObject(Mod: ModHandle, Target: u64) -> usize {
    science_ui::textureObject(&sourceOf(Mod), Target)
}

unsafe extern "C" fn apiImageObject(Mod: ModHandle, Image: Text) -> usize {
    if crate::runningSide() == Side::Server || crate::loader::tooEarly("textures") {
        return 0;
    }
    science_ui::imageObject(&sourceOf(Mod), &unsafe { Image.read() })
}

unsafe extern "C" fn apiPropertyInner(Struct: usize, Name: Text, Out: *mut PropertyInfo) -> usize {
    if Struct == 0 || Out.is_null() {
        return 0;
    }
    let Some(Found) = science_engine::innerOf(Struct, &unsafe { Name.read() }) else { return 0 };
    let mut Info = PropertyInfo::empty();
    Info.Size = Found.Size;
    Info.BitMask = 0xFF;
    let Bytes = Found.TypeName.as_bytes();
    let Length = Bytes.len().min(Info.TypeName.len());
    Info.TypeName[..Length].copy_from_slice(&Bytes[..Length]);
    Info.TypeLength = Length as u8;
    unsafe { *Out = Info };
    Found.Struct
}

unsafe extern "C" fn apiCopyStruct(Struct: usize, Dest: *mut u8, Source: *const u8) {
    unsafe { science_engine::copyStruct(Struct, Dest, Source) }
}

unsafe extern "C" fn apiArrayResize(Struct: usize, Name: Text, Container: *mut u8, Count: usize) -> *mut u8 {
    if Struct == 0 || Container.is_null() || Count > 1 << 20 {
        return std::ptr::null_mut();
    }
    unsafe { science_engine::arrayResize(Struct, &Name.read(), Container, Count) }
}

unsafe extern "C" fn apiObjectsOf(Class: usize, Out: *mut usize, Capacity: usize) -> usize {
    if Class == 0 || crate::loader::tooEarly("listing objects") {
        return 0;
    }
    let Found = science_engine::objectsOf(Class, usize::MAX);
    if !Out.is_null() {
        for (Index, Object) in Found.iter().take(Capacity).enumerate() {
            unsafe { *Out.add(Index) = *Object };
        }
    }
    Found.len()
}

unsafe extern "C" fn apiObjectIsA(Object: usize, Class: usize) -> bool {
    if !live(Object) {
        return false;
    }
    science_engine::isA(Object, Class)
}

unsafe extern "C" fn apiTextValue(Pointer: *const u8, Out: *mut u8, Capacity: usize) -> usize {
    if Pointer.is_null() || crate::loader::tooEarly("reading text") {
        return 0;
    }
    copyOut(&unsafe { science_engine::textOf(Pointer) }, Out, Capacity)
}

unsafe extern "C" fn apiTableRowNames(Table: usize, Out: *mut u64, Capacity: usize) -> usize {
    if Table == 0 || crate::loader::tooEarly("reading tables") {
        return 0;
    }
    let Found = science_engine::rowNames(Table);
    if !Out.is_null() {
        for (Index, Name) in Found.iter().take(Capacity).enumerate() {
            unsafe { *Out.add(Index) = *Name };
        }
    }
    Found.len()
}

unsafe extern "C" fn apiTableRow(Table: usize, Name: u64) -> *mut u8 {
    if Table == 0 || crate::loader::tooEarly("reading tables") {
        return std::ptr::null_mut();
    }
    science_engine::findRow(Table, Name)
}

unsafe extern "C" fn apiTableAddRow(Mod: ModHandle, Table: usize, Name: u64, Row: *const u8) -> bool {
    if Table == 0 || Row.is_null() || crate::loader::tooEarly("changing tables") {
        return false;
    }
    science_engine::addRow(&sourceOf(Mod), Table, Name, Row)
}

unsafe extern "C" fn apiTableRemoveRow(Mod: ModHandle, Table: usize, Name: u64) -> bool {
    if Table == 0 || crate::loader::tooEarly("changing tables") {
        return false;
    }
    science_engine::removeRow(&sourceOf(Mod), Table, Name)
}

unsafe extern "C" fn apiCallObject(Call: CallHandle, What: u32) -> usize {
    if Call.is_null() {
        return 0;
    }
    match unsafe { &*(Call as *mut CallRef) } {
        CallRef::Event(Event) => {
            let Event = unsafe { &**Event };
            match What {
                abi::CallObjectTarget => Event.Object,
                abi::CallObjectFunction => Event.Function,
                abi::CallObjectParams => Event.Params,
                _ => 0,
            }
        }
        CallRef::Key(_) => 0,
    }
}

struct TableRun {
    Owner: String,
    Run: Trigger,
    Data: Arc<Opaque>,
}

static TableRuns: Mutex<Vec<TableRun>> = Mutex::new(Vec::new());
static TableQueue: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn runTableSetup(Owner: &str) {
    let Wanted: Vec<(Trigger, Arc<Opaque>)> = TableRuns.lock().map(|List| List.iter().filter(|Item| Item.Owner == Owner).map(|Item| (Item.Run, Item.Data.clone())).collect()).unwrap_or_default();
    for (Run, Data) in Wanted {
        withSource(Owner, || unsafe { Run(Data.0) });
    }
}

pub fn flushTableSetups() -> usize {
    let Owners: Vec<String> = TableQueue.lock().map(|mut Queue| std::mem::take(&mut *Queue)).unwrap_or_default();
    for Owner in &Owners {
        runTableSetup(Owner);
    }
    Owners.len()
}

fn tablesReloaded(Owners: Vec<String>) {
    let Ok(mut Queue) = TableQueue.lock() else { return };
    let Fresh = Queue.is_empty();
    for Owner in Owners {
        if !Queue.contains(&Owner) {
            Queue.push(Owner);
        }
    }
    drop(Queue);
    if Fresh {
        science_engine::runOnGameThread(|| {
            let Owners: Vec<String> = TableQueue.lock().map(|mut Queue| std::mem::take(&mut *Queue)).unwrap_or_default();
            for Owner in Owners {
                runTableSetup(&Owner);
            }
        });
    }
}

pub fn onTablesCore(Run: Trigger) -> bool {
    unsafe { apiOnTables(CoreHandle, Run, std::ptr::null_mut()) }
}

unsafe extern "C" fn apiOnLoaderEvent(Mod: ModHandle, Kind: u32, Run: Trigger, UserData: *mut c_void) -> bool {
    crate::lifecycle::subscribe(&sourceOf(Mod), Kind, Run, UserData)
}

unsafe extern "C" fn apiModList(Out: *mut u8, Capacity: usize) -> usize {
    let clean = |Text: &str| Text.replace(['\t', '\n'], " ");
    let Lines: Vec<String> = records()
        .iter()
        .map(|Entry| {
            let (State, Detail) = match (&Entry.Problem, &Entry.Skipped, Entry.Loaded) {
                (Some(Problem), _, _) => ("failed", Problem.clone()),
                (None, Some(Why), _) => ("skipped", Why.clone()),
                (None, None, true) => ("loaded", String::new()),
                (None, None, false) => ("starting", String::new()),
            };
            format!(
                "{}\t{}\t{}\t{}\t{State}\t{}",
                clean(&Entry.Identity),
                clean(&Entry.Name),
                clean(&Entry.Version),
                Entry.Side.map(|Found| Found.name().to_string()).unwrap_or_default(),
                clean(&Detail)
            )
        })
        .collect();
    copyOut(&Lines.join("\n"), Out, Capacity)
}

unsafe extern "C" fn apiAssetBytes(Mod: ModHandle, Path: Text, Out: *mut u8, Capacity: usize) -> usize {
    let Some(Found) = science_ui::bundle::entry(&sourceOf(Mod), &unsafe { Path.read() }) else { return usize::MAX };
    if !Out.is_null() {
        unsafe { std::ptr::copy_nonoverlapping(Found.as_ptr(), Out, Found.len().min(Capacity)) };
    }
    Found.len()
}

unsafe extern "C" fn apiAddWorldType(Mod: ModHandle, Spec: *const abi::WorldTypeSpec, Build: Trigger, UserData: *mut c_void) -> bool {
    if Spec.is_null() {
        return false;
    }
    let Owner = sourceOf(Mod);
    let Wanted = unsafe { &*Spec };
    let (Key, Name, Description, Map) = unsafe { (Wanted.Key.read(), Wanted.Name.read(), Wanted.Description.read(), Wanted.Map.read()) };
    match crate::worlds::add(&Owner, &Key, &Name, &Description, &Map, Wanted.Spawn, Wanted.Daylight, Build, UserData) {
        Ok(()) => true,
        Err(Problem) => {
            write(&Owner, Level::Warn, &format!("world type: {Problem}"));
            false
        }
    }
}

unsafe extern "C" fn apiOnTables(Mod: ModHandle, Run: Trigger, UserData: *mut c_void) -> bool {
    if crate::loader::tooEarly("changing tables") {
        return false;
    }
    let Owner = sourceOf(Mod);
    science_engine::setTableRerun(tablesReloaded);
    let Data = Arc::new(Opaque(UserData));
    if let Ok(mut List) = TableRuns.lock() {
        List.push(TableRun { Owner: Owner.clone(), Run, Data: Data.clone() });
    }
    withSource(&Owner, || unsafe { Run(Data.0) });
    true
}

pub static ApiTable: Api = Api {
    Abi: abi::AbiVersion,
    log: apiLog,
    alert: apiAlert,
    fail: apiFail,
    patch: apiPatch,
    unpatch: apiUnpatch,
    keybind: apiKeybind,
    keyDown: apiKeyDown,
    callOriginal: apiCallOriginal,
    callText: apiCallText,
    callSetText: apiCallSetText,
    callParam: apiCallParam,
    callState: apiCallState,
    symbol: apiSymbol,
    imageBase: apiImageBase,
    hookNative: apiHookNative,
    isGameThread: apiIsGameThread,
    runOnGameThread: apiRunOnGameThread,
    findObject: apiFindObject,
    loadObject: apiLoadObject,
    objectText: apiObjectText,
    objectLink: apiObjectLink,
    findFunction: apiFindFunction,
    callFunction: apiCallFunction,
    property: apiProperty,
    structSize: apiStructSize,
    initStruct: apiInitStruct,
    destroyStruct: apiDestroyStruct,
    makeName: apiMakeName,
    nameText: apiNameText,
    makeString: apiMakeString,
    makeText: apiMakeText,
    publish: apiPublish,
    lookup: apiLookup,
    modLoaded: apiModLoaded,
    addSetting: apiAddSetting,
    settingValue: apiSettingValue,
    onSetting: apiOnSetting,
    uiCreatePanel: apiUiCreatePanel,
    uiCreateElement: apiUiCreateElement,
    uiDestroy: apiUiDestroy,
    uiSet: apiUiSet,
    uiGet: apiUiGet,
    uiOnEvent: apiUiOnEvent,
    uiScreen: apiUiScreen,
    loadingStep: apiLoadingStep,
    loadingProgress: apiLoadingProgress,
    netMode: apiNetMode,
    netSend: apiNetSend,
    netListen: apiNetListen,
    clientList: apiClientList,
    clientText: apiClientText,
    clientObject: apiClientObject,
    clientFlag: apiClientFlag,
    clientKick: apiClientKick,
    onGameEvent: apiOnGameEvent,
    dataGet: apiDataGet,
    dataSet: apiDataSet,
    dataRemove: apiDataRemove,
    serverText: apiServerText,
    currentWorld: apiCurrentWorld,
    consoleCommand: apiConsoleCommand,
    loadingShader: apiLoadingShader,
    assetReplaceTexture: apiAssetReplaceTexture,
    assetOnLoad: apiAssetOnLoad,
    objectKeep: apiObjectKeep,
    uiObject: apiUiObject,
    imageObject: apiImageObject,
    propertyInner: apiPropertyInner,
    copyStruct: apiCopyStruct,
    arrayResize: apiArrayResize,
    objectsOf: apiObjectsOf,
    objectIsA: apiObjectIsA,
    textValue: apiTextValue,
    tableRowNames: apiTableRowNames,
    tableRow: apiTableRow,
    tableAddRow: apiTableAddRow,
    tableRemoveRow: apiTableRemoveRow,
    callObject: apiCallObject,
    onTables: apiOnTables,
    addWorldType: apiAddWorldType,
    assetBytes: apiAssetBytes,
    modList: apiModList,
    onLoaderEvent: apiOnLoaderEvent,
    fieldList: apiFieldList,
    childList: apiChildList,
    patchMemory: apiPatchMemory,
};
