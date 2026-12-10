use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use science::abi::{self, ValueHandler};
use science_datatype::{EventCall, PatchMode, patchEvent};
use science_engine::{
    FString, WideText, address, classByPath, destroyStruct, engineClass, findFunction, findObject, findProperty, findPropertyDeep, initializeStruct, innerStruct, loadObject, makeFName, runOnGameThread, structSize, writeString,
};
use science_log::{CoreSource, debug as writeDebug, warn as writeWarn, withSource};

type RegisterFloatFn = unsafe extern "system" fn(usize, *const u16, f32, *const u16, u32) -> usize;
type RegisterBoolFn = unsafe extern "system" fn(usize, *const u16, bool, *const u16, u32) -> usize;
type AddRowFn = unsafe extern "system" fn(usize, u64, *const u8);
type FindRowFn = unsafe extern "system" fn(usize, u64) -> *mut u8;
type InitializeStructFn = unsafe extern "system" fn(usize, *mut u8, i32);
type CopyStructFn = unsafe extern "system" fn(usize, *mut u8, *const u8, i32);
type TextFromStringFn = unsafe extern "system" fn(*mut u8, *const FString) -> *mut u8;
type TextToStringFn = unsafe extern "system" fn(*const u8) -> *const FString;
type RowNamesFn = unsafe extern "system" fn(usize, *mut RawArray) -> *mut RawArray;
type FreeFn = unsafe extern "system" fn(*mut u8);

const Library: &str = "/Script/Engine.Default__KismetSystemLibrary";
const PollEvery: Duration = Duration::from_millis(250);

#[repr(C)]
struct RawArray {
    Data: *mut u8,
    Num: i32,
    Max: i32,
}

struct Opaque(*mut c_void);
unsafe impl Send for Opaque {}
unsafe impl Sync for Opaque {}

struct ModSetting {
    Owner: String,
    Section: String,
    Page: u32,
    Checkbox: bool,
    Name: String,
    Label: String,
    Description: String,
    Initial: f32,
    Min: f32,
    Max: f32,
    Step: f32,
    Value: f32,
    Registered: bool,
    Handlers: Vec<(ValueHandler, Arc<Opaque>)>,
}

impl ModSetting {
    fn key(&self) -> String {
        format!("{}.{}", self.Owner, self.Name)
    }

    fn cvar(&self) -> String {
        format!("Mod.{}.{}", self.Owner, self.Name)
    }
}

static Settings: Mutex<Vec<ModSetting>> = Mutex::new(Vec::new());
static Saved: Mutex<Option<HashMap<String, f32>>> = Mutex::new(None);
static ConfigPath: OnceLock<PathBuf> = OnceLock::new();
static LastPoll: Mutex<Option<Instant>> = Mutex::new(None);

unsafe fn native<F: Copy>(Key: &str) -> Option<F> {
    let Found = address(Key);
    if Found == 0 { None } else { Some(unsafe { std::mem::transmute_copy::<usize, F>(&Found) }) }
}

fn pageInfo(Page: u32) -> Option<(&'static str, &'static str, &'static str, &'static str)> {
    match Page {
        abi::PageAudio => Some(("W_SettingsPage_Audio_C", "/Game/Blueprints/DataTables/Settings/DT_AudioSettings.DT_AudioSettings", "MasterVolume", "LoudAmbientSounds")),
        abi::PageGameplay => Some(("W_SettingsPage_Gameplay_C", "/Game/Blueprints/DataTables/Settings/DT_GameplaySettings.DT_GameplaySettings", "FieldOfView", "Use24Hour")),
        abi::PageVideo => Some(("W_SettingsPage_Video_C", "/Game/Blueprints/DataTables/Settings/DT_VideoSettings.DT_VideoSettings", "", "")),
        abi::PageControls => Some(("W_SettingsPage_Controls_C", "/Game/Blueprints/DataTables/Settings/DT_ControlSettings.DT_ControlSettings", "", "")),
        abi::PageAccessibility => Some(("W_SettingsPage_Accessibility_C", "/Game/Blueprints/DataTables/Settings/DT_AccessibilitySettings.DT_AccessibilitySettings", "", "")),
        _ => None,
    }
}

