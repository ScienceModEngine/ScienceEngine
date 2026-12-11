use crate::abi::{PropertyInfo, Text};
use crate::engine::{Object, Property, makeName, nameText, property, readString, readText, structSize};
use crate::link;

pub fn textAt(Pointer: *const u8) -> String {
    let Some(Link) = link() else { return String::new() };
    if Pointer.is_null() {
        return String::new();
    }
    readText(|Out, Capacity| unsafe { (Link.Table.textValue)(Pointer, Out, Capacity) })
}

pub struct Inner {
    pub Struct: Option<Object>,
    pub Size: usize,
    pub TypeName: String,
}

pub fn inner(Struct: usize, Name: &str) -> Option<Inner> {
    let Link = link()?;
    let mut Info = PropertyInfo::empty();
    let Found = unsafe { (Link.Table.propertyInner)(Struct, Text::from(Name), &mut Info) };
    if Info.Size == 0 {
        return None;
    }
    Some(Inner { Struct: if Found == 0 { None } else { Some(Object(Found)) }, Size: Info.Size, TypeName: Info.typeName() })
}

pub struct Value {
    Struct: usize,
    Pointer: *mut u8,
    Buffer: Option<Vec<u64>>,
}

unsafe impl Send for Value {}

impl Value {
    pub fn new(Struct: Object) -> Value {
        let Size = structSize(Struct.0).max(8);
        let mut Buffer = vec![0u64; Size.div_ceil(8) + 1];
        let Pointer = Buffer.as_mut_ptr() as *mut u8;
        if let Some(Link) = link() {
            unsafe { (Link.Table.initStruct)(Struct.0, Pointer) };
        }
        Value { Struct: Struct.0, Pointer, Buffer: Some(Buffer) }
    }

    pub fn copyOf(Struct: Object, Source: *const u8) -> Value {
        let Made = Value::new(Struct);
        if let Some(Link) = link()
            && !Source.is_null()
        {
            unsafe { (Link.Table.copyStruct)(Struct.0, Made.Pointer, Source) };
        }
        Made
    }

    pub unsafe fn at(Struct: Object, Pointer: *mut u8) -> Value {
        Value { Struct: Struct.0, Pointer, Buffer: None }
    }

    pub fn copy(&self) -> Value {
        Value::copyOf(Object(self.Struct), self.Pointer)
    }

    pub fn copyFrom(&mut self, Source: &Value) -> bool {
        let Some(Link) = link() else { return false };
        if Source.Struct != self.Struct {
            return false;
        }
        unsafe { (Link.Table.copyStruct)(self.Struct, self.Pointer, Source.Pointer) };
        true
    }

    pub fn structType(&self) -> Object {
        Object(self.Struct)
    }

    pub fn pointer(&self) -> *mut u8 {
        self.Pointer
    }

    pub fn isOwned(&self) -> bool {
        self.Buffer.is_some()
    }

    pub fn has(&self, Name: &str) -> bool {
        property(self.Struct, Name).is_some()
    }

    pub fn slot(&self, Name: &str) -> Option<(*mut u8, Property)> {
        let Found = property(self.Struct, Name)?;
        Some((unsafe { self.Pointer.add(Found.Offset) }, Found))
    }

    pub fn get<T: Copy>(&self, Name: &str) -> Option<T> {
        let (Pointer, Found) = self.slot(Name)?;
        if Found.Size < std::mem::size_of::<T>() {
            return None;
        }
        Some(unsafe { std::ptr::read_unaligned(Pointer as *const T) })
    }

    pub fn set<T: Copy>(&mut self, Name: &str, Value: T) -> bool {
        let Some((Pointer, Found)) = self.slot(Name) else { return false };
        if Found.Size < std::mem::size_of::<T>() {
            return false;
        }
        unsafe { std::ptr::write_unaligned(Pointer as *mut T, Value) };
        true
    }

