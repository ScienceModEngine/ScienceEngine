use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::AtomicUsize;

use crate::abi::{self, PropertyInfo, Text};
use crate::link;

pub(crate) fn readText(Fill: impl Fn(*mut u8, usize) -> usize) -> String {
    let mut Buffer = vec![0u8; 256];
    let Needed = Fill(Buffer.as_mut_ptr(), Buffer.len());
    if Needed > Buffer.len() {
        Buffer = vec![0u8; Needed];
        Fill(Buffer.as_mut_ptr(), Buffer.len());
    }
    Buffer.truncate(Needed.min(Buffer.len()));
    String::from_utf8_lossy(&Buffer).into_owned()
}

pub fn symbol(Name: &str) -> Option<usize> {
    let Link = link()?;
    let Address = unsafe { (Link.Table.symbol)(Text::from(Name)) };
    if Address == 0 { None } else { Some(Address) }
}

pub unsafe fn native<F: Copy>(Name: &str) -> Option<F> {
    let Address = symbol(Name)?;
    if std::mem::size_of::<F>() != std::mem::size_of::<usize>() {
        return None;
    }
    Some(unsafe { std::mem::transmute_copy::<usize, F>(&Address) })
}

pub fn imageBase() -> usize {
    link().map(|Link| unsafe { (Link.Table.imageBase)() }).unwrap_or(0)
}

pub unsafe fn hook(Target: usize, Replacement: usize, Original: &'static AtomicUsize) -> bool {
    link().map(|Link| unsafe { (Link.Table.hookNative)(Target, Replacement, Original as *const AtomicUsize as *mut usize) }).unwrap_or(false)
}

pub fn isGameThread() -> bool {
    link().map(|Link| unsafe { (Link.Table.isGameThread)() }).unwrap_or(false)
}

unsafe extern "C" fn runOnce(UserData: *mut c_void) {
    let Task = unsafe { Box::from_raw(UserData as *mut Box<dyn FnOnce() + Send>) };
    if let Err(Payload) = catch_unwind(AssertUnwindSafe(move || Task())) {
        crate::reportPanic(Payload.as_ref());
    }
}

pub fn runOnGameThread(Task: impl FnOnce() + Send + 'static) {
    let Some(Link) = link() else { return };
    let Boxed: Box<dyn FnOnce() + Send> = Box::new(Task);
    let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
    unsafe { (Link.Table.runOnGameThread)(runOnce, UserData) };
}

pub fn runLater(Delay: std::time::Duration, Task: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        std::thread::sleep(Delay);
        runOnGameThread(Task);
    });
}

pub fn library(Path: &str) -> Option<Object> {
    Object::find(Path).or_else(|| Object::load("", Path))
}

pub fn gameplayStatics() -> Option<Object> {
    Object::find("/Script/Engine.Default__GameplayStatics")
}

pub fn gameMode() -> Option<Object> {
    let (Library, Context) = (gameplayStatics()?, world()?);
    Library.call("GetGameMode", |Arguments| {
        Arguments.setObject("WorldContextObject", Context);
    })?
    .getObject("ReturnValue")
}

pub fn gameState() -> Option<Object> {
    let (Library, Context) = (gameplayStatics()?, world()?);
    Library.call("GetGameState", |Arguments| {
        Arguments.setObject("WorldContextObject", Context);
    })?
    .getObject("ReturnValue")
}

pub fn world() -> Option<Object> {
    let Found = link().map(|Link| unsafe { (Link.Table.currentWorld)() }).unwrap_or(0);
    if Found == 0 { None } else { Some(Object(Found)) }
}

