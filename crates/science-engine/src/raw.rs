use crate::addresses::address;
use crate::canvas::{engineClass, findObject};
use crate::names::{FString, WideText, classOf, makeFName};
use crate::reflect::{Property, findPropertyDeep};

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

pub fn currentWorld() -> usize {
    let At = address("GWorld");
    if At == 0 { 0 } else { unsafe { *(At as *const usize) } }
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

pub struct ParamBlock {
    Function: usize,
    Buffer: Vec<u64>,
}

impl ParamBlock {
    pub fn new(Function: usize) -> ParamBlock {
        let Size = unsafe { crate::reflect::structSize(Function) }.max(8);
        let mut Buffer = vec![0u64; Size.div_ceil(8) + 1];
        unsafe { initializeStruct(Function, Buffer.as_mut_ptr() as *mut u8) };
        ParamBlock { Function, Buffer }
    }

    pub fn pointer(&mut self) -> *mut u8 {
        self.Buffer.as_mut_ptr() as *mut u8
    }

    fn slot(&mut self, Name: &str) -> Option<(*mut u8, Property)> {
        let Found = findPropertyDeep(self.Function, Name)?;
        Some((unsafe { self.pointer().add(Found.Offset) }, Found))
    }

    pub fn setPointer(&mut self, Name: &str, Value: usize) {
        if let Some((Slot, _)) = self.slot(Name) {
            unsafe { *(Slot as *mut usize) = Value };
        }
    }

    pub fn setFloat(&mut self, Name: &str, Value: f32) {
        if let Some((Slot, Found)) = self.slot(Name) {
            unsafe {
                if Found.Size >= 8 { *(Slot as *mut f64) = Value as f64 } else { *(Slot as *mut f32) = Value }
            }
        }
    }

    pub fn setPair(&mut self, Name: &str, First: f32, Second: f32) {
        if let Some((Slot, Found)) = self.slot(Name) {
            unsafe {
                if Found.Size >= 16 {
                    *(Slot as *mut [f64; 2]) = [First as f64, Second as f64];
                } else {
                    *(Slot as *mut [f32; 2]) = [First, Second];
                }
            }
        }
    }

    pub fn setColor(&mut self, Name: &str, Value: [f32; 4]) {
        if let Some((Slot, _)) = self.slot(Name) {
            unsafe { *(Slot as *mut [f32; 4]) = Value };
        }
    }

    pub fn setInt(&mut self, Name: &str, Value: i32) {
        if let Some((Slot, _)) = self.slot(Name) {
            unsafe { *(Slot as *mut i32) = Value };
        }
    }

    pub fn setByte(&mut self, Name: &str, Value: u8) {
        if let Some((Slot, _)) = self.slot(Name) {
            unsafe { *Slot = Value };
        }
    }

    pub fn setName(&mut self, Name: &str, Value: &str) {
        if let Some((Slot, _)) = self.slot(Name) {
            unsafe { *(Slot as *mut u64) = makeFName(Value) };
        }
    }

    pub fn getString(&mut self, Name: &str) -> String {
        self.slot(Name).map(|(Slot, _)| unsafe { crate::names::readString(Slot as *const crate::names::FString) }).unwrap_or_default()
    }

    pub fn getPointer(&mut self, Name: &str) -> usize {
        self.slot(Name).map(|(Slot, _)| unsafe { *(Slot as *const usize) }).unwrap_or(0)
    }

    pub fn call(&mut self, Object: usize) {
        let Pointer = self.pointer();
        unsafe { callFunction(Object, self.Function, Pointer) };
    }
}

impl Drop for ParamBlock {
    fn drop(&mut self) {
        let Pointer = self.Buffer.as_mut_ptr() as *mut u8;
        unsafe { destroyStruct(self.Function, Pointer) };
    }
}

pub fn callNamed(Object: usize, Name: &str, Fill: impl FnOnce(&mut ParamBlock)) -> Option<ParamBlock> {
    let Function = findFunction(Object, Name);
    if Object == 0 || Function == 0 {
        return None;
    }
    let mut Block = ParamBlock::new(Function);
    Fill(&mut Block);
    Block.call(Object);
    Some(Block)
}

pub fn createMaterialInstance(Parent: usize, Outer: usize) -> usize {
    let Library = crate::canvas::findObject(classByPath(""), "/Script/Engine.Default__KismetMaterialLibrary");
    callNamed(Library, "CreateDynamicMaterialInstance", |Block| {
        Block.setPointer("WorldContextObject", Outer);
        Block.setPointer("Parent", Parent);
    })
    .map(|mut Block| Block.getPointer("ReturnValue"))
    .unwrap_or(0)
}

pub fn setMaterialScalar(Instance: usize, Name: &str, Value: f32) {
    callNamed(Instance, "SetScalarParameterValue", |Block| {
        Block.setName("ParameterName", Name);
        Block.setFloat("Value", Value);
    });
}

pub fn setMaterialVector(Instance: usize, Name: &str, Value: [f32; 4]) {
    callNamed(Instance, "SetVectorParameterValue", |Block| {
        Block.setName("ParameterName", Name);
        Block.setColor("Value", Value);
    });
}

pub fn setMaterialTexture(Instance: usize, Name: &str, Texture: usize) {
    callNamed(Instance, "SetTextureParameterValue", |Block| {
        Block.setName("ParameterName", Name);
        Block.setPointer("Value", Texture);
    });
}
