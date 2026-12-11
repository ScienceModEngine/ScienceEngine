use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::names::fnameToString;

pub const ChildPropertiesOffset: usize = 0x50;
pub const FieldClassOffset: usize = 0x08;
pub const FieldNextOffset: usize = 0x18;
pub const FieldNameOffset: usize = 0x20;
pub const PropertyArrayDimOffset: usize = 0x30;
pub const PropertyElementSizeOffset: usize = 0x34;
pub const PropertyFlagsOffset: usize = 0x38;
pub const PropertyOffsetOffset: usize = 0x44;
pub const OutParmFlag: u64 = 0x100;
pub const ReturnParmFlag: u64 = 0x400;
pub const BoolByteOffsetOffset: usize = 0x71;
pub const BoolByteMaskOffset: usize = 0x72;
pub const StructSizeOffset: usize = 0x58;
pub const SuperStructOffset: usize = 0x40;
pub const InnerStructOffset: usize = 0x70;
pub const ChildrenOffset: usize = 0x48;
pub const ObjectFieldNextOffset: usize = 0x28;
const ChildLimit: usize = 4096;
const FieldLimit: usize = 1024;

#[derive(Clone, Debug)]
pub struct Property {
    pub Name: String,
    pub TypeName: String,
    pub Offset: usize,
    pub Size: usize,
    pub Flags: u64,
    pub BitMask: u8,
    pub Field: usize,
}

impl Property {
    pub fn isReturn(&self) -> bool {
        self.Flags & ReturnParmFlag != 0
    }

    pub fn isOut(&self) -> bool {
        self.Flags & OutParmFlag != 0
    }
}

unsafe fn read<T: Copy>(Address: usize) -> T {
    unsafe { std::ptr::read_unaligned(Address as *const T) }
}

pub unsafe fn propertiesOf(Struct: usize) -> Vec<Property> {
    let mut List = Vec::new();
    if Struct == 0 {
        return List;
    }
    unsafe {
        let mut Field: usize = read(Struct + ChildPropertiesOffset);
        while Field != 0 && List.len() < FieldLimit {
            let FieldClass: usize = read(Field + FieldClassOffset);
            let ArrayDim = read::<i32>(Field + PropertyArrayDimOffset).max(1) as usize;
            let ElementSize = read::<i32>(Field + PropertyElementSizeOffset).max(0) as usize;
            let TypeName = if FieldClass != 0 { fnameToString(FieldClass) } else { String::new() };
            let IsBool = TypeName == "BoolProperty";
            List.push(Property {
                Name: fnameToString(Field + FieldNameOffset),
                Offset: read::<i32>(Field + PropertyOffsetOffset).max(0) as usize + if IsBool { read::<u8>(Field + BoolByteOffsetOffset) as usize } else { 0 },
                Size: if IsBool { 1 } else { ElementSize * ArrayDim },
                Flags: read(Field + PropertyFlagsOffset),
                BitMask: if IsBool { read::<u8>(Field + BoolByteMaskOffset) } else { 0xFF },
                Field,
                TypeName,
            });
            Field = read(Field + FieldNextOffset);
        }
    }
    List
}

static Cache: RwLock<Option<HashMap<usize, Arc<Vec<Property>>>>> = RwLock::new(None);

pub fn paramsOf(Function: usize) -> Arc<Vec<Property>> {
    if let Ok(Map) = Cache.read()
        && let Some(Found) = Map.as_ref().and_then(|Map| Map.get(&Function))
    {
        return Found.clone();
    }
    let Found = Arc::new(unsafe { propertiesOf(Function) });
    if let Ok(mut Map) = Cache.write() {
        Map.get_or_insert_with(HashMap::new).insert(Function, Found.clone());
    }
    Found
}

pub fn baseName(Name: &str) -> &str {
    let mut Parts = Name.rsplitn(3, '_');
    let (Some(Guid), Some(Number), Some(Base)) = (Parts.next(), Parts.next(), Parts.next()) else { return Name };
    let IsGuid = Guid.len() == 32 && Guid.chars().all(|Letter| Letter.is_ascii_hexdigit());
    let IsNumber = !Number.is_empty() && Number.chars().all(|Letter| Letter.is_ascii_digit());
    if IsGuid && IsNumber && !Base.is_empty() { Base } else { Name }
}

pub fn findProperty(Struct: usize, Name: &str) -> Option<Property> {
    let All = unsafe { propertiesOf(Struct) };
    let Exact = All
        .iter()
        .position(|Found| Found.Name == Name)
        .or_else(|| All.iter().position(|Found| Found.Name.eq_ignore_ascii_case(Name)))
        .or_else(|| All.iter().position(|Found| baseName(&Found.Name).eq_ignore_ascii_case(Name)))?;
    All.into_iter().nth(Exact)
}

pub unsafe fn structSize(Struct: usize) -> usize {
    if Struct == 0 { 0 } else { unsafe { read::<i32>(Struct + StructSizeOffset).max(0) as usize } }
}

pub fn findPropertyDeep(Struct: usize, Name: &str) -> Option<Property> {
    let mut Current = Struct;
    let mut Depth = 0;
    while Current != 0 && Depth < 64 {
        if let Some(Found) = findProperty(Current, Name) {
            return Some(Found);
        }
        Current = unsafe { read::<usize>(Current + SuperStructOffset) };
        Depth += 1;
    }
    None
}

pub fn innerStruct(Found: &Property) -> usize {
    if Found.TypeName != "StructProperty" || Found.Field == 0 {
        return 0;
    }
    unsafe { read::<usize>(Found.Field + InnerStructOffset) }
}

pub struct FieldRaw {
    pub Field: usize,
    pub Name: u64,
    pub Type: u64,
    pub ArrayDim: u32,
}

pub unsafe fn fieldsRaw(Struct: usize) -> Vec<(FieldRaw, Property)> {
    unsafe {
        propertiesOf(Struct)
            .into_iter()
            .map(|Found| {
                let FieldClass: usize = read(Found.Field + FieldClassOffset);
                let Raw = FieldRaw {
                    Field: Found.Field,
                    Name: read(Found.Field + FieldNameOffset),
                    Type: if FieldClass != 0 { read(FieldClass) } else { 0 },
                    ArrayDim: read::<i32>(Found.Field + PropertyArrayDimOffset).max(1) as u32,
                };
                (Raw, Found)
            })
            .collect()
    }
}

pub unsafe fn childrenOf(Struct: usize) -> Vec<usize> {
    let mut List = Vec::new();
    if Struct == 0 {
        return List;
    }
    unsafe {
        let mut Child: usize = read(Struct + ChildrenOffset);
        while Child != 0 && List.len() < ChildLimit {
            List.push(Child);
            Child = read(Child + ObjectFieldNextOffset);
        }
    }
    List
}

pub unsafe fn superOf(Struct: usize) -> usize {
    if Struct == 0 { 0 } else { unsafe { read(Struct + SuperStructOffset) } }
}
