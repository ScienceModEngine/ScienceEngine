use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use science_log::{debug as writeDebug, warn as writeWarn};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::{D3D12_COMMAND_LIST_TYPE_DIRECT, D3D12_COMMAND_QUEUE_DESC, ID3D12CommandQueue, ID3D12Device, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_ALPHA_MODE_UNSPECIFIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIFactory2, IDXGISwapChain3};
use windows::core::{IUnknown, Interface};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(Name: *const u16) -> *mut c_void;
    fn LoadLibraryW(Name: *const u16) -> *mut c_void;
    fn GetProcAddress(Module: *mut c_void, Name: *const u8) -> *mut c_void;
    fn VirtualProtect(Address: *mut c_void, Size: usize, Protection: u32, Previous: *mut u32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowExW(ExStyle: u32, Class: *const u16, Title: *const u16, Style: u32, X: i32, Y: i32, Width: i32, Height: i32, Parent: *mut c_void, Menu: *mut c_void, Instance: *mut c_void, Param: *mut c_void) -> *mut c_void;
    fn DestroyWindow(Window: *mut c_void) -> i32;
}

type FactoryFn = unsafe extern "system" fn(*const windows::core::GUID, *mut *mut c_void) -> i32;
type PresentFn = unsafe extern "system" fn(*mut c_void, u32, u32) -> i32;
type Present1Fn = unsafe extern "system" fn(*mut c_void, u32, u32, *const c_void) -> i32;

const PresentSlot: usize = 8;
const Present1Slot: usize = 22;
const TestFlag: u32 = 0x1;

static Installed: AtomicBool = AtomicBool::new(false);
static Active: AtomicBool = AtomicBool::new(false);
static PresentOriginal: AtomicUsize = AtomicUsize::new(0);
static Present1Original: AtomicUsize = AtomicUsize::new(0);

pub fn setActive(On: bool) {
    Active.store(On, Ordering::Release);
}

fn wide(Text: &str) -> Vec<u16> {
    Text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn apply(Raw: *mut c_void, Flags: u32) {
    if !Active.load(Ordering::Acquire) || Flags & TestFlag != 0 || Raw.is_null() {
        return;
    }
    let Some(Unknown) = (unsafe { IUnknown::from_raw_borrowed(&Raw) }) else { return };
    let Ok(Swap) = Unknown.cast::<IDXGISwapChain3>() else { return };
    let Back: Option<ID3D12Resource> = unsafe { Swap.GetBuffer(Swap.GetCurrentBackBufferIndex()) }.ok();
    if let Some(Back) = Back {
        crate::targets::applyEffects(&Back);
    }
}

unsafe extern "system" fn present(This: *mut c_void, Interval: u32, Flags: u32) -> i32 {
    apply(This, Flags);
    let Original: PresentFn = unsafe { std::mem::transmute(PresentOriginal.load(Ordering::Acquire)) };
    unsafe { Original(This, Interval, Flags) }
}

unsafe extern "system" fn present1(This: *mut c_void, Interval: u32, Flags: u32, Parameters: *const c_void) -> i32 {
    apply(This, Flags);
    let Original: Present1Fn = unsafe { std::mem::transmute(Present1Original.load(Ordering::Acquire)) };
    unsafe { Original(This, Interval, Flags, Parameters) }
}

unsafe fn patch(Table: *mut usize, Slot: usize, Replacement: usize, Saved: &AtomicUsize) -> bool {
    unsafe {
        let Entry = Table.add(Slot);
        if *Entry == Replacement {
            return true;
        }
        let mut Previous = 0u32;
        if VirtualProtect(Entry as *mut c_void, 8, 0x04, &mut Previous) == 0 {
            return false;
        }
        Saved.store(*Entry, Ordering::Release);
        *Entry = Replacement;
        VirtualProtect(Entry as *mut c_void, 8, Previous, &mut Previous);
        true
    }
}

fn hook(Device: &ID3D12Device) -> Result<(), String> {
    let Name = wide("dxgi.dll");
    let mut Module = unsafe { GetModuleHandleW(Name.as_ptr()) };
    if Module.is_null() {
        Module = unsafe { LoadLibraryW(Name.as_ptr()) };
    }
    let Address = if Module.is_null() { std::ptr::null_mut() } else { unsafe { GetProcAddress(Module, c"CreateDXGIFactory1".as_ptr() as *const u8) } };
    if Address.is_null() {
        return Err("CreateDXGIFactory1 was not found".into());
    }
    let Create: FactoryFn = unsafe { std::mem::transmute(Address) };
    let mut Raw: *mut c_void = std::ptr::null_mut();
    if unsafe { Create(&IDXGIFactory2::IID, &mut Raw) } < 0 || Raw.is_null() {
        return Err("no DXGI factory".into());
    }
    let Factory = unsafe { IDXGIFactory2::from_raw(Raw) };
    let Queue: ID3D12CommandQueue = unsafe { Device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() }) }.map_err(|Problem| format!("command queue: {Problem}"))?;
    let (Class, Title) = (wide("STATIC"), wide("SCIENCE! effects"));
    let Window = unsafe { CreateWindowExW(0, Class.as_ptr(), Title.as_ptr(), 0x00CF_0000, 0, 0, 64, 64, std::ptr::null_mut(), std::ptr::null_mut(), GetModuleHandleW(std::ptr::null()), std::ptr::null_mut()) };
    if Window.is_null() {
        return Err("no window for the probe swap chain".into());
    }
    let Desc = DXGI_SWAP_CHAIN_DESC1 {
        Width: 64,
        Height: 64,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        Stereo: false.into(),
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
        BufferCount: 2,
        Scaling: DXGI_SCALING_STRETCH,
        SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
        AlphaMode: DXGI_ALPHA_MODE_UNSPECIFIED,
        Flags: 0,
    };
    let Made = unsafe { Factory.CreateSwapChainForHwnd(&Queue, HWND(Window), &Desc, None, None) };
    let Result = match Made {
        Ok(Swap) => {
            let Table = unsafe { *(Swap.as_raw() as *const *mut usize) };
            let Done = unsafe { patch(Table, PresentSlot, present as *const () as usize, &PresentOriginal) && patch(Table, Present1Slot, present1 as *const () as usize, &Present1Original) };
            drop(Swap);
            if Done { Ok(()) } else { Err("the swap chain could not be hooked".into()) }
        }
        Err(Problem) => Err(format!("probe swap chain: {Problem}")),
    };
    unsafe { DestroyWindow(Window) };
    Result
}

pub fn install(Device: &ID3D12Device) {
    if Installed.swap(true, Ordering::AcqRel) {
        return;
    }
    match hook(Device) {
        Ok(()) => writeDebug("shaders: full-screen effects hooked into the game's present"),
        Err(Problem) => writeWarn(&format!("shaders: full-screen effects are off: {Problem}")),
    }
}
