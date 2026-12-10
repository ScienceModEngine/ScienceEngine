use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use science::Key;
use science_datatype::{EventCall, PatchMode, patchEvent};
use science_engine::{FString, WideText, address, classOf, engineClass, findObject, findProperty, fnameToString, loadObject, makeFName, runOnGameThread, structSize};
use science_log::{CoreSource, debug as writeLog, warn as writeWarn};

use crate::keybinds::{Chord, Keybind, applyGameBinding, keybindList};

const KeybindTable: &str = "/Game/Blueprints/DataTables/Settings/DT_KeybindSettings.DT_KeybindSettings";
const TemplateRow: &str = "Jump";
const KeyboardGroup: &str = "KeyGroup.KeyboardMouse";
const InputSettingsDefault: &str = "/Script/Engine.Default__InputSettings";
const MappingStructPath: &str = "/Script/Engine.InputActionKeyMapping";
const RetryLimit: u32 = 600;

type AddRowFn = unsafe extern "system" fn(usize, u64, *const u8);
type FindRowFn = unsafe extern "system" fn(usize, u64) -> *mut u8;
type InitializeStructFn = unsafe extern "system" fn(usize, *mut u8, i32);
type CopyStructFn = unsafe extern "system" fn(usize, *mut u8, *const u8, i32);
type TextFromStringFn = unsafe extern "system" fn(*mut u8, *const FString) -> *mut u8;
type RowNamesFn = unsafe extern "system" fn(usize, *mut RawArray) -> *mut RawArray;
type TextToStringFn = unsafe extern "system" fn(*const u8) -> *const FString;
type FreeFn = unsafe extern "system" fn(*mut u8);
type ReallocFn = unsafe extern "system" fn(*mut u8, usize, u32) -> *mut u8;
type GetPlayerControllerFn = unsafe extern "system" fn(usize, i32) -> usize;
type ManagerGetFn = unsafe extern "system" fn() -> usize;
type GetMappingFn = unsafe extern "system" fn(usize, *mut u8, usize, u64, i32, u64, bool) -> *mut u8;

#[repr(C)]
struct RawArray {
    Data: *mut u8,
    Num: i32,
    Max: i32,
}

#[derive(Clone, Copy)]
struct MappingLayout {
    Size: usize,
    ActionName: usize,
    Key: usize,
    Shift: (usize, u8),
    Ctrl: (usize, u8),
    Alt: (usize, u8),
}

static MappingsDirty: AtomicBool = AtomicBool::new(false);
static RefreshWanted: AtomicBool = AtomicBool::new(true);
static RegisterTries: AtomicU32 = AtomicU32::new(0);
static LastRefresh: Mutex<Option<Instant>> = Mutex::new(None);
static Layout: OnceLock<Option<MappingLayout>> = OnceLock::new();

unsafe fn native<F: Copy>(Key: &str) -> Option<F> {
    let Address = address(Key);
    if Address == 0 { None } else { Some(unsafe { std::mem::transmute_copy::<usize, F>(&Address) }) }
}

pub fn actionNameFor(Bind: &Keybind) -> String {
    Bind.fullName()
}

fn displayName(Name: &str) -> String {
    let mut Out = String::new();
    let mut Previous: Option<char> = None;
    for Letter in Name.chars() {
        if let Some(Before) = Previous
            && Letter.is_uppercase()
            && (Before.is_lowercase() || Before.is_ascii_digit())
        {
            Out.push(' ');
        }
        Out.push(if Letter == '_' { ' ' } else { Letter });
        Previous = Some(Letter);
    }
    Out
}

fn rowNameFor(Bind: &Keybind) -> String {
    let Clean: String = Bind.fullName().chars().map(|Letter| if Letter.is_ascii_alphanumeric() { Letter } else { '_' }).collect();
    format!("SCIENCE_{Clean}")
}

