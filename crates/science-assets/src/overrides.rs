use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, RwLock};

use science_engine::{address, classByPath, classOf, findObject, findPropertyDeep, installDetour, isAlive, makeFName, nameOf, objectIndex, pathOf, platformData, runOnGameThread, setPlatformData, transientTexture, unlinkStreaming, updateResource};
use science_log::{debug as writeDebug, info as writeLog, warn as writeWarn, withSource};

const NameOffset: usize = 0x18;

pub type LoadHandler = Arc<dyn Fn(usize) + Send + Sync>;

#[derive(Clone)]
enum Action {
    Texture(String),
    Call(LoadHandler),
}

#[derive(Clone)]
struct Watch {
    Owner: String,
    Target: String,
    Short: String,
    Name: u64,
    Action: Action,
}

static Watches: RwLock<Vec<Watch>> = RwLock::new(Vec::new());
static Names: RwLock<Option<HashSet<u64>>> = RwLock::new(None);
static Any: AtomicBool = AtomicBool::new(false);
static Ready: AtomicBool = AtomicBool::new(false);
static Trampoline: AtomicUsize = AtomicUsize::new(0);
static Serial: AtomicU64 = AtomicU64::new(1);
static Applied: std::sync::Mutex<Option<HashSet<(usize, i32, String, String)>>> = std::sync::Mutex::new(None);

fn split(Target: &str) -> (String, String) {
    let Clean = Target.trim().trim_start_matches(|Letter: char| Letter == '\'' || Letter == '"').trim_end_matches(|Letter: char| Letter == '\'' || Letter == '"');
    let Clean = Clean.rsplit_once('\'').map(|(Path, _)| Path).unwrap_or(Clean);
    match Clean.rsplit_once('.') {
        Some((_, Short)) if !Short.contains('/') => (Clean.to_ascii_lowercase(), Short.to_string()),
        _ => {
            let Short = Clean.rsplit('/').next().unwrap_or(Clean).to_string();
            (format!("{Clean}.{Short}").to_ascii_lowercase(), Short)
        }
    }
}

unsafe extern "system" fn postLoad(This: usize) {
    let Original: unsafe extern "system" fn(usize) = unsafe { std::mem::transmute(Trampoline.load(Ordering::Acquire)) };
    unsafe { Original(This) };
    science_engine::tableLoaded(This);
    if This == 0 || !Any.load(Ordering::Acquire) {
        return;
    }
    let Name = unsafe { *((This + NameOffset) as *const u64) };
    let Wanted = Names.read().map(|Set| Set.as_ref().map(|Known| Known.contains(&Name)).unwrap_or(false)).unwrap_or(false);
    if !Wanted {
        return;
    }
    let Index = objectIndex(This).unwrap_or(-1);
    runOnGameThread(move || {
        if isAlive(This, Index) {
            matched(This);
        }
    });
}

pub fn start() {
    let Target = address("PostLoad");
    if Target == 0 {
        writeWarn("asset overrides: the load hook is not in this build; overrides apply only to assets already loaded");
        return;
    }
    if let Err(Problem) = unsafe { installDetour(Target, postLoad as *const () as usize, &Trampoline) } {
        writeWarn(&format!("asset overrides: {Problem}"));
    }
}

fn rebuildNames() {
    let Set: HashSet<u64> = Watches.read().map(|List| List.iter().filter(|Item| Item.Name != 0).map(|Item| Item.Name).collect()).unwrap_or_default();
    Any.store(!Set.is_empty(), Ordering::Release);
    if let Ok(mut Slot) = Names.write() {
        *Slot = Some(Set);
    }
}

fn add(Owner: &str, Target: &str, Action: Action) -> bool {
    let (Full, Short) = split(Target);
    if Short.is_empty() {
        return false;
    }
    let Item = Watch { Owner: Owner.to_string(), Target: Full, Name: if Ready.load(Ordering::Acquire) { makeFName(&Short) } else { 0 }, Short, Action };
    if let Ok(mut List) = Watches.write() {
        List.push(Item.clone());
    }
    if Ready.load(Ordering::Acquire) {
        rebuildNames();
        existing(&Item);
    }
    true
}

