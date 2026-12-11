use std::collections::{HashMap, HashSet};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use science_engine::{Property, fnameToString, installDetour, makeFName, nameOf, outerOf, paramsOf};
use science_log::{debug as writeDebug, info as writeLog};

use crate::{Chained, Patch, PatchList, PatchMode, callNext, runFrom, sourceAt};

type ProcessEventFn = unsafe extern "system" fn(usize, usize, usize);
type ProcessInternalFn = unsafe extern "system" fn(usize, usize, usize);
pub type WatchFilter = Arc<dyn Fn(&str) -> bool + Send + Sync>;

pub struct EventCall {
    pub Object: usize,
    pub Function: usize,
    pub Params: usize,
    pub Target: Arc<str>,
    Links: Arc<Vec<Patch<EventCall>>>,
    Position: usize,
    Frame: usize,
    Result: usize,
    RealCalled: bool,
}

impl Chained for EventCall {
    fn links(&self) -> &Arc<Vec<Patch<Self>>> {
        &self.Links
    }

    fn position(&mut self) -> &mut usize {
        &mut self.Position
    }

    fn runReal(&mut self) {
        self.RealCalled = true;
        if self.Frame != 0 {
            unsafe { callProcessInternal(self.Object, self.Frame, self.Result) }
        } else {
            unsafe { callProcessEvent(self.Object, self.Function, self.Params) }
        }
    }
}

impl EventCall {
    pub fn callOriginal(&mut self) {
        callNext(self);
    }

    pub fn source(&self) -> &str {
        sourceAt(&self.Links, self.Position)
    }

    pub fn functionName(&self) -> &str {
        self.Target.rsplit(':').next().unwrap_or_default()
    }

    pub fn className(&self) -> &str {
        self.Target.split(':').next().unwrap_or_default()
    }

    pub fn objectName(&self) -> String {
        unsafe { nameOf(self.Object) }
    }

    pub fn params(&self) -> Arc<Vec<Property>> {
        paramsOf(self.Function)
    }

    pub fn param(&self, Name: &str) -> Option<Property> {
        self.params().iter().find(|Candidate| Candidate.Name.eq_ignore_ascii_case(Name)).cloned()
    }

    pub fn paramPointer(&self, Name: &str) -> Option<(*mut u8, Property)> {
        if self.Params == 0 {
            return None;
        }
        let Found = self.param(Name)?;
        Some(((self.Params + Found.Offset) as *mut u8, Found))
    }

    pub fn read<T: Copy>(&self, Name: &str) -> Option<T> {
        let (Pointer, Found) = self.paramPointer(Name)?;
        if Found.Size < std::mem::size_of::<T>() {
            return None;
        }
        Some(unsafe { std::ptr::read_unaligned(Pointer as *const T) })
    }

    pub fn write<T: Copy>(&mut self, Name: &str, Value: T) -> bool {
        let Some((Pointer, Found)) = self.paramPointer(Name) else { return false };
        if Found.Size < std::mem::size_of::<T>() {
            return false;
        }
        unsafe { std::ptr::write_unaligned(Pointer as *mut T, Value) };
        true
    }

    pub fn readName(&self, Name: &str) -> Option<String> {
        let (Pointer, Found) = self.paramPointer(Name)?;
        if Found.Size < 8 {
            return None;
        }
        Some(unsafe { fnameToString(Pointer as usize) })
    }

    pub fn writeName(&mut self, Name: &str, Text: &str) -> bool {
        let Made = makeFName(Text);
        Made != 0 && self.write::<u64>(Name, Made)
    }
}

struct Plan {
    Target: Arc<str>,
    Links: Arc<Vec<Patch<EventCall>>>,
    Watched: bool,
}

static Patches: PatchList<EventCall> = PatchList::new();
static Plans: RwLock<Option<HashMap<usize, Option<Arc<Plan>>>>> = RwLock::new(None);
static Names: RwLock<Option<HashMap<usize, Arc<str>>>> = RwLock::new(None);
static Seen: Mutex<Option<HashSet<Arc<str>>>> = Mutex::new(None);
static Watcher: RwLock<Option<WatchFilter>> = RwLock::new(None);
static Trampoline: AtomicUsize = AtomicUsize::new(0);
static ScriptTrampoline: AtomicUsize = AtomicUsize::new(0);
static AnyPatches: AtomicBool = AtomicBool::new(false);
static FrameChecked: AtomicU8 = AtomicU8::new(0);
const FrameNodeOffset: usize = 0x10;
const FrameObjectOffset: usize = 0x18;
const FrameLocalsOffset: usize = 0x28;
static WatchSecond: AtomicU64 = AtomicU64::new(0);
static WatchCount: AtomicU64 = AtomicU64::new(0);
const WatchLimitPerSecond: u64 = 40;