fn mappingLayout() -> Option<MappingLayout> {
    let Struct = findObject(engineClass("ScriptStructClass"), MappingStructPath);
    if Struct == 0 {
        return None;
    }
    *Layout.get_or_init(|| {
        let bit = |Name: &str| findProperty(Struct, Name).map(|Found| (Found.Offset, Found.BitMask));
        let Built = MappingLayout {
            Size: unsafe { structSize(Struct) },
            ActionName: findProperty(Struct, "ActionName")?.Offset,
            Key: findProperty(Struct, "Key")?.Offset,
            Shift: bit("bShift")?,
            Ctrl: bit("bCtrl")?,
            Alt: bit("bAlt")?,
        };
        writeLog(&format!("input mapping layout: {} bytes, action at +{:#x}, key at +{:#x}", Built.Size, Built.ActionName, Built.Key));
        Some(Built)
    })
}

unsafe fn setBit(Base: *mut u8, (Offset, Mask): (usize, u8), On: bool) {
    unsafe {
        let Byte = Base.add(Offset);
        *Byte = if On { *Byte | Mask } else { *Byte & !Mask };
    }
}

unsafe fn getBit(Base: *const u8, (Offset, Mask): (usize, u8)) -> bool {
    unsafe { *Base.add(Offset) & Mask != 0 }
}

pub(crate) fn keybindsChanged() {
    MappingsDirty.store(true, Ordering::Release);
    RegisterTries.store(0, Ordering::Relaxed);
    RefreshWanted.store(true, Ordering::Release);
    runOnGameThread(|| {
        if registerMappings() {
            MappingsDirty.store(false, Ordering::Release);
        }
    });
}

fn registerMappings() -> bool {
    let Binds = keybindList();
    if Binds.is_empty() {
        return true;
    }
    let Settings = findObject(engineClass("InputSettingsClass"), InputSettingsDefault);
    let Some(Shape) = mappingLayout() else { return false };
    if Settings == 0 {
        return false;
    }
    let Some(ArrayProperty) = findProperty(unsafe { classOf(Settings) }, "ActionMappings") else {
        writeWarn("game keybinds: InputSettings has no ActionMappings");
        return true;
    };
    let Some(Realloc) = (unsafe { native::<ReallocFn>("MemoryRealloc") }) else { return true };
    let Array = (Settings + ArrayProperty.Offset) as *mut RawArray;
    let mut Added = 0;
    unsafe {
        for Bind in &Binds {
            let ActionName = makeFName(&actionNameFor(Bind));
            let KeyName = makeFName(Bind.Current.Key.name());
            let mut Element: *mut u8 = std::ptr::null_mut();
            for Index in 0..(*Array).Num.max(0) as usize {
                let Candidate = (*Array).Data.add(Index * Shape.Size);
                if *(Candidate.add(Shape.ActionName) as *const u64) == ActionName {
                    Element = Candidate;
                    break;
                }
            }
            if Element.is_null() {
                if (*Array).Num >= (*Array).Max {
                    let NewMax = (*Array).Max.max(0) + 8;
                    let Grown = Realloc((*Array).Data, NewMax as usize * Shape.Size, 0);
                    if Grown.is_null() {
                        return true;
                    }
                    (*Array).Data = Grown;
                    (*Array).Max = NewMax;
                }
                Element = (*Array).Data.add((*Array).Num as usize * Shape.Size);
                std::ptr::write_bytes(Element, 0, Shape.Size);
                *(Element.add(Shape.ActionName) as *mut u64) = ActionName;
                (*Array).Num += 1;
                Added += 1;
            }
            *(Element.add(Shape.Key) as *mut u64) = KeyName;
            setBit(Element, Shape.Shift, Bind.Current.Shift);
            setBit(Element, Shape.Ctrl, Bind.Current.Ctrl);
            setBit(Element, Shape.Alt, Bind.Current.Alt);
        }
    }
    if Added > 0 {
        writeLog(&format!("game keybinds: {Added} SCIENCE! action(s) added to the game's input settings"));
    }
    true
}

unsafe fn textString(Text: *const u8) -> String {
    let Some(ToString) = (unsafe { native::<TextToStringFn>("TextToString") }) else { return String::new() };
    unsafe {
        let Found = ToString(Text);
        if Found.is_null() || (*Found).Data.is_null() || (*Found).Num <= 1 {
            return String::new();
        }
        String::from_utf16_lossy(std::slice::from_raw_parts((*Found).Data, ((*Found).Num - 1) as usize))
    }
}