fn existing(Item: &Watch) {
    let Found = findObject(classByPath(""), &Item.Target);
    if Found != 0 {
        apply(Item, Found);
    }
}

pub fn replaceTexture(Owner: &str, Target: &str, Image: &str) -> bool {
    add(Owner, Target, Action::Texture(Image.to_string()))
}

pub fn onLoad(Owner: &str, Target: &str, Run: LoadHandler) -> bool {
    add(Owner, Target, Action::Call(Run))
}

pub fn sweep() {
    Ready.store(true, Ordering::Release);
    let Pending: Vec<Watch> = match Watches.write() {
        Ok(mut List) => {
            for Item in List.iter_mut().filter(|Item| Item.Name == 0) {
                Item.Name = makeFName(&Item.Short);
            }
            List.clone()
        }
        Err(_) => return,
    };
    rebuildNames();
    for Item in &Pending {
        existing(Item);
    }
}

pub fn removeOwner(Owner: &str) {
    if let Ok(mut List) = Watches.write() {
        List.retain(|Item| Item.Owner != Owner);
    }
    rebuildNames();
}

fn matched(Object: usize) {
    let Path = unsafe { pathOf(Object) }.to_ascii_lowercase();
    let Hits: Vec<Watch> = Watches.read().map(|List| List.iter().filter(|Item| Item.Target == Path).cloned().collect()).unwrap_or_default();
    for Item in Hits {
        apply(&Item, Object);
    }
}

fn apply(Item: &Watch, Object: usize) {
    let Key = (Object, objectIndex(Object).unwrap_or(-1), Item.Owner.clone(), Item.Target.clone());
    let First = Applied.lock().map(|mut Seen| Seen.get_or_insert_with(HashSet::new).insert(Key)).unwrap_or(true);
    if !First {
        return;
    }
    match &Item.Action {
        Action::Call(Run) => withSource(&Item.Owner, || Run(Object)),
        Action::Texture(Image) => {
            if let Err(Problem) = replacePixels(Object, Image) {
                withSource(&Item.Owner, || writeWarn(&format!("texture override for {}: {Problem}", Item.Target)));
            } else {
                withSource(&Item.Owner, || writeDebug(&format!("texture {} replaced with {Image}", Item.Target)));
            }
        }
    }
}

fn replacePixels(Object: usize, Image: &str) -> Result<(), String> {
    let ClassName = unsafe { nameOf(classOf(Object)) };
    if !ClassName.contains("Texture2D") {
        return Err(format!("it is a {ClassName}, not a texture"));
    }
    let Decoded = match Image.strip_prefix("mod:").and_then(|Rest| Rest.split_once(':')) {
        Some((Owner, Path)) => science_ui::bundle::entry(Owner, Path).and_then(|Bytes| science_ui::bundle::image(&Bytes)).ok_or_else(|| format!("{Path} is not in the mod's compiled assets"))?,
        None => return Err("the replacement must be one of the mod's images".into()),
    };
    let Temporary = transientTexture(Decoded.Width, Decoded.Height, &Decoded.Bgra, &format!("SCIENCE_Override_{}", Serial.fetch_add(1, Ordering::Relaxed)));
    let Data = platformData(Temporary);
    if Data == 0 {
        return Err("the replacement texture could not be built".into());
    }
    let Slot = (0x80..0x400usize).step_by(8).find(|Offset| unsafe { *((Temporary + Offset) as *const usize) } == Data).ok_or("the texture layout is unknown")?;
    unsafe { *((Temporary + Slot) as *mut usize) = 0 };
    unlinkStreaming(Object);
    if let Some(Flag) = findPropertyDeep(unsafe { classOf(Object) }, "NeverStream") {
        unsafe {
            let Byte = (Object + Flag.Offset) as *mut u8;
            *Byte |= if Flag.BitMask == 0 { 1 } else { Flag.BitMask };
        }
    }
    setPlatformData(Object, Data);
    updateResource(Object);
    writeLog(&format!("texture {} now shows a {}x{} mod image", unsafe { pathOf(Object) }, Decoded.Width, Decoded.Height));
    Ok(())
}
