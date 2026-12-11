use std::collections::HashSet;
use std::sync::{Mutex, RwLock};

use science_log::{debug as writeDebug, warn as writeWarn};

use crate::addresses::address;
use crate::canvas::engineClass;
use crate::names::{FString, classOf, fnameToString, pathOf};
use crate::objects::{isA, objectsOf};
use crate::raw::{destroyStruct, initializeStruct};
use crate::reflect::{FieldClassOffset, InnerStructOffset, PropertyElementSizeOffset, findPropertyDeep};

type AddRowFn = unsafe extern "system" fn(usize, u64, *const u8);
type RemoveRowFn = unsafe extern "system" fn(usize, u64);
type FindRowFn = unsafe extern "system" fn(usize, u64) -> *mut u8;
type RowNamesFn = unsafe extern "system" fn(usize, *mut RawArray) -> *mut RawArray;
type FreeFn = unsafe extern "system" fn(*mut u8);
type CopyFn = unsafe extern "system" fn(usize, *mut u8, *const u8, i32);
type RefreshFn = unsafe extern "system" fn(usize, bool);
type ReallocFn = unsafe extern "system" fn(*mut u8, usize, u32) -> *mut u8;
type TextToStringFn = unsafe extern "system" fn(*const u8) -> *const FString;

const ArrayInnerOffsets: [usize; 2] = [0x78, 0x70];
const ObjectNameOffset: usize = 0x18;
const ObjectFlagsOffset: usize = 0x08;
const NeedPostLoadFlag: u32 = 0x1000;

#[repr(C)]
pub struct RawArray {
    pub Data: *mut u8,
    pub Num: i32,
    pub Max: i32,
}

unsafe fn native<F: Copy>(Key: &str) -> Option<F> {
    let Address = address(Key);
    if Address == 0 { None } else { Some(unsafe { std::mem::transmute_copy::<usize, F>(&Address) }) }
}

struct Saved {
    Struct: usize,
    Buffer: Vec<u64>,
}

unsafe impl Send for Saved {}

impl Saved {
    fn take(Struct: usize, Source: *const u8) -> Option<Saved> {
        let Size = unsafe { crate::reflect::structSize(Struct) };
        if Struct == 0 || Size == 0 || Source.is_null() {
            return None;
        }
        let mut Buffer = vec![0u64; Size.div_ceil(8) + 1];
        let Memory = Buffer.as_mut_ptr() as *mut u8;
        unsafe {
            initializeStruct(Struct, Memory);
            copyStruct(Struct, Memory, Source);
        }
        Some(Saved { Struct, Buffer })
    }

    fn pointer(&self) -> *const u8 {
        self.Buffer.as_ptr() as *const u8
    }
}

impl Drop for Saved {
    fn drop(&mut self) {
        unsafe { destroyStruct(self.Struct, self.Buffer.as_mut_ptr() as *mut u8) };
    }
}

struct Change {
    Owner: String,
    Path: String,
    Name: u64,
    Table: usize,
    Index: i32,
    Original: Option<Saved>,
    Added: bool,
}

pub type RerunHook = fn(Vec<String>);

static Rerun: Mutex<Option<RerunHook>> = Mutex::new(None);

pub fn setRerun(Hook: RerunHook) {
    if let Ok(mut Slot) = Rerun.lock() {
        *Slot = Some(Hook);
    }
}

static Changes: Mutex<Vec<Change>> = Mutex::new(Vec::new());
static Watched: RwLock<Option<HashSet<u64>>> = RwLock::new(None);

pub unsafe fn copyStruct(Struct: usize, Dest: *mut u8, Source: *const u8) {
    if let Some(Copy) = unsafe { native::<CopyFn>("CopyScriptStruct") }
        && Struct != 0
        && !Dest.is_null()
        && !Source.is_null()
    {
        unsafe { Copy(Struct, Dest, Source, 1) };
    }
}

pub unsafe fn textOf(Pointer: *const u8) -> String {
    let Some(ToString) = (unsafe { native::<TextToStringFn>("TextToString") }) else { return String::new() };
    if Pointer.is_null() {
        return String::new();
    }
    unsafe {
        let Found = ToString(Pointer);
        if Found.is_null() || (*Found).Data.is_null() || (*Found).Num <= 1 {
            return String::new();
        }
        String::from_utf16_lossy(std::slice::from_raw_parts((*Found).Data, ((*Found).Num - 1) as usize))
    }
}

pub fn rowStruct(Table: usize) -> usize {
    if Table == 0 {
        return 0;
    }
    let Class = unsafe { classOf(Table) };
    findPropertyDeep(Class, "RowStruct").map(|Found| unsafe { *((Table + Found.Offset) as *const usize) }).unwrap_or(0)
}

