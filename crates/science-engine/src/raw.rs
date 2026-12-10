use crate::addresses::address;
use crate::canvas::{engineClass, findObject};
use crate::names::{FString, WideText, classOf, makeFName};

type FindFunctionFn = unsafe extern "system" fn(usize, u64, i32) -> usize;
type StructFn = unsafe extern "system" fn(usize, *mut u8, i32);
type ProcessEventFn = unsafe extern "system" fn(usize, usize, *mut u8);
type MallocFn = unsafe extern "system" fn(usize, u32) -> *mut u8;
type TextFromStringFn = unsafe extern "system" fn(*mut u8, *const FString) -> *mut u8;

const IncludeSuper: i32 = 1;

unsafe fn native<F: Copy>(Key: &str) -> Option<F> {
    let Address = address(Key);
    if Address == 0 { None } else { Some(unsafe { std::mem::transmute_copy::<usize, F>(&Address) }) }
}

pub fn classByPath(Path: &str) -> usize {
    if Path.trim().is_empty() {
        return engineClass("ObjectClass");
    }
    findObject(engineClass("ClassClass"), Path.trim())
}

pub fn findFunction(Object: usize, Name: &str) -> usize {
    let Some(Find) = (unsafe { native::<FindFunctionFn>("FindFunctionByName") }) else { return 0 };
    if Object == 0 {
        return 0;
    }
    let Class = unsafe { classOf(Object) };
    unsafe { Find(Class, makeFName(Name), IncludeSuper) }
}

fn isScriptStruct(Struct: usize) -> bool {
    let ScriptStruct = engineClass("ScriptStructClass");
    ScriptStruct != 0 && unsafe { classOf(Struct) } == ScriptStruct
}

pub unsafe fn initializeStruct(Struct: usize, Memory: *mut u8) {
    let Key = if isScriptStruct(Struct) { "InitializeStruct" } else { "StructInitialize" };
    if let Some(Run) = unsafe { native::<StructFn>(Key) } {
        unsafe { Run(Struct, Memory, 1) };
    }
}

pub unsafe fn destroyStruct(Struct: usize, Memory: *mut u8) {
    if let Some(Run) = unsafe { native::<StructFn>("StructDestroy") } {
        unsafe { Run(Struct, Memory, 1) };
    }
}

pub unsafe fn callFunction(Object: usize, Function: usize, Params: *mut u8) {
    if let Some(Run) = unsafe { native::<ProcessEventFn>("ProcessEvent") }
        && Object != 0
        && Function != 0
    {
        unsafe { Run(Object, Function, Params) };
    }
}

pub unsafe fn writeString(Value: &str, Out: *mut u8) {
    let Some(Malloc) = (unsafe { native::<MallocFn>("MemoryMalloc") }) else { return };
    let Wide: Vec<u16> = Value.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let Data = Malloc(Wide.len() * 2, 0) as *mut u16;
        if Data.is_null() {
            return;
        }
        std::ptr::copy_nonoverlapping(Wide.as_ptr(), Data, Wide.len());
        *(Out as *mut FString) = FString { Data, Num: Wide.len() as i32, Max: Wide.len() as i32 };
    }
}

pub unsafe fn writeText(Value: &str, Out: *mut u8) {
    let Some(Make) = (unsafe { native::<TextFromStringFn>("TextFromString") }) else { return };
    let Wide = WideText::new(Value);
    unsafe { Make(Out, Wide.string()) };
}