    pub fn setNumber(&mut self, Name: &str, Number: f64) -> bool {
        let Some((_, Found)) = self.slot(Name) else { return false };
        match Found.TypeName.as_str() {
            "DoubleProperty" => self.set::<f64>(Name, Number),
            "FloatProperty" => self.set::<f32>(Name, Number as f32),
            "IntProperty" => self.set::<i32>(Name, Number.round() as i32),
            "Int64Property" => self.set::<i64>(Name, Number.round() as i64),
            "UInt32Property" => self.set::<u32>(Name, Number.max(0.0).round() as u32),
            "Int16Property" => self.set::<i16>(Name, Number.round() as i16),
            "ByteProperty" | "EnumProperty" if Found.Size == 1 => self.set::<u8>(Name, Number.clamp(0.0, 255.0) as u8),
            _ => false,
        }
    }

    pub fn setAsset(&mut self, Name: &str, Path: &str) -> bool {
        let Some((_, Found)) = self.slot(Name) else { return false };
        if Found.TypeName.starts_with("Soft") {
            return crate::items::setSoftPath(self, Name, Path);
        }
        if Path.is_empty() {
            return self.setObject(Name, None);
        }
        let Loaded = if Path.ends_with("_C") { crate::world::classOf(Path) } else { Object::find(Path).or_else(|| Object::load("", Path)) };
        Loaded.is_some() && self.setObject(Name, Loaded)
    }

    pub fn setHandles(&mut self, Name: &str, Rows: &[&str]) -> bool {
        let Some(mut Handles) = self.list(Name) else { return false };
        if !Handles.resize(Rows.len()) {
            return false;
        }
        for (Index, Row) in Rows.iter().enumerate() {
            if let Some(mut Handle) = Handles.element(Index) {
                Handle.setName("RowName", Row);
            }
        }
        true
    }

    pub fn getBool(&self, Name: &str) -> Option<bool> {
        let (Pointer, Found) = self.slot(Name)?;
        Some(unsafe { *Pointer } & Found.BitMask != 0)
    }

    pub fn setBool(&mut self, Name: &str, Value: bool) -> bool {
        let Some((Pointer, Found)) = self.slot(Name) else { return false };
        unsafe { *Pointer = if Value { *Pointer | Found.BitMask } else { *Pointer & !Found.BitMask } };
        true
    }

    pub fn getName(&self, Name: &str) -> Option<String> {
        let (_, Found) = self.slot(Name)?;
        if Found.TypeName != "NameProperty" {
            return None;
        }
        Some(nameText(self.get::<u64>(Name)?))
    }

    pub fn setName(&mut self, Name: &str, Value: &str) -> bool {
        self.set::<u64>(Name, makeName(Value))
    }

    pub fn getString(&self, Name: &str) -> Option<String> {
        let (Pointer, _) = self.slot(Name)?;
        Some(unsafe { readString(Pointer) })
    }

    pub fn setString(&mut self, Name: &str, Value: &str) -> bool {
        let Some((Pointer, _)) = self.slot(Name) else { return false };
        let Some(Link) = link() else { return false };
        unsafe { (Link.Table.makeString)(Text::from(Value), Pointer) };
        true
    }

    pub fn getText(&self, Name: &str) -> Option<String> {
        let (Pointer, _) = self.slot(Name)?;
        Some(textAt(Pointer))
    }

    pub fn setText(&mut self, Name: &str, Value: &str) -> bool {
        let Some((Pointer, _)) = self.slot(Name) else { return false };
        let Some(Link) = link() else { return false };
        unsafe { (Link.Table.makeText)(Text::from(Value), Pointer) };
        true
    }

    pub fn getObject(&self, Name: &str) -> Option<Object> {
        let Found = self.get::<usize>(Name)?;
        if Found == 0 { None } else { Some(Object(Found)) }
    }