pub fn rowNames(Table: usize) -> Vec<u64> {
    let mut Found = Vec::new();
    let (Some(RowNames), Some(Free)) = (unsafe { (native::<RowNamesFn>("DataTableRowNames"), native::<FreeFn>("FMemoryFree")) }) else { return Found };
    if Table == 0 {
        return Found;
    }
    unsafe {
        let mut Names = RawArray { Data: std::ptr::null_mut(), Num: 0, Max: 0 };
        RowNames(Table, &mut Names);
        for Index in 0..Names.Num.max(0) as usize {
            Found.push(*(Names.Data.add(Index * 8) as *const u64));
        }
        if !Names.Data.is_null() {
            Free(Names.Data);
        }
    }
    Found
}

pub fn findRow(Table: usize, Name: u64) -> *mut u8 {
    let Some(Find) = (unsafe { native::<FindRowFn>("DataTableFindRow") }) else { return std::ptr::null_mut() };
    if Table == 0 {
        return std::ptr::null_mut();
    }
    unsafe { Find(Table, Name) }
}

pub fn isComposite(Table: usize) -> bool {
    isA(Table, engineClass("CompositeTableClass"))
}

fn parentsOf(Composite: usize) -> Vec<usize> {
    let Class = unsafe { classOf(Composite) };
    let Some(Found) = findPropertyDeep(Class, "ParentTables") else { return Vec::new() };
    unsafe {
        let Array = &*((Composite + Found.Offset) as *const RawArray);
        if Array.Data.is_null() {
            return Vec::new();
        }
        (0..Array.Num.max(0) as usize).map(|Index| *(Array.Data.add(Index * 8) as *const usize)).filter(|Parent| *Parent != 0).collect()
    }
}

fn refresh(Tables: &[usize]) {
    let Some(Refresh) = (unsafe { native::<RefreshFn>("CompositeRefresh") }) else { return };
    let Class = engineClass("CompositeTableClass");
    if Class == 0 {
        return;
    }
    for Composite in objectsOf(Class, 4096) {
        if unsafe { *((Composite + ObjectFlagsOffset) as *const u32) } & NeedPostLoadFlag != 0 {
            continue;
        }
        let Parents = parentsOf(Composite);
        if Tables.iter().any(|Table| *Table == Composite || Parents.contains(Table)) {
            unsafe { Refresh(Composite, false) };
            writeDebug(&format!("tables: rebuilt {}", unsafe { fnameToString(Composite + ObjectNameOffset) }));
        }
    }
}

fn watch(Table: usize) {
    let Name = unsafe { *((Table + ObjectNameOffset) as *const u64) };
    if let Ok(mut Set) = Watched.write() {
        Set.get_or_insert_with(HashSet::new).insert(Name);
    }
    keepAlive(Table);
}

static KeptTables: Mutex<Vec<(usize, i32)>> = Mutex::new(Vec::new());

fn keepAlive(Table: usize) {
    if crate::objects::gameInstance() == 0 || !crate::isInGameThread() {
        return;
    }
    let Index = crate::objects::objectIndex(Table).unwrap_or(-1);
    let Ok(mut List) = KeptTables.lock() else { return };
    if List.iter().any(|(Known, KnownIndex)| *Known == Table && *KnownIndex == Index) {
        return;
    }
    if crate::objects::addToRoot(Table) {
        List.retain(|(Known, KnownIndex)| crate::objects::isAlive(*Known, *KnownIndex));
        List.push((Table, Index));
        writeDebug(&format!("tables: {} is kept loaded", unsafe { pathOf(Table) }));
    }
}

static Seen: Mutex<Vec<(String, usize, i32)>> = Mutex::new(Vec::new());

fn remember(Path: &str, Table: usize) {
    let Index = crate::objects::objectIndex(Table).unwrap_or(-1);
    let Ok(mut List) = Seen.lock() else { return };
    if let Some(Old) = List.iter_mut().find(|Item| Item.0 == Path) {
        if Old.1 != Table {
            let Alive = crate::objects::isAlive(Old.1, Old.2);
            let Detail = if Alive {
                format!("still alive as {} (object flags {:#x}, internal {:#x})", unsafe { crate::names::pathOf(Old.1) }, unsafe { *((Old.1 + ObjectFlagsOffset) as *const u32) }, crate::objects::objectFlags(Old.1).unwrap_or(0))
            } else {
                "gone".to_string()
            };
            writeDebug(&format!("tables: {Path} loaded again at {Table:#x}; the copy at {:#x} is {Detail}", Old.1));
        }
        *Old = (Path.to_string(), Table, Index);
    } else {
        List.push((Path.to_string(), Table, Index));
    }
}

