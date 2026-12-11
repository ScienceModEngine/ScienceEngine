use crate::abi::{self, FieldEntry};
use crate::engine::{Object, gameplayStatics};
use crate::link;

pub use crate::engine::{hook, imageBase, isGameThread, makeName, nameText, native, readString, runOnGameThread, structSize, symbol};

const TransientPackage: &str = "/Engine/Transient";
const PointerSize: usize = std::mem::size_of::<usize>();

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub Name: String,
    pub Type: String,
    pub Offset: usize,
    pub Size: usize,
    pub ArrayDim: u32,
    pub Flags: u64,
    pub BitMask: u8,
    pub Pointer: usize,
}

pub fn fields(Struct: Object) -> Vec<Field> {
    let Some(Link) = link() else { return Vec::new() };
    let Count = unsafe { (Link.Table.fieldList)(Struct.0, std::ptr::null_mut(), 0) };
    let mut Raw = vec![FieldEntry::empty(); Count];
    let Filled = unsafe { (Link.Table.fieldList)(Struct.0, Raw.as_mut_ptr(), Raw.len()) }.min(Raw.len());
    Raw.truncate(Filled);
    Raw.into_iter()
        .map(|Entry| Field { Name: nameText(Entry.Name), Type: nameText(Entry.Type), Offset: Entry.Offset, Size: Entry.Size, ArrayDim: Entry.ArrayDim, Flags: Entry.Flags, BitMask: Entry.BitMask, Pointer: Entry.Field })
        .collect()
}

pub fn allFields(Struct: Object) -> Vec<Field> {
    let mut List = Vec::new();
    let mut Current = Some(Struct);
    while let Some(Found) = Current {
        List.extend(fields(Found));
        Current = superOf(Found);
    }
    List
}

pub fn children(Struct: Object) -> Vec<Object> {
    let Some(Link) = link() else { return Vec::new() };
    let Count = unsafe { (Link.Table.childList)(Struct.0, std::ptr::null_mut(), 0) };
    let mut Raw = vec![0usize; Count];
    let Filled = unsafe { (Link.Table.childList)(Struct.0, Raw.as_mut_ptr(), Raw.len()) }.min(Raw.len());
    Raw.truncate(Filled);
    Raw.into_iter().filter(|Found| *Found != 0).map(Object).collect()
}

pub fn functions(Class: Object) -> Vec<Object> {
    children(Class).into_iter().filter(|Found| Found.className().ends_with("Function")).collect()
}

pub fn allFunctions(Class: Object) -> Vec<Object> {
    let mut List = Vec::new();
    let mut Current = Some(Class);
    while let Some(Found) = Current {
        List.extend(functions(Found));
        Current = superOf(Found);
    }
    List
}

fn linked(Target: Object, What: u32) -> Option<Object> {
    let Found = link().map(|Link| unsafe { (Link.Table.objectLink)(Target.0, What) }).unwrap_or(0);
    if Found == 0 { None } else { Some(Object(Found)) }
}

pub fn superOf(Struct: Object) -> Option<Object> {
    linked(Struct, abi::ObjectLinkSuper)
}

pub fn isAlive(Target: Object) -> bool {
    Target.0 != 0 && linked(Target, abi::ObjectLinkAlive).is_some()
}

pub unsafe fn read<T: Copy>(Address: usize) -> T {
    unsafe { std::ptr::read_unaligned(Address as *const T) }
}

pub unsafe fn write<T: Copy>(Address: usize, Value: T) {
    unsafe { std::ptr::write_unaligned(Address as *mut T, Value) }
}

pub unsafe fn patch(Address: usize, Bytes: &[u8]) -> bool {
    link().map(|Link| unsafe { (Link.Table.patchMemory)(Address, Bytes.as_ptr(), Bytes.len()) }).unwrap_or(false)
}

pub unsafe fn vtable(Target: Object) -> usize {
    if Target.0 == 0 { 0 } else { unsafe { read::<usize>(Target.0) } }
}

pub unsafe fn virtualAt(Target: Object, Slot: usize) -> usize {
    let Table = unsafe { vtable(Target) };
    if Table == 0 { 0 } else { unsafe { read::<usize>(Table + Slot * PointerSize) } }
}

pub unsafe fn replaceVirtual(Target: Object, Slot: usize, Replacement: usize) -> Option<usize> {
    let Table = unsafe { vtable(Target) };
    if Table == 0 || Replacement == 0 {
        return None;
    }
    let Address = Table + Slot * PointerSize;
    let Previous = unsafe { read::<usize>(Address) };
    if unsafe { patch(Address, &Replacement.to_le_bytes()) } { Some(Previous) } else { None }
}

pub unsafe fn call(Target: Object, Function: Object, Params: *mut u8) -> bool {
    if !isAlive(Target) || !isAlive(Function) {
        return false;
    }
    link().map(|Link| unsafe { (Link.Table.callFunction)(Target.0, Function.0, Params) }).is_some()
}

pub unsafe fn global(Name: &str) -> Option<usize> {
    let Address = symbol(Name)?;
    let Value = unsafe { read::<usize>(Address) };
    if Value == 0 { None } else { Some(Value) }
}

pub fn create(Class: Object, Outer: Option<Object>) -> Option<Object> {
    let Holder = Outer.or_else(|| Object::find(TransientPackage))?;
    gameplayStatics()?
        .call("SpawnObject", |Arguments| {
            Arguments.setObject("ObjectClass", Class);
            Arguments.setObject("Outer", Holder);
        })?
        .getObject("ReturnValue")
}