pub fn enumValues(EnumPath: &str) -> Vec<(String, i64)> {
    let Enum = Object::find(EnumPath).or_else(|| Object::load("/Script/CoreUObject.Enum", EnumPath));
    let (Some(Helper), Some(Enum)) = (library("/Script/Engine.Default__KismetNodeHelperLibrary"), Enum) else { return Vec::new() };
    let mut Found = Vec::new();
    for Index in 0u8..u8::MAX {
        let Some(Value) = Helper
            .call("GetEnumeratorValueFromIndex", |Arguments| {
                Arguments.setObject("Enum", Enum);
                Arguments.set::<u8>("EnumeratorIndex", Index);
            })
            .and_then(|mut Result| Result.get::<u8>("ReturnValue"))
        else {
            break;
        };
        let Name = Helper
            .call("GetEnumeratorName", |Arguments| {
                Arguments.setObject("Enum", Enum);
                Arguments.set::<u8>("EnumeratorValue", Value);
            })
            .and_then(|mut Result| Result.getName("ReturnValue"))
            .unwrap_or_default();
        let Short = Name.rsplit("::").next().unwrap_or(&Name).to_string();
        if Short.is_empty() || Short.ends_with("_MAX") {
            break;
        }
        let Shown = if Short.starts_with("NewEnumerator") {
            Helper
                .call("GetEnumeratorUserFriendlyName", |Arguments| {
                    Arguments.setObject("Enum", Enum);
                    Arguments.set::<u8>("EnumeratorValue", Value);
                })
                .and_then(|mut Result| Result.getString("ReturnValue"))
                .filter(|Text| !Text.is_empty())
                .unwrap_or(Short)
        } else {
            Short
        };
        Found.push((Shown, i64::from(Value)));
    }
    Found
}

pub fn enumValue(EnumPath: &str, Name: &str) -> Option<i64> {
    enumValues(EnumPath).into_iter().find(|(Known, _)| Known.eq_ignore_ascii_case(Name)).map(|(_, Value)| Value)
}

pub fn enumName(EnumPath: &str, Value: i64) -> Option<String> {
    enumValues(EnumPath).into_iter().find(|(_, Known)| *Known == Value).map(|(Name, _)| Name)
}

pub fn actorsOf(ClassPath: &str) -> Vec<Object> {
    let (Some(Library), Some(Class), Some(Context)) = (Object::find("/Script/Engine.Default__GameplayStatics"), Object::find(ClassPath).or_else(|| Object::load("", ClassPath)), world()) else {
        return Vec::new();
    };
    let Some(mut Result) = Library.call("GetAllActorsOfClass", |Arguments| {
        Arguments.setObject("WorldContextObject", Context);
        Arguments.setObject("ActorClass", Class);
    }) else {
        return Vec::new();
    };
    let Some(Raw) = Result.get::<[u64; 2]>("OutActors") else { return Vec::new() };
    let (Data, Count) = (Raw[0] as *const usize, (Raw[1] & 0xFFFF_FFFF) as usize);
    if Data.is_null() {
        return Vec::new();
    }
    (0..Count.min(65536)).map(|Index| Object(unsafe { *Data.add(Index) })).filter(|Found| Found.0 != 0).collect()
}

pub fn consoleCommand(Command: &str) -> bool {
    link().map(|Link| unsafe { (Link.Table.consoleCommand)(Text::from(Command)) }).unwrap_or(false)
}

pub fn makeName(Value: &str) -> u64 {
    link().map(|Link| unsafe { (Link.Table.makeName)(Text::from(Value)) }).unwrap_or(0)
}

pub fn nameText(Name: u64) -> String {
    let Some(Link) = link() else { return String::new() };
    readText(|Out, Capacity| unsafe { (Link.Table.nameText)(Name, Out, Capacity) })
}

pub unsafe fn readString(Address: *const u8) -> String {
    if Address.is_null() {
        return String::new();
    }
    unsafe {
        let Data = *(Address as *const *const u16);
        let Num = *(Address.add(8) as *const i32);
        if Data.is_null() || Num <= 1 {
            return String::new();
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(Data, (Num - 1) as usize))
    }
}

#[derive(Clone, Debug)]
pub struct Property {
    pub Offset: usize,
    pub Size: usize,
    pub Flags: u64,
    pub BitMask: u8,
    pub TypeName: String,
}

pub fn property(Struct: usize, Name: &str) -> Option<Property> {
    let Link = link()?;
    let mut Info = PropertyInfo::empty();
    if !unsafe { (Link.Table.property)(Struct, Text::from(Name), &mut Info) } {
        return None;
    }
    Some(Property { Offset: Info.Offset, Size: Info.Size, Flags: Info.Flags, BitMask: Info.BitMask, TypeName: Info.typeName() })
}