    pub fn setObject(&mut self, Name: &str, Value: Option<Object>) -> bool {
        self.set::<usize>(Name, Value.map(|Found| Found.0).unwrap_or(0))
    }

    pub fn field(&self, Name: &str) -> Option<Value> {
        let (Pointer, Found) = self.slot(Name)?;
        if Found.TypeName != "StructProperty" {
            return None;
        }
        let Nested = inner(self.Struct, Name)?.Struct?;
        Some(unsafe { Value::at(Nested, Pointer) })
    }

    pub fn list(&self, Name: &str) -> Option<List> {
        let Found = property(self.Struct, Name)?;
        if Found.TypeName != "ArrayProperty" {
            return None;
        }
        let Element = inner(self.Struct, Name)?;
        Some(List { Owner: self.Struct, Name: Name.to_string(), Container: self.Pointer, Offset: Found.Offset, Element })
    }

    pub fn rowName(&self, Name: &str) -> Option<String> {
        self.field(Name)?.getName("RowName")
    }

    pub fn setRowName(&mut self, Name: &str, Row: &str) -> bool {
        self.field(Name).map(|mut Handle| Handle.setName("RowName", Row)).unwrap_or(false)
    }
}

impl Drop for Value {
    fn drop(&mut self) {
        if self.Buffer.is_some()
            && let Some(Link) = link()
        {
            unsafe { (Link.Table.destroyStruct)(self.Struct, self.Pointer) };
        }
    }
}

pub struct List {
    Owner: usize,
    Name: String,
    Container: *mut u8,
    Offset: usize,
    Element: Inner,
}

impl List {
    pub fn of(Target: Object, Name: &str) -> Option<List> {
        let Class = Target.class()?;
        let Found = property(Class.0, Name)?;
        if Found.TypeName != "ArrayProperty" {
            return None;
        }
        let Element = inner(Class.0, Name)?;
        Some(List { Owner: Class.0, Name: Name.to_string(), Container: Target.0 as *mut u8, Offset: Found.Offset, Element })
    }

    pub(crate) fn inStruct(Struct: usize, Name: &str, Container: *mut u8) -> Option<List> {
        let Found = property(Struct, Name)?;
        if Found.TypeName != "ArrayProperty" {
            return None;
        }
        let Element = inner(Struct, Name)?;
        Some(List { Owner: Struct, Name: Name.to_string(), Container, Offset: Found.Offset, Element })
    }

    fn header(&self) -> (*mut u8, usize) {
        unsafe {
            let At = self.Container.add(self.Offset);
            (*(At as *const *mut u8), (*(At.add(8) as *const i32)).max(0) as usize)
        }
    }