pub fn setFolder(ScienceDir: &Path) {
    let PathFound = ScienceDir.join("ModSettings.ini");
    let Values: HashMap<String, f32> = std::fs::read_to_string(&PathFound)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|Line| !Line.starts_with(';') && !Line.starts_with('['))
        .filter_map(|Line| Line.split_once('='))
        .filter_map(|(Key, Value)| Value.trim().parse::<f32>().ok().map(|Parsed| (Key.trim().to_string(), Parsed)))
        .collect();
    if let Ok(mut Current) = Saved.lock() {
        *Current = Some(Values);
    }
    let _ = ConfigPath.set(PathFound);
}

fn save() {
    let Some(PathFound) = ConfigPath.get() else { return };
    let Values: Vec<(String, f32)> = Saved.lock().ok().and_then(|Current| Current.as_ref().map(|Map| Map.iter().map(|(Key, Value)| (Key.clone(), *Value)).collect())).unwrap_or_default();
    let mut Sorted = Values;
    Sorted.sort_by(|Left, Right| Left.0.cmp(&Right.0));
    let mut Text = String::from("; SCIENCE! mod settings. Change them in the game's settings menu.\n[ModSettings]\n");
    for (Key, Value) in Sorted {
        Text.push_str(&format!("{Key}={Value}\n"));
    }
    let _ = std::fs::write(PathFound, Text);
}

pub fn add(Owner: &str, OwnerName: &str, Spec: &abi::SettingSpec) -> Result<(), String> {
    let (Name, Label, Description, Section) = unsafe { (Spec.Name.read(), Spec.Label.read(), Spec.Description.read(), Spec.Section.read()) };
    if Name.trim().is_empty() || !Name.chars().all(|Letter| Letter.is_ascii_alphanumeric() || Letter == '_') {
        return Err(format!("setting name \"{Name}\" must be letters, digits or _"));
    }
    if pageInfo(Spec.Page).is_none() {
        return Err(format!("unknown settings page {}", Spec.Page));
    }
    let Checkbox = Spec.Kind == abi::SettingCheckbox;
    let Key = format!("{Owner}.{Name}");
    let Stored = Saved.lock().ok().and_then(|Current| Current.as_ref().and_then(|Map| Map.get(&Key).copied()));
    let Value = Stored.unwrap_or(Spec.Initial);
    let Entry = ModSetting {
        Owner: Owner.to_string(),
        Section: if Section.trim().is_empty() { OwnerName.to_string() } else { Section.trim().to_string() },
        Page: Spec.Page,
        Checkbox,
        Name,
        Label: if Label.trim().is_empty() { Key.clone() } else { Label },
        Description,
        Initial: Spec.Initial,
        Min: Spec.Min,
        Max: Spec.Max.max(Spec.Min),
        Step: if Spec.Step > 0.0 { Spec.Step } else { 1.0 },
        Value,
        Registered: false,
        Handlers: Vec::new(),
    };
    if let Ok(mut List) = Settings.lock() {
        List.retain(|Existing| Existing.key() != Key);
        List.push(Entry);
    }
    writeDebug(&format!("setting {Key} added (value {Value})"));
    runOnGameThread(registerAll);
    Ok(())
}

pub fn value(Owner: &str, Name: &str) -> f32 {
    Settings.lock().ok().and_then(|List| List.iter().find(|Entry| Entry.Owner == Owner && Entry.Name == Name).map(|Entry| Entry.Value)).unwrap_or(0.0)
}

pub fn onChange(Owner: &str, Name: &str, Run: ValueHandler, UserData: *mut c_void) -> bool {
    let Ok(mut List) = Settings.lock() else { return false };
    let Some(Entry) = List.iter_mut().find(|Entry| Entry.Owner == Owner && Entry.Name == Name) else { return false };
    Entry.Handlers.push((Run, Arc::new(Opaque(UserData))));
    true
}

