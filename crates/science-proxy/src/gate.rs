use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualProtect(Address: *mut c_void, Size: usize, Protection: u32, Previous: *mut u32) -> i32;
    fn FlushInstructionCache(Process: *mut c_void, Address: *const c_void, Size: usize) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
}

const PatchSize: usize = 14;
const ExecuteReadWrite: u32 = 0x40;

static Entry: AtomicUsize = AtomicUsize::new(0);
static Original: Mutex<[u8; PatchSize]> = Mutex::new([0; PatchSize]);
static Opened: Mutex<bool> = Mutex::new(false);
static Signal: Condvar = Condvar::new();
static Holding: AtomicBool = AtomicBool::new(false);

unsafe fn writeCode(Address: usize, Bytes: &[u8]) -> bool {
    unsafe {
        let mut Previous = 0u32;
        if VirtualProtect(Address as *mut c_void, Bytes.len(), ExecuteReadWrite, &mut Previous) == 0 {
            return false;
        }
        std::ptr::copy_nonoverlapping(Bytes.as_ptr(), Address as *mut u8, Bytes.len());
        VirtualProtect(Address as *mut c_void, Bytes.len(), Previous, &mut Previous);
        FlushInstructionCache(GetCurrentProcess(), Address as *const c_void, Bytes.len());
        true
    }
}

pub unsafe fn hold(Base: usize) -> bool {
    unsafe {
        if *(Base as *const u16) != 0x5A4D {
            return false;
        }
        let Nt = Base + *((Base + 0x3C) as *const u32) as usize;
        let EntryRva = *((Nt + 24 + 16) as *const u32) as usize;
        if EntryRva == 0 {
            return false;
        }
        let Address = Base + EntryRva;
        let mut Saved = [0u8; PatchSize];
        std::ptr::copy_nonoverlapping(Address as *const u8, Saved.as_mut_ptr(), PatchSize);
        let mut Jump = [0u8; PatchSize];
        Jump[0] = 0xFF;
        Jump[1] = 0x25;
        Jump[6..].copy_from_slice(&(entryGate as *const () as usize).to_le_bytes());
        match Original.lock() {
            Ok(mut Slot) => *Slot = Saved,
            Err(_) => return false,
        }
        Entry.store(Address, Ordering::Release);
        if !writeCode(Address, &Jump) {
            return false;
        }
        Holding.store(true, Ordering::Release);
        true
    }
}

pub fn holding() -> bool {
    Holding.load(Ordering::Acquire)
}

pub fn release() {
    if let Ok(mut Flag) = Opened.lock() {
        *Flag = true;
        Signal.notify_all();
    }
}

pub struct Opener;

impl Drop for Opener {
    fn drop(&mut self) {
        release();
    }
}

extern "C" fn waitAtEntry() -> usize {
    if let Ok(mut Flag) = Opened.lock() {
        while !*Flag {
            Flag = match Signal.wait(Flag) {
                Ok(Next) => Next,
                Err(Poisoned) => Poisoned.into_inner(),
            };
        }
    }
    let Address = Entry.load(Ordering::Acquire);
    if let Ok(Saved) = Original.lock() {
        unsafe { writeCode(Address, &*Saved) };
    }
    Holding.store(false, Ordering::Release);
    Address
}

#[unsafe(naked)]
unsafe extern "C" fn entryGate() {
    core::arch::naked_asm!("push rcx", "sub rsp, 32", "call {Wait}", "add rsp, 32", "pop rcx", "jmp rax", Wait = sym waitAtEntry);
}