pub fn tableLoaded(Object: usize) {
    if Object == 0 {
        return;
    }
    let Name = unsafe { *((Object + ObjectNameOffset) as *const u64) };
    let Wanted = Watched.read().map(|Set| Set.as_ref().map(|Known| Known.contains(&Name)).unwrap_or(false)).unwrap_or(false);
    if !Wanted || !isA(Object, engineClass("DataTableClass")) {
        return;
    }
    let Path = unsafe { pathOf(Object) }.to_ascii_lowercase();
    remember(&Path, Object);
    let mut Owners: Vec<String> = Vec::new();
    if let Ok(mut List) = Changes.lock() {
        for Item in List.iter_mut().filter(|Item| Item.Path == Path) {
            Item.Original = None;
            if !Owners.contains(&Item.Owner) {
                Owners.push(Item.Owner.clone());
            }
        }
    }
    if Owners.is_empty() {
        return;
    }
    writeDebug(&format!("tables: {Path} loaded again; running the table setup of {}", Owners.join(", ")));
    if let Some(Hook) = Rerun.lock().ok().and_then(|Slot| *Slot) {
        Hook(Owners);
    }
}

fn editTarget(Table: usize) -> usize {
    if !isComposite(Table) {
        return Table;
    }
    parentsOf(Table).last().copied().unwrap_or(0)
}

pub fn addRow(Owner: &str, Table: usize, Name: u64, Row: *const u8) -> bool {
    let (Some(AddRow), Some(_)) = (unsafe { (native::<AddRowFn>("DataTableAddRow"), native::<FindRowFn>("DataTableFindRow")) }) else { return false };
    if Table == 0 || Row.is_null() {
        return false;
    }
    let Target = editTarget(Table);
    if Target == 0 {
        writeWarn(&format!("{Owner}: the composite table has no parent table to add rows to"));
        return false;
    }
    let Struct = rowStruct(Target);
    let Path = unsafe { pathOf(Target) }.to_ascii_lowercase();
    let Index = crate::objects::objectIndex(Target).unwrap_or(-1);
    let Known = Changes.lock().map(|List| List.iter().any(|Item| Item.Path == Path && Item.Name == Name && Item.Table == Target)).unwrap_or(false);
    let Original = if Known { None } else { Saved::take(Struct, findRow(Target, Name)) };
    unsafe { AddRow(Target, Name, Row) };
    if findRow(Target, Name).is_null() {
        return false;
    }
    remember(&Path, Target);
    if let Ok(mut List) = Changes.lock() {
        let Kept = List.iter_mut().find(|Item| Item.Owner == Owner && Item.Path == Path && Item.Name == Name).and_then(|Item| if Item.Table == Target { Item.Original.take() } else { None });
        List.retain(|Item| !(Item.Owner == Owner && Item.Path == Path && Item.Name == Name));
        List.push(Change { Owner: Owner.to_string(), Path, Name, Table: Target, Index, Original: Kept.or(Original), Added: true });
    }
    watch(Target);
    refresh(&[Target]);
    true
}

pub fn addedRows() -> Vec<(String, String, String)> {
    let Found: Vec<(String, String, u64)> = Changes.lock().map(|List| List.iter().filter(|Item| Item.Added && Item.Original.is_none()).map(|Item| (Item.Owner.clone(), Item.Path.clone(), Item.Name)).collect()).unwrap_or_default();
    Found.into_iter().map(|(Owner, Path, Name)| (Owner, Path, unsafe { crate::names::fnameToString(&Name as *const u64 as usize) })).collect()
}

pub fn removeRow(Owner: &str, Table: usize, Name: u64) -> bool {
    let Some(RemoveRow) = (unsafe { native::<RemoveRowFn>("DataTableRemoveRow") }) else { return false };
    if Table == 0 {
        return false;
    }
    let Targets: Vec<usize> = if isComposite(Table) { parentsOf(Table) } else { vec![Table] };
    let mut Touched = Vec::new();
    for Target in Targets {
        let Existing = findRow(Target, Name);
        if Existing.is_null() {
            continue;
        }
        let Path = unsafe { pathOf(Target) }.to_ascii_lowercase();
        let Index = crate::objects::objectIndex(Target).unwrap_or(-1);
        let Original = Saved::take(rowStruct(Target), Existing);
        unsafe { RemoveRow(Target, Name) };
        remember(&Path, Target);
        if let Ok(mut List) = Changes.lock() {
            List.retain(|Item| !(Item.Owner == Owner && Item.Path == Path && Item.Name == Name));
            List.push(Change { Owner: Owner.to_string(), Path, Name, Table: Target, Index, Original, Added: false });
        }
        watch(Target);
        Touched.push(Target);
    }
    if Touched.is_empty() {
        return false;
    }
    refresh(&Touched);
    true
}

