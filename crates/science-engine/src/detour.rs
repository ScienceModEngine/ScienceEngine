use retour::RawDetour;
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

type Handle = *mut c_void;

#[repr(C)]
struct ThreadEntry {
    Size: u32,
    Usage: u32,
    ThreadId: u32,
    OwnerProcessId: u32,
    BasePriority: i32,
    DeltaPriority: i32,
    Flags: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateToolhelp32Snapshot(Flags: u32, ProcessId: u32) -> Handle;
    fn Thread32First(Snapshot: Handle, Entry: *mut ThreadEntry) -> i32;
    fn Thread32Next(Snapshot: Handle, Entry: *mut ThreadEntry) -> i32;
    fn OpenThread(Access: u32, Inherit: i32, ThreadId: u32) -> Handle;
    fn SuspendThread(Thread: Handle) -> u32;
    fn ResumeThread(Thread: Handle) -> u32;
    fn CloseHandle(Object: Handle) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn GetCurrentThreadId() -> u32;
    fn GetProcessHeap() -> Handle;
    fn HeapLock(Heap: Handle) -> i32;
    fn HeapUnlock(Heap: Handle) -> i32;
}

const SnapThreads: u32 = 0x4;
const SuspendResume: u32 = 0x2;

fn suspendOthers() -> Vec<Handle> {
    let mut Suspended = Vec::with_capacity(256);
    unsafe {
        let Snapshot = CreateToolhelp32Snapshot(SnapThreads, 0);
        if Snapshot.is_null() || Snapshot as isize == -1 {
            return Suspended;
        }
        let Process = GetCurrentProcessId();
        let Current = GetCurrentThreadId();
        let mut Entry = ThreadEntry { Size: std::mem::size_of::<ThreadEntry>() as u32, Usage: 0, ThreadId: 0, OwnerProcessId: 0, BasePriority: 0, DeltaPriority: 0, Flags: 0 };
        let mut More = Thread32First(Snapshot, &mut Entry) != 0;
        while More {
            if Entry.OwnerProcessId == Process && Entry.ThreadId != Current {
                let Thread = OpenThread(SuspendResume, 0, Entry.ThreadId);
                if !Thread.is_null() {
                    SuspendThread(Thread);
                    Suspended.push(Thread);
                }
            }
            Entry.Size = std::mem::size_of::<ThreadEntry>() as u32;
            More = Thread32Next(Snapshot, &mut Entry) != 0;
        }
        CloseHandle(Snapshot);
    }
    Suspended
}

fn resumeAll(Suspended: Vec<Handle>) {
    for Thread in Suspended {
        unsafe {
            ResumeThread(Thread);
            CloseHandle(Thread);
        }
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualProtect(Address: *mut std::ffi::c_void, Size: usize, NewProtect: u32, OldProtect: *mut u32) -> i32;
    fn FlushInstructionCache(Process: Handle, Address: *const std::ffi::c_void, Size: usize) -> i32;
    fn GetCurrentProcess() -> Handle;
}

const ReadWriteExecute: u32 = 0x40;

pub unsafe fn patchMemory(Address: usize, Bytes: &[u8]) -> bool {
    if Address == 0 || Bytes.is_empty() {
        return false;
    }
    let mut Old = 0u32;
    if unsafe { VirtualProtect(Address as *mut std::ffi::c_void, Bytes.len(), ReadWriteExecute, &mut Old) } == 0 {
        return false;
    }
    let Heap = unsafe { GetProcessHeap() };
    let HeapHeld = !Heap.is_null() && unsafe { HeapLock(Heap) } != 0;
    let Suspended = suspendOthers();
    unsafe { std::ptr::copy_nonoverlapping(Bytes.as_ptr(), Address as *mut u8, Bytes.len()) };
    resumeAll(Suspended);
    if HeapHeld {
        unsafe { HeapUnlock(Heap) };
    }
    let mut Ignored = 0u32;
    unsafe {
        VirtualProtect(Address as *mut std::ffi::c_void, Bytes.len(), Old, &mut Ignored);
        FlushInstructionCache(GetCurrentProcess(), Address as *const std::ffi::c_void, Bytes.len());
    }
    true
}

pub unsafe fn installDetour(Target: usize, Replacement: usize, Trampoline: &AtomicUsize) -> Result<(), String> {
    if Target == 0 {
        return Err("no address".into());
    }
    let Detour = unsafe { RawDetour::new(Target as *const (), Replacement as *const ()) }.map_err(|Problem| format!("detour at {Target:#x}: {Problem}"))?;
    Trampoline.store(Detour.trampoline() as *const () as usize, Ordering::SeqCst);
    let Heap = unsafe { GetProcessHeap() };
    let HeapHeld = !Heap.is_null() && unsafe { HeapLock(Heap) } != 0;
    let Suspended = suspendOthers();
    let Enabled = unsafe { Detour.enable() };
    resumeAll(Suspended);
    if HeapHeld {
        unsafe { HeapUnlock(Heap) };
    }
    Enabled.map_err(|Problem| format!("enable at {Target:#x}: {Problem}"))?;
    std::mem::forget(Detour);
    Ok(())
}