    pub fn len(&self) -> usize {
        self.header().1
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn elementType(&self) -> &str {
        &self.Element.TypeName
    }

    pub fn elementPointer(&self, Index: usize) -> Option<*mut u8> {
        let (Data, Count) = self.header();
        if Index >= Count || Data.is_null() { None } else { Some(unsafe { Data.add(Index * self.Element.Size) }) }
    }

    pub fn get<T: Copy>(&self, Index: usize) -> Option<T> {
        if self.Element.Size < std::mem::size_of::<T>() {
            return None;
        }
        Some(unsafe { std::ptr::read_unaligned(self.elementPointer(Index)? as *const T) })
    }

    pub fn set<T: Copy>(&mut self, Index: usize, Value: T) -> bool {
        if self.Element.Size < std::mem::size_of::<T>() {
            return false;
        }
        let Some(At) = self.elementPointer(Index) else { return false };
        unsafe { std::ptr::write_unaligned(At as *mut T, Value) };
        true
    }

    pub fn getName(&self, Index: usize) -> Option<String> {
        if self.elementType() != "NameProperty" {
            return None;
        }
        Some(nameText(self.get::<u64>(Index)?))
    }

    pub fn getObject(&self, Index: usize) -> Option<Object> {
        let Found = self.get::<usize>(Index)?;
        if Found == 0 { None } else { Some(Object(Found)) }
    }

    pub fn names(&self) -> Vec<String> {
        (0..self.len()).filter_map(|Index| self.getName(Index)).collect()
    }

    pub fn objects(&self) -> Vec<Object> {
        (0..self.len()).filter_map(|Index| self.getObject(Index)).collect()
    }

    pub fn element(&self, Index: usize) -> Option<Value> {
        let Struct = self.Element.Struct?;
        Some(unsafe { Value::at(Struct, self.elementPointer(Index)?) })
    }

    pub fn resize(&mut self, Count: usize) -> bool {
        let Some(Link) = link() else { return false };
        !unsafe { (Link.Table.arrayResize)(self.Owner, Text::from(&self.Name), self.Container, Count) }.is_null() || Count == 0
    }

    pub fn push(&mut self) -> Option<usize> {
        let Index = self.len();
        if self.resize(Index + 1) { Some(Index) } else { None }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Table(pub Object);

impl Table {
    pub fn find(Path: &str) -> Option<Table> {
        Object::load("/Script/Engine.DataTable", Path).map(Table)
    }

    pub fn object(self) -> Object {
        self.0
    }

    pub fn rowType(self) -> Option<Object> {
        self.0.get::<usize>("RowStruct").filter(|Found| *Found != 0).map(Object)
    }

    pub fn isComposite(self) -> bool {
        self.0.className() == "CompositeDataTable"
    }

    pub fn parents(self) -> Vec<Table> {
        List::of(self.0, "ParentTables").map(|Found| Found.objects().into_iter().map(Table).collect()).unwrap_or_default()
    }

    pub fn names(self) -> Vec<String> {
        let Some(Link) = link() else { return Vec::new() };
        let Count = unsafe { (Link.Table.tableRowNames)(self.0.0, std::ptr::null_mut(), 0) };
        let mut Names = vec![0u64; Count];
        let Filled = unsafe { (Link.Table.tableRowNames)(self.0.0, Names.as_mut_ptr(), Names.len()) };
        Names.truncate(Filled.min(Count));
        Names.into_iter().map(nameText).collect()
    }

    pub fn rowPointer(self, Name: &str) -> Option<*mut u8> {
        let Link = link()?;
        let Found = unsafe { (Link.Table.tableRow)(self.0.0, makeName(Name)) };
        if Found.is_null() { None } else { Some(Found) }
    }

    pub fn has(self, Name: &str) -> bool {
        self.rowPointer(Name).is_some()
    }

    pub fn row(self, Name: &str) -> Option<Value> {
        let Struct = self.rowType()?;
        Some(unsafe { Value::at(Struct, self.rowPointer(Name)?) })
    }

    pub fn newRow(self) -> Option<Value> {
        Some(Value::new(self.rowType()?))
    }

    pub fn copyRow(self, Name: &str) -> Option<Value> {
        Some(Value::copyOf(self.rowType()?, self.rowPointer(Name)?))
    }

    pub fn holderOf(self, Name: &str) -> Option<Table> {
        if !self.isComposite() {
            return if self.has(Name) { Some(self) } else { None };
        }
        self.parents().into_iter().rev().find(|Parent| Parent.has(Name))
    }

    pub fn add(self, Name: &str, Row: &Value) -> bool {
        let Some(Link) = link() else { return false };
        if self.rowType().map(|Found| Found.0) != Some(Row.structType().0) {
            crate::warn(&format!("table row {Name}: the row has the wrong type for {}", self.0.name()));
            return false;
        }
        unsafe { (Link.Table.tableAddRow)(Link.Handle, self.0.0, makeName(Name), Row.pointer()) }
    }

    pub fn remove(self, Name: &str) -> bool {
        let Some(Link) = link() else { return false };
        unsafe { (Link.Table.tableRemoveRow)(Link.Handle, self.0.0, makeName(Name)) }
    }
}
