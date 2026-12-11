use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicUsize, Ordering};

use crate::addresses::address;

const InternalIndexOffset: usize = 0x0C;
const ChunkTableOffset: usize = 0x10;
const NumElementsOffset: usize = 0x24;
const ItemSize: usize = 24;
const ItemFlagsOffset: usize = 8;
const ChunkShift: u32 = 16;
const ChunkMask: i32 = 0xFFFF;
pub const RootSetFlag: i32 = 1 << 30;
pub const NativeFlag: i32 = 1 << 25;

static RootVerified: AtomicU8 = AtomicU8::new(0);
static InstanceOffset: AtomicUsize = AtomicUsize::new(0);
static Waiting: Mutex<Vec<usize>> = Mutex::new(Vec::new());
static AnyWaiting: AtomicBool = AtomicBool::new(false);

pub(crate) fn gameInstance() -> usize {
    if !crate::gamethread::isInGameThread() {
        return 0;
    }
    let Holder = address("GEngine");
    let Engine = if Holder == 0 { 0 } else { unsafe { *(Holder as *const usize) } };
    if Engine == 0 {
        return 0;
    }
    let mut Offset = InstanceOffset.load(Ordering::Relaxed);
    if Offset == 0 {
        let Class = unsafe { crate::names::classOf(Engine) };
        Offset = crate::reflect::findPropertyDeep(Class, "GameInstance").map(|Found| Found.Offset).unwrap_or(0);
        InstanceOffset.store(Offset, Ordering::Relaxed);
    }
    if Offset == 0 { 0 } else { unsafe { *((Engine + Offset) as *const usize) } }
}

fn instanceReference(Object: usize, Key: &str) -> bool {
    let (Instance, Function) = (gameInstance(), address(Key));
    if Instance == 0 || Function == 0 || Object == 0 {
        return false;
    }
    let Call: unsafe extern "system" fn(usize, usize) = unsafe { std::mem::transmute(Function) };
    unsafe { Call(Instance, Object) };
    true
}

pub fn flushKept() {
    if !AnyWaiting.load(Ordering::Acquire) || gameInstance() == 0 {
        return;
    }
    let List = match Waiting.lock() {
        Ok(mut List) => {
            AnyWaiting.store(false, Ordering::Release);
            std::mem::take(&mut *List)
        }
        Err(_) => return,
    };
    for Object in List {
        if unsafe { itemOf(Object) }.is_some() {
            instanceReference(Object, "KeepReferenced");
        }
    }
}

unsafe fn itemOf(Object: usize) -> Option<usize> {
    let Array = address("GUObjectArray");
    if Array == 0 || Object == 0 {
        return None;
    }
    unsafe {
        let Index = *((Object + InternalIndexOffset) as *const i32);
        let Count = *((Array + NumElementsOffset) as *const i32);
        if Index < 0 || Index >= Count {
            return None;
        }
        let Chunks = *((Array + ChunkTableOffset) as *const usize);
        if Chunks == 0 {
            return None;
        }
        let Chunk = *((Chunks + (Index >> ChunkShift) as usize * 8) as *const usize);
        if Chunk == 0 {
            return None;
        }
        let Item = Chunk + (Index & ChunkMask) as usize * ItemSize;
        if *(Item as *const usize) != Object {
            return None;
        }
        Some(Item)
    }
}

pub fn objectFlags(Object: usize) -> Option<i32> {
    let Item = unsafe { itemOf(Object)? };
    Some(unsafe { (*((Item + ItemFlagsOffset) as *const AtomicI32)).load(Ordering::Relaxed) })
}

pub fn objectIndex(Object: usize) -> Option<i32> {
    if Object == 0 {
        return None;
    }
    unsafe { itemOf(Object)? };
    Some(unsafe { *((Object + InternalIndexOffset) as *const i32) })
}

pub fn isAlive(Object: usize, Index: i32) -> bool {
    if Object == 0 {
        return false;
    }
    let Array = address("GUObjectArray");
    if Array == 0 || Index < 0 {
        return false;
    }
    unsafe {
        let Count = *((Array + NumElementsOffset) as *const i32);
        if Index >= Count {
            return false;
        }
        let Chunks = *((Array + ChunkTableOffset) as *const usize);
        let Chunk = if Chunks == 0 { 0 } else { *((Chunks + (Index >> ChunkShift) as usize * 8) as *const usize) };
        if Chunk == 0 {
            return false;
        }
        let Item = Chunk + (Index & ChunkMask) as usize * ItemSize;
        *(Item as *const usize) == Object
    }
}

