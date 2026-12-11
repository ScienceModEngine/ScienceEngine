use crate::addresses::address;

#[repr(C)]
pub struct FString {
    pub Data: *mut u16,
    pub Num: i32,
    pub Max: i32,
}

pub struct WideText {
    Buffer: Vec<u16>,
    Header: FString,
}

impl WideText {
    pub fn new(Text: &str) -> WideText {
        let mut Buffer = wide(Text);
        let Header = FString { Data: Buffer.as_mut_ptr(), Num: Buffer.len() as i32, Max: Buffer.len() as i32 };
        WideText { Buffer, Header }
    }

    pub fn string(&self) -> *const FString {
        &self.Header
    }

    pub fn chars(&self) -> *const u16 {
        self.Buffer.as_ptr()
    }
}

pub fn wide(Text: &str) -> Vec<u16> {
    Text.encode_utf16().chain(std::iter::once(0)).collect()
}

type ToStringFn = unsafe extern "system" fn(*const u8, *mut FString);
type FreeFn = unsafe extern "system" fn(*mut u16);
type MakeNameFn = unsafe extern "system" fn(*mut u64, *const u16, i32) -> *mut u64;

pub const ClassOffset: usize = 0x10;
pub const NameOffset: usize = 0x18;
pub const OuterOffset: usize = 0x20;
const FindOrAdd: i32 = 1;

pub unsafe fn fnameToString(Name: usize) -> String {
    let (ToString, Free) = (address("FNameToString"), address("FMemoryFree"));
    if ToString == 0 || Free == 0 || Name == 0 {
        return String::new();
    }
    let mut Out = FString { Data: std::ptr::null_mut(), Num: 0, Max: 0 };
    unsafe {
        let Call: ToStringFn = std::mem::transmute(ToString);
        Call(Name as *const u8, &mut Out);
        if Out.Data.is_null() || Out.Num <= 0 {
            return String::new();
        }
        let Length = (Out.Num - 1).max(0) as usize;
        let Text = String::from_utf16_lossy(std::slice::from_raw_parts(Out.Data, Length));
        let Release: FreeFn = std::mem::transmute(Free);
        Release(Out.Data);
        Text
    }
}

pub unsafe fn readString(At: *const FString) -> String {
    unsafe {
        if At.is_null() || (*At).Data.is_null() || (*At).Num <= 0 {
            return String::new();
        }
        let Length = ((*At).Num as usize).min(1 << 20);
        let Chars = std::slice::from_raw_parts((*At).Data, Length);
        let End = Chars.iter().position(|Letter| *Letter == 0).unwrap_or(Length);
        String::from_utf16_lossy(&Chars[..End])
    }
}

pub unsafe fn freeString(At: *mut FString) {
    let Free = address("FMemoryFree");
    unsafe {
        if At.is_null() || (*At).Data.is_null() || Free == 0 {
            return;
        }
        let Release: FreeFn = std::mem::transmute(Free);
        Release((*At).Data);
        *At = FString { Data: std::ptr::null_mut(), Num: 0, Max: 0 };
    }
}

pub unsafe fn replaceString(At: *mut FString, Value: &str) {
    unsafe {
        freeString(At);
        crate::raw::writeString(Value, At as *mut u8);
    }
}

pub unsafe fn nameOf(Object: usize) -> String {
    if Object == 0 { String::new() } else { unsafe { fnameToString(Object + NameOffset) } }
}

pub unsafe fn pathOf(Object: usize) -> String {
    let mut Parts = Vec::new();
    let mut Current = Object;
    while Current != 0 && Parts.len() < 32 {
        Parts.push(unsafe { nameOf(Current) });
        Current = unsafe { outerOf(Current) };
    }
    Parts.reverse();
    match Parts.split_first() {
        Some((Package, Rest)) if !Rest.is_empty() => format!("{Package}.{}", Rest.join(":")),
        Some((Package, _)) => Package.clone(),
        None => String::new(),
    }
}

pub unsafe fn outerOf(Object: usize) -> usize {
    if Object == 0 { 0 } else { unsafe { *((Object + OuterOffset) as *const usize) } }
}

pub unsafe fn classOf(Object: usize) -> usize {
    if Object == 0 { 0 } else { unsafe { *((Object + ClassOffset) as *const usize) } }
}

pub fn makeFName(Text: &str) -> u64 {
    let Make = address("FNameFromString");
    if Make == 0 {
        return 0;
    }
    let Wide = wide(Text);
    let mut Name: u64 = 0;
    unsafe {
        let Call: MakeNameFn = std::mem::transmute(Make);
        Call(&mut Name, Wide.as_ptr(), FindOrAdd);
    }
    Name
}