pub fn structSize(Struct: usize) -> usize {
    link().map(|Link| unsafe { (Link.Table.structSize)(Struct) }).unwrap_or(0)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Object(pub usize);

impl Object {
    pub fn find(Path: &str) -> Option<Object> {
        Object::findOf("", Path)
    }

    pub fn findOf(Class: &str, Path: &str) -> Option<Object> {
        let Link = link()?;
        let Found = unsafe { (Link.Table.findObject)(Text::from(Class), Text::from(Path)) };
        if Found == 0 { None } else { Some(Object(Found)) }
    }

    pub fn load(Class: &str, Path: &str) -> Option<Object> {
        let Link = link()?;
        let Found = unsafe { (Link.Table.loadObject)(Text::from(Class), Text::from(Path)) };
        if Found == 0 { None } else { Some(Object(Found)) }
    }

    pub fn address(self) -> usize {
        self.0
    }

    pub fn name(self) -> String {
        let Some(Link) = link() else { return String::new() };
        readText(|Out, Capacity| unsafe { (Link.Table.objectText)(self.0, abi::ObjectName, Out, Capacity) })
    }

    pub fn className(self) -> String {
        let Some(Link) = link() else { return String::new() };
        readText(|Out, Capacity| unsafe { (Link.Table.objectText)(self.0, abi::ObjectClassName, Out, Capacity) })
    }

    pub fn class(self) -> Option<Object> {
        let Found = link().map(|Link| unsafe { (Link.Table.objectLink)(self.0, abi::ObjectLinkClass) }).unwrap_or(0);
        if Found == 0 { None } else { Some(Object(Found)) }
    }

    pub fn path(self) -> String {
        match self.outer() {
            Some(Parent) if Parent.outer().is_none() => format!("{}.{}", Parent.name(), self.name()),
            Some(Parent) => format!("{}:{}", Parent.path(), self.name()),
            None => self.name(),
        }
    }

    pub fn outer(self) -> Option<Object> {
        let Found = link().map(|Link| unsafe { (Link.Table.objectLink)(self.0, abi::ObjectLinkOuter) }).unwrap_or(0);
        if Found == 0 { None } else { Some(Object(Found)) }
    }

    pub fn property(self, Name: &str) -> Option<Property> {
        property(self.class()?.0, Name)
    }

    pub fn fieldPointer(self, Name: &str) -> Option<(*mut u8, Property)> {
        let Found = self.property(Name)?;
        Some(((self.0 + Found.Offset) as *mut u8, Found))
    }

    pub fn get<T: Copy>(self, Name: &str) -> Option<T> {
        let (Pointer, Found) = self.fieldPointer(Name)?;
        if Found.Size < std::mem::size_of::<T>() {
            return None;
        }
        Some(unsafe { std::ptr::read_unaligned(Pointer as *const T) })
    }

    pub fn set<T: Copy>(self, Name: &str, Value: T) -> bool {
        let Some((Pointer, Found)) = self.fieldPointer(Name) else { return false };
        if Found.Size < std::mem::size_of::<T>() {
            return false;
        }
        unsafe { std::ptr::write_unaligned(Pointer as *mut T, Value) };
        true
    }

    pub fn getBool(self, Name: &str) -> Option<bool> {
        let (Pointer, Found) = self.fieldPointer(Name)?;
        Some(unsafe { *Pointer } & Found.BitMask != 0)
    }

    pub fn setBool(self, Name: &str, Value: bool) -> bool {
        let Some((Pointer, Found)) = self.fieldPointer(Name) else { return false };
        unsafe { *Pointer = if Value { *Pointer | Found.BitMask } else { *Pointer & !Found.BitMask } };
        true
    }

    pub fn getString(self, Name: &str) -> Option<String> {
        let (Pointer, _) = self.fieldPointer(Name)?;
        Some(unsafe { readString(Pointer) })
    }

    pub fn getName(self, Name: &str) -> Option<String> {
        if self.property(Name)?.TypeName != "NameProperty" {
            return None;
        }
        Some(nameText(self.get::<u64>(Name)?))
    }

    pub fn function(self, Name: &str) -> Option<Function> {
        let Link = link()?;
        let Found = unsafe { (Link.Table.findFunction)(self.0, Text::from(Name)) };
        if Found == 0 { None } else { Some(Function(Found)) }
    }

    pub fn all(ClassPath: &str) -> Vec<Object> {
        let Some(Class) = Object::find(ClassPath).or_else(|| Object::load("", ClassPath)) else { return Vec::new() };
        Class.instances()
    }

    pub fn instances(self) -> Vec<Object> {
        let Some(Link) = link() else { return Vec::new() };
        let Count = unsafe { (Link.Table.objectsOf)(self.0, std::ptr::null_mut(), 0) };
        let mut Found = vec![0usize; Count];
        let Filled = unsafe { (Link.Table.objectsOf)(self.0, Found.as_mut_ptr(), Found.len()) };
        Found.truncate(Filled.min(Count));
        Found.into_iter().filter(|Address| *Address != 0).map(Object).collect()
    }

    pub fn isA(self, Class: Object) -> bool {
        link().map(|Link| unsafe { (Link.Table.objectIsA)(self.0, Class.0) }).unwrap_or(false)
    }

    pub fn isAPath(self, ClassPath: &str) -> bool {
        Object::find(ClassPath).map(|Class| self.isA(Class)).unwrap_or(false)
    }

    pub fn getText(self, Name: &str) -> Option<String> {
        let (Pointer, _) = self.fieldPointer(Name)?;
        Some(crate::table::textAt(Pointer))
    }

    pub fn setText(self, Name: &str, Value: &str) -> bool {
        let Some(Class) = self.class() else { return false };
        let mut View = unsafe { crate::table::Value::at(Class, self.0 as *mut u8) };
        View.setText(Name, Value)
    }

    pub fn getObject(self, Name: &str) -> Option<Object> {
        let Found = self.get::<usize>(Name)?;
        if Found == 0 { None } else { Some(Object(Found)) }
    }

    pub fn value(self, Name: &str) -> Option<crate::table::Value> {
        let (Pointer, Found) = self.fieldPointer(Name)?;
        if Found.TypeName != "StructProperty" {
            return None;
        }
        let Nested = crate::table::inner(self.class()?.0, Name)?.Struct?;
        Some(unsafe { crate::table::Value::at(Nested, Pointer) })
    }

    pub fn list(self, Name: &str) -> Option<crate::table::List> {
        crate::table::List::of(self, Name)
    }

    pub fn markDirty(self, Name: &str) -> bool {
        let Some(Helpers) = Object::find("/Script/Engine.Default__NetPushModelHelpers") else { return false };
        Helpers
            .call("MarkPropertyDirty", |Arguments| {
                Arguments.setObject("Object", self);
                Arguments.setName("PropertyName", Name);
            })
            .is_some()
    }

    pub fn call(self, Name: &str, Fill: impl FnOnce(&mut Params)) -> Option<Params> {
        let Chosen = self.function(Name)?;
        let mut Arguments = Params::new(Chosen);
        Fill(&mut Arguments);
        Arguments.callOn(self);
        Some(Arguments)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Function(pub usize);

impl Function {
    pub fn param(self, Name: &str) -> Option<Property> {
        property(self.0, Name)
    }
}

pub struct Params {
    Function: Function,
    Buffer: Vec<u64>,
}

impl Params {
    pub fn new(Chosen: Function) -> Params {
        let Size = structSize(Chosen.0).max(8);
        let mut Buffer = vec![0u64; Size.div_ceil(8) + 1];
        if let Some(Link) = link() {
            unsafe { (Link.Table.initStruct)(Chosen.0, Buffer.as_mut_ptr() as *mut u8) };
        }
        Params { Function: Chosen, Buffer }
    }

    pub fn pointer(&mut self) -> *mut u8 {
        self.Buffer.as_mut_ptr() as *mut u8
    }

    fn slot(&mut self, Name: &str) -> Option<(*mut u8, Property)> {
        let Found = self.Function.param(Name)?;
        Some((unsafe { self.pointer().add(Found.Offset) }, Found))
    }

    pub fn list(&mut self, Name: &str) -> Option<crate::table::List> {
        let Container = self.pointer();
        crate::table::List::inStruct(self.Function.0, Name, Container)
    }

    pub fn set<T: Copy>(&mut self, Name: &str, Value: T) -> bool {
        let Some((Pointer, Found)) = self.slot(Name) else { return false };
        if Found.Size < std::mem::size_of::<T>() {
            return false;
        }
        unsafe { std::ptr::write_unaligned(Pointer as *mut T, Value) };
        true
    }

    pub fn setBool(&mut self, Name: &str, Value: bool) -> bool {
        let Some((Pointer, Found)) = self.slot(Name) else { return false };
        unsafe { *Pointer = if Value { *Pointer | Found.BitMask } else { *Pointer & !Found.BitMask } };
        true
    }

    pub fn setName(&mut self, Name: &str, Value: &str) -> bool {
        self.set::<u64>(Name, makeName(Value))
    }

    pub fn setString(&mut self, Name: &str, Value: &str) -> bool {
        let Some((Pointer, _)) = self.slot(Name) else { return false };
        let Some(Link) = link() else { return false };
        unsafe { (Link.Table.makeString)(Text::from(Value), Pointer) };
        true
    }

    pub fn setText(&mut self, Name: &str, Value: &str) -> bool {
        let Some((Pointer, _)) = self.slot(Name) else { return false };
        let Some(Link) = link() else { return false };
        unsafe { (Link.Table.makeText)(Text::from(Value), Pointer) };
        true
    }

    pub fn getText(&mut self, Name: &str) -> Option<String> {
        let (Pointer, _) = self.slot(Name)?;
        Some(crate::table::textAt(Pointer))
    }

    pub fn setObject(&mut self, Name: &str, Value: Object) -> bool {
        self.set::<usize>(Name, Value.0)
    }

    pub fn get<T: Copy>(&mut self, Name: &str) -> Option<T> {
        let (Pointer, Found) = self.slot(Name)?;
        if Found.Size < std::mem::size_of::<T>() {
            return None;
        }
        Some(unsafe { std::ptr::read_unaligned(Pointer as *const T) })
    }

    pub fn getBool(&mut self, Name: &str) -> Option<bool> {
        let (Pointer, Found) = self.slot(Name)?;
        Some(unsafe { *Pointer } & Found.BitMask != 0)
    }

    pub fn getString(&mut self, Name: &str) -> Option<String> {
        let (Pointer, _) = self.slot(Name)?;
        Some(unsafe { readString(Pointer) })
    }

    pub fn getName(&mut self, Name: &str) -> Option<String> {
        if self.Function.param(Name)?.TypeName != "NameProperty" {
            return None;
        }
        Some(nameText(self.get::<u64>(Name)?))
    }

    pub fn getObject(&mut self, Name: &str) -> Option<Object> {
        let Found = self.get::<usize>(Name)?;
        if Found == 0 { None } else { Some(Object(Found)) }
    }

    pub fn value(&mut self, Name: &str) -> Option<crate::table::Value> {
        let (Pointer, Found) = self.slot(Name)?;
        if Found.TypeName != "StructProperty" {
            return None;
        }
        let Nested = crate::table::inner(self.Function.0, Name)?.Struct?;
        Some(unsafe { crate::table::Value::at(Nested, Pointer) })
    }

    pub fn setRowName(&mut self, Name: &str, Row: &str) -> bool {
        self.value(Name).map(|mut Handle| Handle.setName("RowName", Row)).unwrap_or(false)
    }

    pub fn setValue(&mut self, Name: &str, Source: &crate::table::Value) -> bool {
        self.value(Name).map(|mut Target| Target.copyFrom(Source)).unwrap_or(false)
    }

    pub fn callOn(&mut self, Target: Object) {
        let Some(Link) = link() else { return };
        if !isGameThread() {
            crate::warn("engine call made off the game thread; use engine::runOnGameThread");
        }
        let Pointer = self.pointer();
        unsafe { (Link.Table.callFunction)(Target.0, self.Function.0, Pointer) };
    }
}

impl Drop for Params {
    fn drop(&mut self) {
        if let Some(Link) = link() {
            let Pointer = self.Buffer.as_mut_ptr() as *mut u8;
            unsafe { (Link.Table.destroyStruct)(self.Function.0, Pointer) };
        }
    }
}

type AssetRun = Box<dyn Fn(Object) + Send + Sync>;

unsafe extern "C" fn runAsset(UserData: *mut c_void, Found: usize) {
    let Run = unsafe { &*(UserData as *const AssetRun) };
    if let Err(Payload) = catch_unwind(AssertUnwindSafe(|| Run(Object(Found)))) {
        crate::reportPanic(Payload.as_ref());
    }
}

impl crate::Mod {
    pub fn replaceTexture(&self, Target: &str, Source: crate::ui::Image) -> bool {
        let Some(Link) = link() else { return false };
        unsafe { (Link.Table.assetReplaceTexture)(self.Handle, Text::from(Target), Text::from(&Source.reference())) }
    }

    pub fn onAssetLoad(&self, Target: &str, Run: impl Fn(Object) + Send + Sync + 'static) -> bool {
        let Some(Link) = link() else { return false };
        let Boxed: AssetRun = Box::new(Run);
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        unsafe { (Link.Table.assetOnLoad)(self.Handle, Text::from(Target), runAsset, UserData) }
    }
}