fn registerAll() {
    let Manager = address("ConsoleManager");
    if Manager == 0 {
        return;
    }
    let Instance = unsafe { *(Manager as *const usize) };
    if Instance == 0 {
        return;
    }
    let (Some(RegisterFloat), Some(RegisterBool)) = (unsafe { (native::<RegisterFloatFn>("RegisterFloatCVar"), native::<RegisterBoolFn>("RegisterBoolCVar")) }) else { return };
    let Ok(mut List) = Settings.lock() else { return };
    for Entry in List.iter_mut().filter(|Entry| !Entry.Registered) {
        let Name = WideText::new(&Entry.cvar());
        let Help = WideText::new(if Entry.Description.is_empty() { &Entry.Label } else { &Entry.Description });
        let Created = unsafe {
            if Entry.Checkbox { RegisterBool(Instance, Name.chars(), Entry.Value >= 0.5, Help.chars(), 0) } else { RegisterFloat(Instance, Name.chars(), Entry.Value, Help.chars(), 0) }
        };
        Entry.Registered = Created != 0;
        writeDebug(&format!("console variable {} {}", Entry.cvar(), if Entry.Registered { "registered" } else { "could not be registered" }));
    }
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

fn sectionRow(Table: usize, SubCategoryOffset: usize, FindRow: FindRowFn, Wanted: &str) -> Option<*mut u8> {
    let (Some(RowNames), Some(Free)) = (unsafe { (native::<RowNamesFn>("DataTableRowNames"), native::<FreeFn>("FMemoryFree")) }) else { return None };
    let mut Found = None;
    unsafe {
        let mut Names = RawArray { Data: std::ptr::null_mut(), Num: 0, Max: 0 };
        RowNames(Table, &mut Names);
        for Index in 0..Names.Num.max(0) as usize {
            let Row = FindRow(Table, *(Names.Data.add(Index * 8) as *const u64));
            if !Row.is_null() && textString(Row.add(SubCategoryOffset)).eq_ignore_ascii_case(Wanted) {
                Found = Some(Row);
                break;
            }
        }
        if !Names.Data.is_null() {
            Free(Names.Data);
        }
    }
    Found
}

unsafe fn writeField(Buffer: *mut u8, Struct: usize, Name: &str, Text: &str, TextFromString: TextFromStringFn) {
    let Some(Found) = findProperty(Struct, Name) else { return };
    unsafe {
        match Found.TypeName.as_str() {
            "StrProperty" => writeString(Text, Buffer.add(Found.Offset)),
            "NameProperty" => *(Buffer.add(Found.Offset) as *mut u64) = if Text.is_empty() { 0 } else { makeFName(Text) },
            "TextProperty" => {
                let Wide = WideText::new(Text);
                TextFromString(Buffer.add(Found.Offset), Wide.string());
            }
            _ => {}
        }
    }
}

unsafe fn writeNumber<T: Copy>(Buffer: *mut u8, Struct: usize, Name: &str, Value: T) {
    if let Some(Found) = findProperty(Struct, Name)
        && Found.Size >= std::mem::size_of::<T>()
    {
        unsafe { std::ptr::write_unaligned(Buffer.add(Found.Offset) as *mut T, Value) };
    }
}

fn addRows(PageClass: &str) {
    let Wanted: Vec<(String, String, bool, String, String, String, f32, f32, f32, f32)> = match Settings.lock() {
        Ok(List) => List
            .iter()
            .filter(|Entry| pageInfo(Entry.Page).map(|(Class, ..)| Class == PageClass).unwrap_or(false))
            .map(|Entry| (Entry.key(), Entry.cvar(), Entry.Checkbox, Entry.Label.clone(), Entry.Description.clone(), Entry.Section.clone(), Entry.Initial, Entry.Min, Entry.Max, Entry.Step))
            .collect(),
        Err(_) => return,
    };
    if Wanted.is_empty() {
        return;
    }
    let Some(Page) = Settings.lock().ok().and_then(|List| List.iter().find(|Entry| pageInfo(Entry.Page).map(|(Class, ..)| Class == PageClass).unwrap_or(false)).map(|Entry| Entry.Page)) else { return };
    let Some((_, TablePath, SliderTemplate, CheckboxTemplate)) = pageInfo(Page) else { return };
    let (Some(AddRow), Some(FindRow), Some(Initialize), Some(Copy), Some(TextFromString)) = (unsafe {
        (
            native::<AddRowFn>("DataTableAddRow"),
            native::<FindRowFn>("DataTableFindRow"),
            native::<InitializeStructFn>("InitializeStruct"),
            native::<CopyStructFn>("CopyScriptStruct"),
            native::<TextFromStringFn>("TextFromString"),
        )
    }) else {
        return;
    };
    let TableClass = engineClass("DataTableClass");
    let mut Table = findObject(TableClass, TablePath);
    if Table == 0 {
        Table = loadObject(TableClass, TablePath);
    }
    let Audio = findObject(TableClass, "/Game/Blueprints/DataTables/Settings/DT_AudioSettings.DT_AudioSettings");
    let Some(RowStructProperty) = findProperty(TableClass, "RowStruct") else { return };
    if Table == 0 {
        writeWarn(&format!("mod settings: {TablePath} not found"));
        return;
    }
    let RowStruct = unsafe { *((Table + RowStructProperty.Offset) as *const usize) };
    let AudioStruct = if Audio != 0 { unsafe { *((Audio + RowStructProperty.Offset) as *const usize) } } else { 0 };
    let Size = unsafe { structSize(RowStruct) };
    let Some(SubCategory) = findProperty(RowStruct, "SubCategory") else { return };
    let template = |Checkbox: bool| -> *mut u8 {
        let Name = if Checkbox { CheckboxTemplate } else { SliderTemplate };
        if !Name.is_empty() {
            let Row = unsafe { FindRow(Table, makeFName(Name)) };
            if !Row.is_null() {
                return Row;
            }
        }
        if AudioStruct == RowStruct && Audio != 0 {
            return unsafe { FindRow(Audio, makeFName(if Checkbox { "LoudAmbientSounds" } else { "MasterVolume" })) };
        }
        std::ptr::null_mut()
    };
    let SliderStruct = findProperty(RowStruct, "SliderSettings").map(|Found| (Found.Offset, innerStruct(&Found)));
    let mut Added = 0;
    for (Key, CVar, Checkbox, Label, Description, Section, Initial, Min, Max, Step) in Wanted {
        let RowName = makeFName(&format!("SCIENCE_{}", Key.chars().map(|Letter| if Letter.is_ascii_alphanumeric() { Letter } else { '_' }).collect::<String>()));
        if !unsafe { FindRow(Table, RowName) }.is_null() {
            continue;
        }
        let Template = template(Checkbox);
        if Template.is_null() || Size == 0 {
            writeWarn(&format!("mod settings: no template row for {Key} on {PageClass}"));
            continue;
        }
        let Existing = sectionRow(Table, SubCategory.Offset, FindRow, &Section);
        let Buffer = vec![0u64; Size / 8 + 2].leak().as_mut_ptr() as *mut u8;
        unsafe {
            Initialize(RowStruct, Buffer, 1);
            Copy(RowStruct, Buffer, Template, 1);
            writeField(Buffer, RowStruct, "DisplayName", &Label, TextFromString);
            writeField(Buffer, RowStruct, "DisplayDescription", if Description.is_empty() { &Label } else { &Description }, TextFromString);
            match Existing {
                Some(Row) => {
                    let Shown = WideText::new(&textString(Row.add(SubCategory.Offset)));
                    TextFromString(Buffer.add(SubCategory.Offset), Shown.string());
                }
                None => writeField(Buffer, RowStruct, "SubCategory", &Section, TextFromString),
            }
            writeField(Buffer, RowStruct, "CVarName", &CVar, TextFromString);
            writeField(Buffer, RowStruct, "CVarVisibilityName", "", TextFromString);
            writeField(Buffer, RowStruct, "FeatureName", "", TextFromString);
            writeField(Buffer, RowStruct, "CVarDefaultValue", &if Checkbox { if Initial >= 0.5 { "1".to_string() } else { "0".to_string() } } else { format!("{Initial}") }, TextFromString);
            if let Some(Found) = findProperty(RowStruct, "bUnimplemented") {
                *Buffer.add(Found.Offset) &= !Found.BitMask;
            }
            if let Some(Found) = findProperty(RowStruct, "RestrictToPlatforms") {
                (*(Buffer.add(Found.Offset) as *mut RawArray)).Num = 0;
            }
            if !Checkbox && let Some((Offset, Inner)) = SliderStruct
                && Inner != 0
            {
                let Slider = Buffer.add(Offset);
                writeNumber(Slider, Inner, "MinSliderValue", Min);
                writeNumber(Slider, Inner, "MaxSliderValue", Max);
                writeNumber(Slider, Inner, "DefaultSliderValue", Initial);
                writeNumber(Slider, Inner, "SliderDelta", Step);
                writeNumber(Slider, Inner, "SliderFractionalDigits", if Step.fract() == 0.0 { 0i32 } else { 2i32 });
                writeNumber(Slider, Inner, "SliderMultiplier", 1.0f32);
            }
            AddRow(Table, RowName, Buffer);
        }
        Added += 1;
    }
    if Added > 0 {
        writeDebug(&format!("mod settings: {Added} row(s) added to {PageClass}"));
    }
}

fn readCVar(Name: &str, Checkbox: bool) -> Option<f32> {
    let Object = findObject(classByPath(""), Library);
    let Function = findFunction(Object, if Checkbox { "GetConsoleVariableBoolValue" } else { "GetConsoleVariableFloatValue" });
    if Object == 0 || Function == 0 {
        return None;
    }
    let Argument = findPropertyDeep(Function, "VariableName")?;
    let Result = findPropertyDeep(Function, "ReturnValue")?;
    let mut Buffer = vec![0u64; unsafe { structSize(Function) } / 8 + 2];
    let Pointer = Buffer.as_mut_ptr() as *mut u8;
    let Value = unsafe {
        initializeStruct(Function, Pointer);
        writeString(Name, Pointer.add(Argument.Offset));
        science_engine::callFunction(Object, Function, Pointer);
        let Read = if Checkbox { if *Pointer.add(Result.Offset) & Result.BitMask != 0 { 1.0 } else { 0.0 } } else { *(Pointer.add(Result.Offset) as *const f32) };
        destroyStruct(Function, Pointer);
        Read
    };
    Some(Value)
}

pub fn tick() {
    if let Ok(mut Last) = LastPoll.lock() {
        if Last.map(|When| When.elapsed() < PollEvery).unwrap_or(false) {
            return;
        }
        *Last = Some(Instant::now());
    }
    let Watched: Vec<(String, String, bool, f32)> = match Settings.lock() {
        Ok(List) => List.iter().filter(|Entry| Entry.Registered).map(|Entry| (Entry.key(), Entry.cvar(), Entry.Checkbox, Entry.Value)).collect(),
        Err(_) => return,
    };
    for (Key, CVar, Checkbox, Previous) in Watched {
        let Some(Current) = readCVar(&CVar, Checkbox) else { continue };
        if (Current - Previous).abs() < 1e-6 {
            continue;
        }
        let (Owner, Handlers) = match Settings.lock() {
            Ok(mut List) => match List.iter_mut().find(|Entry| Entry.key() == Key) {
                Some(Entry) => {
                    Entry.Value = Current;
                    (Entry.Owner.clone(), Entry.Handlers.clone())
                }
                None => continue,
            },
            Err(_) => continue,
        };
        if let Ok(mut Stored) = Saved.lock() {
            Stored.get_or_insert_with(HashMap::new).insert(Key.clone(), Current);
        }
        save();
        writeDebug(&format!("setting {Key} = {Current}"));
        for (Run, Data) in Handlers {
            withSource(&Owner, || unsafe { Run(Data.0, Current) });
        }
    }
}

pub fn start() {
    patchEvent(
        CoreSource,
        "W_SettingsPage_*_C:Construct",
        PatchMode::Override(Arc::new(|Call: &mut EventCall| {
            let Class = Call.className().to_string();
            addRows(&Class);
            Call.callOriginal();
        })),
    );
}