fn sectionRows(Table: usize, SubCategoryOffset: usize, FindRow: FindRowFn) -> Vec<(String, *mut u8)> {
    let mut Found: Vec<(String, *mut u8)> = Vec::new();
    let (Some(RowNames), Some(Free)) = (unsafe { (native::<RowNamesFn>("DataTableRowNames"), native::<FreeFn>("FMemoryFree")) }) else { return Found };
    unsafe {
        let mut Names = RawArray { Data: std::ptr::null_mut(), Num: 0, Max: 0 };
        RowNames(Table, &mut Names);
        for Index in 0..Names.Num.max(0) as usize {
            let RowName = *(Names.Data.add(Index * 8) as *const u64);
            let Row = FindRow(Table, RowName);
            if Row.is_null() {
                continue;
            }
            let Section = textString(Row.add(SubCategoryOffset));
            if !Section.is_empty() && !Found.iter().any(|(Known, _)| Known.eq_ignore_ascii_case(&Section)) {
                Found.push((Section, Row));
            }
        }
        if !Names.Data.is_null() {
            Free(Names.Data);
        }
    }
    Found
}

pub(crate) fn addMenuRows() -> usize {
    registerMappings();
    let TableClass = engineClass("DataTableClass");
    let mut Table = findObject(TableClass, KeybindTable);
    if Table == 0 {
        Table = loadObject(TableClass, KeybindTable);
    }
    let (Some(AddRow), Some(FindRow), Some(Initialize), Some(Copy), Some(TextFromString)) = (unsafe {
        (
            native::<AddRowFn>("DataTableAddRow"),
            native::<FindRowFn>("DataTableFindRow"),
            native::<InitializeStructFn>("InitializeStruct"),
            native::<CopyStructFn>("CopyScriptStruct"),
            native::<TextFromStringFn>("TextFromString"),
        )
    }) else {
        return 0;
    };
    if Table == 0 {
        writeWarn("game keybinds: DT_KeybindSettings not found");
        return 0;
    }
    let Some(RowStructProperty) = findProperty(TableClass, "RowStruct") else { return 0 };
    let RowStruct = unsafe { *((Table + RowStructProperty.Offset) as *const usize) };
    let Size = unsafe { structSize(RowStruct) };
    let Fallback = unsafe { FindRow(Table, makeFName(TemplateRow)) };
    if RowStruct == 0 || Size == 0 || Fallback.is_null() {
        writeWarn("game keybinds: the keybind table has no template row");
        return 0;
    }
    let field = |Name: &str| findProperty(RowStruct, Name);
    let (Some(DisplayName), Some(SubCategory), Some(KeybindName)) = (field("DisplayName"), field("SubCategory"), field("KeybindName")) else {
        writeWarn("game keybinds: the keybind row layout changed");
        return 0;
    };
    let Description = field("DisplayDescription");
    let KeybindType = field("KeybindType");
    let Platforms = field("RestrictToPlatforms");
    let Handles: Vec<_> = ["UIAction", "GamepadRedirect"].iter().filter_map(|Name| field(Name)).collect();
    let Flags: Vec<_> = ["bHiddenKeybind", "bDevelopmentOnly"].iter().filter_map(|Name| field(Name)).collect();
    let Pending: Vec<Keybind> = keybindList().into_iter().filter(|Bind| unsafe { FindRow(Table, makeFName(&rowNameFor(Bind))) }.is_null()).collect();
    if Pending.is_empty() {
        return 0;
    }
    let Sections = sectionRows(Table, SubCategory.Offset, FindRow);
    let mut Added = 0;
    for Bind in Pending {
        let Existing = Sections.iter().find(|(Name, _)| Name.eq_ignore_ascii_case(Bind.Section.trim())).map(|(_, Row)| *Row);
        let Template = Existing.unwrap_or(Fallback);
        let Buffer = vec![0u64; Size / 8 + 2].leak().as_mut_ptr() as *mut u8;
        unsafe {
            Initialize(RowStruct, Buffer, 1);
            Copy(RowStruct, Buffer, Template, 1);
            let Shown = WideText::new(&displayName(&Bind.Name));
            TextFromString(Buffer.add(DisplayName.Offset), Shown.string());
            if Existing.is_none() {
                let Heading = WideText::new(&Bind.Section);
                TextFromString(Buffer.add(SubCategory.Offset), Heading.string());
            }
            if let Some(Description) = &Description {
                let Note = WideText::new(&format!("Added by {}", Bind.Source));
                TextFromString(Buffer.add(Description.Offset), Note.string());
            }
            *(Buffer.add(KeybindName.Offset) as *mut u64) = makeFName(&actionNameFor(&Bind));
            if let Some(KeybindType) = &KeybindType {
                *Buffer.add(KeybindType.Offset) = 0;
            }
            if let Some(Platforms) = &Platforms {
                (*(Buffer.add(Platforms.Offset) as *mut RawArray)).Num = 0;
            }
            for Handle in &Handles {
                std::ptr::write_bytes(Buffer.add(Handle.Offset), 0, Handle.Size);
            }
            for Flag in &Flags {
                setBit(Buffer, (Flag.Offset, Flag.BitMask), false);
            }
            AddRow(Table, makeFName(&rowNameFor(&Bind)), Buffer);
        }
        Added += 1;
    }
    writeLog(&format!("game keybinds: {Added} SCIENCE! keybind(s) added to the game's keybind menu"));
    Added
}

