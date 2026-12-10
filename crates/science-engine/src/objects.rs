use std::sync::atomic::{AtomicI32, AtomicU8, AtomicUsize, Ordering};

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

fn gameInstance() -> usize {
    let World = crate::raw::currentWorld();
    if World == 0 || !crate::gamethread::isInGameThread() {
        return 0;
    }
    let mut Offset = InstanceOffset.load(Ordering::Relaxed);
    if Offset == 0 {
        let Class = unsafe { crate::names::classOf(World) };
        Offset = crate::reflect::findPropertyDeep(Class, "OwningGameInstance").map(|Found| Found.Offset).unwrap_or(0);
        InstanceOffset.store(Offset, Ordering::Relaxed);
    }
    if Offset == 0 { 0 } else { unsafe { *((World + Offset) as *const usize) } }
}

fn instanceReference(Object: usize, Key: &str) {
    let (Instance, Function) = (gameInstance(), address(Key));
    if Instance == 0 || Function == 0 || Object == 0 {
        return;
    }
    let Call: unsafe extern "system" fn(usize, usize) = unsafe { std::mem::transmute(Function) };
    unsafe { Call(Instance, Object) };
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
    instanceReference(Object, "KeepReferenced");
    true
}

pub fn removeFromRoot(Object: usize) -> bool {
    let Some(Item) = (unsafe { itemOf(Object) }) else { return false };
    instanceReference(Object, "DropReferenced");
    unsafe { (*((Item + ItemFlagsOffset) as *const AtomicI32)).fetch_and(!RootSetFlag, Ordering::SeqCst) };
    true
}