thread_local! {
    static Bypass: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
}

unsafe fn callProcessEvent(Object: usize, Function: usize, Params: usize) {
    let Address = Trampoline.load(Ordering::Acquire);
    if Address != 0 {
        let Previous = Bypass.with(|Slot| Slot.replace((Object, Function)));
        unsafe {
            let Original: ProcessEventFn = std::mem::transmute(Address);
            Original(Object, Function, Params);
        }
        Bypass.with(|Slot| Slot.set(Previous));
    }
}

unsafe fn callProcessInternal(Object: usize, Frame: usize, Result: usize) {
    let Address = ScriptTrampoline.load(Ordering::Acquire);
    if Address != 0 {
        unsafe {
            let Original: ProcessInternalFn = std::mem::transmute(Address);
            Original(Object, Frame, Result);
        }
    }
}

fn forgetPlans() {
    if let Ok(mut Map) = Plans.write() {
        *Map = None;
    }
}

fn targetOf(Function: usize) -> Arc<str> {
    if let Ok(Map) = Names.read()
        && let Some(Found) = Map.as_ref().and_then(|Map| Map.get(&Function))
    {
        return Found.clone();
    }
    let FunctionName = unsafe { nameOf(Function) };
    let OuterName = unsafe { nameOf(outerOf(Function)) };
    let Target: Arc<str> = Arc::from(format!("{OuterName}:{FunctionName}"));
    if let Ok(mut Map) = Names.write() {
        Map.get_or_insert_with(HashMap::new).insert(Function, Target.clone());
    }
    if let Ok(mut Set) = Seen.lock() {
        Set.get_or_insert_with(HashSet::new).insert(Target.clone());
    }
    Target
}

fn planFor(Function: usize) -> Option<Arc<Plan>> {
    if let Ok(Map) = Plans.read()
        && let Some(Found) = Map.as_ref().and_then(|Map| Map.get(&Function))
    {
        return Found.clone();
    }
    let Target = targetOf(Function);
    let ShortName = Target.rsplit(':').next().unwrap_or_default();
    let Links = Patches.matching(&Target, ShortName);
    let Watched = Watcher.read().ok().and_then(|Filter| Filter.as_ref().map(|Filter| Filter(&Target))).unwrap_or(false);
    let Built = if Links.is_empty() && !Watched { None } else { Some(Arc::new(Plan { Target, Links: Arc::new(Links), Watched })) };
    if let Ok(mut Map) = Plans.write() {
        Map.get_or_insert_with(HashMap::new).insert(Function, Built.clone());
    }
    Built
}

fn watchLog(Target: &str) {
    let Now = SystemTime::now().duration_since(UNIX_EPOCH).map(|Elapsed| Elapsed.as_secs()).unwrap_or(0);
    if WatchSecond.swap(Now, Ordering::Relaxed) != Now {
        WatchCount.store(0, Ordering::Relaxed);
    }
    let Count = WatchCount.fetch_add(1, Ordering::Relaxed);
    if Count < WatchLimitPerSecond {
        writeLog(&format!("event: {Target}"));
    } else if Count == WatchLimitPerSecond {
        writeLog("event: (more this second, not shown)");
    }
}

unsafe extern "system" fn processEventDetour(Object: usize, Function: usize, Params: usize) {
    science_engine::drainGameThread();
    let Some(Found) = planFor(Function) else {
        unsafe { callProcessEvent(Object, Function, Params) };
        return;
    };
    if Found.Watched {
        watchLog(&Found.Target);
    }
    if Found.Links.is_empty() {
        unsafe { callProcessEvent(Object, Function, Params) };
        return;
    }
    let mut Call = EventCall { Object, Function, Params, Target: Found.Target.clone(), Links: Found.Links.clone(), Position: 0, Frame: 0, Result: 0, RealCalled: false };
    runFrom(&mut Call, 0);
}