fn refresh(WorldContext: usize) -> bool {
    let (Some(GetController), Some(GetManager), Some(GetMapping)) = (unsafe {
        (native::<GetPlayerControllerFn>("GetPlayerController"), native::<ManagerGetFn>("InputMappingManagerGet"), native::<GetMappingFn>("GetPlayerActionMapping"))
    }) else {
        return true;
    };
    let Some(Shape) = mappingLayout() else { return false };
    let Controller = unsafe { GetController(WorldContext, 0) };
    let Manager = unsafe { GetManager() };
    if Controller == 0 || Manager == 0 {
        return false;
    }
    let Group = makeFName(KeyboardGroup);
    for Bind in keybindList() {
        let mut Out = vec![0u64; Shape.Size / 8 + 2];
        let Base = Out.as_mut_ptr() as *mut u8;
        let Chosen = unsafe {
            GetMapping(Manager, Base, Controller, makeFName(&actionNameFor(&Bind)), 0, Group, false);
            let KeyName = fnameToString(Base.add(Shape.Key) as usize);
            Key::fromName(&KeyName).map(|Found| Chord { Key: Found, Shift: getBit(Base, Shape.Shift), Ctrl: getBit(Base, Shape.Ctrl), Alt: getBit(Base, Shape.Alt) })
        };
        std::mem::forget(Out);
        applyGameBinding(&Bind.fullName(), Chosen);
    }
    true
}

pub fn gameFrame(WorldContext: usize) {
    if MappingsDirty.load(Ordering::Acquire) && RegisterTries.fetch_add(1, Ordering::Relaxed) < RetryLimit && registerMappings() {
        MappingsDirty.store(false, Ordering::Release);
    }
    if !RefreshWanted.load(Ordering::Acquire) || WorldContext == 0 {
        return;
    }
    if let Ok(mut Last) = LastRefresh.lock() {
        if Last.map(|When| When.elapsed() < Duration::from_millis(500)).unwrap_or(false) {
            return;
        }
        *Last = Some(Instant::now());
    }
    if refresh(WorldContext) {
        RefreshWanted.store(false, Ordering::Release);
    }
}

pub fn startGameMenu() {
    patchEvent(
        CoreSource,
        "W_SettingsPage_Keybinds_C:Construct",
        PatchMode::Override(Arc::new(|Call: &mut EventCall| {
            addMenuRows();
            Call.callOriginal();
        })),
    );
    patchEvent(
        CoreSource,
        "W_Keybind_C:OnMappingsChanged",
        PatchMode::Extend(Arc::new(|_: &mut EventCall| {
            RefreshWanted.store(true, Ordering::Release);
        })),
    );
}
