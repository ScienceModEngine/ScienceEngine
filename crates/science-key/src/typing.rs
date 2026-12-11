use std::sync::atomic::{AtomicI32, Ordering};

type FocusedFn = unsafe extern "system" fn(usize, *mut [usize; 2]) -> *mut [usize; 2];
type TypeFn = unsafe extern "system" fn(usize, *mut u64) -> *mut u64;
type ReleaseFn = unsafe extern "system" fn(usize);
type DeleteFn = unsafe extern "system" fn(usize, u32) -> usize;

const SharedCountOffset: usize = 8;
const WeakCountOffset: usize = 12;

unsafe fn release(Controller: usize) {
    if Controller == 0 {
        return;
    }
    unsafe {
        let Shared = &*((Controller + SharedCountOffset) as *const AtomicI32);
        if Shared.fetch_sub(1, Ordering::AcqRel) != 1 {
            return;
        }
        let Table = *(Controller as *const usize);
        let Destroy: ReleaseFn = std::mem::transmute(*(Table as *const usize));
        Destroy(Controller);
        let Weak = &*((Controller + WeakCountOffset) as *const AtomicI32);
        if Weak.fetch_sub(1, Ordering::AcqRel) == 1 {
            let Delete: DeleteFn = std::mem::transmute(*((Table + 8) as *const usize));
            Delete(Controller, 1);
        }
    }
}

pub fn textFocused() -> bool {
    let (Holder, Focused, TypeOf) = (science_engine::address("SlateApplication"), science_engine::address("SlateKeyboardFocus"), science_engine::address("SlateWidgetType"));
    if Holder == 0 || Focused == 0 || TypeOf == 0 {
        return false;
    }
    let (Focused, TypeOf) = unsafe { (std::mem::transmute::<usize, FocusedFn>(Focused), std::mem::transmute::<usize, TypeFn>(TypeOf)) };
    let Application = unsafe { *(Holder as *const usize) };
    if Application == 0 {
        return false;
    }
    let mut Widget = [0usize; 2];
    unsafe { Focused(Application, &mut Widget) };
    if Widget[0] == 0 {
        unsafe { release(Widget[1]) };
        return false;
    }
    let mut Name = 0u64;
    unsafe { TypeOf(Widget[0], &mut Name) };
    let Kind = unsafe { science_engine::fnameToString(&Name as *const u64 as usize) };
    unsafe { release(Widget[1]) };
    Kind.contains("EditableText")
}