pub fn removeOwner(Owner: &str) -> usize {
    let (Some(AddRow), Some(RemoveRow)) = (unsafe { (native::<AddRowFn>("DataTableAddRow"), native::<RemoveRowFn>("DataTableRemoveRow")) }) else { return 0 };
    let Taken: Vec<Change> = match Changes.lock() {
        Ok(mut List) => {
            let (Mine, Rest): (Vec<Change>, Vec<Change>) = std::mem::take(&mut *List).into_iter().partition(|Item| Item.Owner == Owner);
            *List = Rest;
            Mine
        }
        Err(_) => return 0,
    };
    let mut Touched = Vec::new();
    for Item in Taken.iter().rev() {
        let Table = Item.Table;
        if !crate::objects::isAlive(Table, Item.Index) {
            continue;
        }
        unsafe {
            if Item.Added {
                RemoveRow(Table, Item.Name);
            }
            if let Some(Original) = &Item.Original
                && Original.Struct == rowStruct(Table)
            {
                AddRow(Table, Item.Name, Original.pointer());
            }
        }
        if !Touched.contains(&Table) {
            Touched.push(Table);
        }
    }
    if !Touched.is_empty() {
        refresh(&Touched);
    }
    Taken.len()
}

pub struct Inner {
    pub Struct: usize,
    pub Size: usize,
    pub TypeName: String,
}

fn looksLikeField(Pointer: usize) -> Option<String> {
    if Pointer < 0x10000 || Pointer % 8 != 0 {
        return None;
    }
    let Class = unsafe { *((Pointer + FieldClassOffset) as *const usize) };
    if Class < 0x10000 || Class % 8 != 0 {
        return None;
    }
    let Name = unsafe { fnameToString(Class) };
    if Name.ends_with("Property") { Some(Name) } else { None }
}

fn arrayInner(Field: usize) -> Option<(usize, String)> {
    ArrayInnerOffsets.iter().find_map(|Offset| {
        let Candidate = unsafe { *((Field + Offset) as *const usize) };
        looksLikeField(Candidate).map(|Name| (Candidate, Name))
    })
}

pub fn innerOf(Struct: usize, Name: &str) -> Option<Inner> {
    let Found = findPropertyDeep(Struct, Name)?;
    match Found.TypeName.as_str() {
        "StructProperty" => Some(Inner { Struct: unsafe { *((Found.Field + InnerStructOffset) as *const usize) }, Size: Found.Size, TypeName: Found.TypeName }),
        "ArrayProperty" => {
            let (Field, TypeName) = arrayInner(Found.Field)?;
            let Size = unsafe { *((Field + PropertyElementSizeOffset) as *const i32) }.max(0) as usize;
            let Struct = if TypeName == "StructProperty" { unsafe { *((Field + InnerStructOffset) as *const usize) } } else { 0 };
            Some(Inner { Struct, Size, TypeName })
        }
        _ => None,
    }
}

pub unsafe fn arrayResize(Struct: usize, Name: &str, Container: *mut u8, Count: usize) -> *mut u8 {
    let (Some(Realloc), Some(Free)) = (unsafe { (native::<ReallocFn>("MemoryRealloc"), native::<FreeFn>("FMemoryFree")) }) else { return std::ptr::null_mut() };
    let Some(Found) = findPropertyDeep(Struct, Name) else { return std::ptr::null_mut() };
    if Found.TypeName != "ArrayProperty" || Container.is_null() {
        return std::ptr::null_mut();
    }
    let Some(Element) = innerOf(Struct, Name) else { return std::ptr::null_mut() };
    if Element.Size == 0 {
        return std::ptr::null_mut();
    }
    unsafe {
        let Array = &mut *(Container.add(Found.Offset) as *mut RawArray);
        let Old = Array.Num.max(0) as usize;
        for Index in Count..Old {
            let At = Array.Data.add(Index * Element.Size);
            if Element.Struct != 0 {
                destroyStruct(Element.Struct, At);
            } else if Element.TypeName == "StrProperty" {
                let Text = &mut *(At as *mut FString);
                if !Text.Data.is_null() {
                    Free(Text.Data as *mut u8);
                }
            }
        }
        if Count > Array.Max.max(0) as usize {
            let Grown = Realloc(Array.Data, Count * Element.Size, 0);
            if Grown.is_null() {
                return std::ptr::null_mut();
            }
            Array.Data = Grown;
            Array.Max = Count as i32;
        }
        for Index in Old..Count {
            let At = Array.Data.add(Index * Element.Size);
            std::ptr::write_bytes(At, 0, Element.Size);
            if Element.Struct != 0 {
                initializeStruct(Element.Struct, At);
            }
        }
        Array.Num = Count as i32;
        Array.Data
    }
}