pub fn rootSetVerified() -> bool {
    match RootVerified.load(Ordering::Relaxed) {
        1 => return true,
        2 => return false,
        _ => {}
    }
    let Class = crate::canvas::engineClass("ObjectClass");
    let Verified = objectFlags(Class).map(|Flags| Flags & RootSetFlag != 0 && Flags & NativeFlag != 0).unwrap_or(false);
    let Known = objectFlags(Class).is_some();
    if Known {
        RootVerified.store(if Verified { 1 } else { 2 }, Ordering::Relaxed);
        science_log::debug(&format!("object array: UObject class flags {:#010x}, root set {}", objectFlags(Class).unwrap_or(0), if Verified { "confirmed" } else { "not confirmed" }));
    }
    Verified
}

pub fn addToRoot(Object: usize) -> bool {
    if !rootSetVerified() {
        return false;
    }
    let Some(Item) = (unsafe { itemOf(Object) }) else { return false };
    unsafe { (*((Item + ItemFlagsOffset) as *const AtomicI32)).fetch_or(RootSetFlag, Ordering::SeqCst) };
    if !instanceReference(Object, "KeepReferenced")
        && address("KeepReferenced") != 0
        && let Ok(mut List) = Waiting.lock()
        && !List.contains(&Object)
    {
        List.push(Object);
        AnyWaiting.store(true, Ordering::Release);
    }
    true
}

pub fn removeFromRoot(Object: usize) -> bool {
    if let Ok(mut List) = Waiting.lock() {
        List.retain(|Known| *Known != Object);
    }
    let Some(Item) = (unsafe { itemOf(Object) }) else { return false };
    instanceReference(Object, "DropReferenced");
    unsafe { (*((Item + ItemFlagsOffset) as *const AtomicI32)).fetch_and(!RootSetFlag, Ordering::SeqCst) };
    true
}

const ObjectFlagsOffset: usize = 0x08;
const ClassOffset: usize = 0x10;
const SkippedObjectFlags: i32 = 0x10 | 0x20;
const SkippedItemFlags: i32 = (1 << 21) | (1 << 28) | (1 << 31);
const SuperLimit: usize = 64;

pub fn isA(Object: usize, Class: usize) -> bool {
    if Object == 0 || Class == 0 {
        return false;
    }
    let mut Current = unsafe { *((Object + ClassOffset) as *const usize) };
    let mut Depth = 0;
    while Current != 0 && Depth < SuperLimit {
        if Current == Class {
            return true;
        }
        Current = unsafe { *((Current + crate::reflect::SuperStructOffset) as *const usize) };
        Depth += 1;
    }
    false
}

pub fn objectsOf(Class: usize, Limit: usize) -> Vec<usize> {
    let mut Found = Vec::new();
    let Array = address("GUObjectArray");
    if Array == 0 || Class == 0 {
        return Found;
    }
    unsafe {
        let Count = *((Array + NumElementsOffset) as *const i32);
        let Chunks = *((Array + ChunkTableOffset) as *const usize);
        if Chunks == 0 {
            return Found;
        }
        for Index in 0..Count.max(0) {
            let Chunk = *((Chunks + (Index >> ChunkShift) as usize * 8) as *const usize);
            if Chunk == 0 {
                continue;
            }
            let Item = Chunk + (Index & ChunkMask) as usize * ItemSize;
            let Object = *(Item as *const usize);
            if Object == 0 {
                continue;
            }
            let ItemFlags = (*((Item + ItemFlagsOffset) as *const AtomicI32)).load(Ordering::Relaxed);
            if ItemFlags & SkippedItemFlags != 0 || *((Object + ObjectFlagsOffset) as *const i32) & SkippedObjectFlags != 0 {
                continue;
            }
            if isA(Object, Class) {
                Found.push(Object);
                if Found.len() >= Limit {
                    break;
                }
            }
        }
    }
    Found
}