fn frameUsable(Context: usize, Frame: usize) -> bool {
    match FrameChecked.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let Matches = unsafe { *((Frame + FrameObjectOffset) as *const usize) } == Context;
            FrameChecked.store(if Matches { 1 } else { 2 }, Ordering::Relaxed);
            if Matches {
                writeDebug("script hook: blueprint calls can be patched");
            } else {
                science_log::warn("script hook: the script frame layout is not the expected one; blueprint-to-blueprint calls are not patched");
            }
            Matches
        }
    }
}

unsafe extern "system" fn processInternalDetour(Context: usize, Frame: usize, Result: usize) {
    if !AnyPatches.load(Ordering::Relaxed) || Context == 0 || Frame == 0 || !frameUsable(Context, Frame) {
        unsafe { callProcessInternal(Context, Frame, Result) };
        return;
    }
    let Node = unsafe { *((Frame + FrameNodeOffset) as *const usize) };
    let Skipped = Bypass.with(|Slot| {
        if Slot.get() == (Context, Node) {
            Slot.set((0, 0));
            true
        } else {
            false
        }
    });
    let Found = if Skipped || Node == 0 { None } else { planFor(Node).filter(|Found| !Found.Links.is_empty()) };
    let Some(Found) = Found else {
        unsafe { callProcessInternal(Context, Frame, Result) };
        if Skipped {
            Bypass.with(|Slot| Slot.set((Context, Node)));
        }
        return;
    };
    let Locals = unsafe { *((Frame + FrameLocalsOffset) as *const usize) };
    let mut Call = EventCall { Object: Context, Function: Node, Params: Locals, Target: Found.Target.clone(), Links: Found.Links.clone(), Position: 0, Frame, Result, RealCalled: false };
    runFrom(&mut Call, 0);
    if !Call.RealCalled
        && Result != 0
        && Locals != 0
        && let Some(Returned) = paramsOf(Node).iter().find(|Param| Param.isReturn())
    {
        unsafe { std::ptr::copy_nonoverlapping((Locals + Returned.Offset) as *const u8, Result as *mut u8, Returned.Size) };
    }
}

pub unsafe fn installScriptHook(Address: usize) -> Result<(), String> {
    if Address == 0 {
        return Err("the blueprint interpreter (ProcessLocalScriptFunction) is not in this build".into());
    }
    unsafe { installDetour(Address, processInternalDetour as *const () as usize, &ScriptTrampoline) }
}

pub unsafe fn installEventHook(Address: usize) -> Result<(), String> {
    unsafe { installDetour(Address, processEventDetour as *const () as usize, &Trampoline) }
}

pub fn patchEvent(Source: &str, Target: &str, Mode: PatchMode<EventCall>) -> u64 {
    let ModeName = Mode.name();
    let Id = Patches.add(Source, Target, Mode);
    AnyPatches.store(true, Ordering::Release);
    forgetPlans();
    writeDebug(&format!("event patch {Id} by {Source}: {ModeName} {Target}"));
    Id
}

pub fn unpatchEvent(Id: u64) -> bool {
    let Removed = Patches.remove(Id);
    if Removed {
        forgetPlans();
    }
    Removed
}

pub fn unpatchEventsWhere(Doomed: impl Fn(&Patch<EventCall>) -> bool) -> usize {
    let Count = Patches.removeWhere(Doomed);
    if Count > 0 {
        forgetPlans();
    }
    Count
}

pub fn eventPatches() -> Vec<Patch<EventCall>> {
    Patches.all()
}

pub fn watchEvents(Filter: Option<WatchFilter>) {
    if let Ok(mut Current) = Watcher.write() {
        *Current = Filter;
    }
    forgetPlans();
}

pub fn seenEvents(Filter: &str, Limit: usize) -> Vec<String> {
    let Lower = Filter.to_ascii_lowercase();
    let mut Found: Vec<String> = Seen
        .lock()
        .map(|Set| {
            Set.as_ref()
                .map(|Set| Set.iter().filter(|Target| Target.to_ascii_lowercase().contains(&Lower)).map(|Target| Target.to_string()).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();
    Found.sort();
    Found.truncate(Limit);
    Found
}

pub fn functionFor(Target: &str) -> Option<usize> {
    Names.read().ok().and_then(|Map| Map.as_ref().and_then(|Map| Map.iter().find(|(_, Name)| Name.as_ref() == Target).map(|(Function, _)| *Function)))
}
