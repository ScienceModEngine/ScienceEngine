use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use science::abi::Trigger;
use science::engine::Object;
use science::net::{self, NetMode};
use science::sandbox::{self, Kind, Ruleset, Setting};
use science::world::{self, Transform};
use science::worlds::{FacilityValue, WorldTypeSetting, typeValue};
use science_datatype::{EventCall, PatchMode, patchEvent};
use science_engine::{address, fnameToString, installDetour, makeFName};
use science_log::{CoreSource, debug as writeDebug, info as writeLog, warn as writeWarn, withSource};

const GameModeBegin: &str = "Abiotic_Survival_GameMode_C:ReceiveBeginPlay";
const ValuesArrived: &str = "AbioticWorldSettings:OnRep_SandboxValues";
const PlayerStartClass: &str = "/Script/Engine.PlayerStart";
const WorldStartClass: &str = "/Game/Blueprints/Environment/Special/Abiotic_WorldStart.Abiotic_WorldStart_C";
const DayNightClass: &str = "/Game/Blueprints/Environment/Systems/DayNightManager.DayNightManager_C";
const SunClass: &str = "/Script/Engine.DirectionalLight";
const SkyClass: &str = "/Script/Engine.SkyAtmosphere";
const SkyLightClass: &str = "/Script/Engine.SkyLight";
const FacilityName: &str = "Facility";
const DisplayClass: &str = "/Game/Blueprints/Environment/Special/3D_ItemDisplay_BP.3D_ItemDisplay_BP_C";
const ControllerClass: &str = "/Game/Blueprints/Meta/Abiotic_PlayerController.Abiotic_PlayerController_C";
const DisplayField: &str = "3DItemDisplayActor";
const DisplayPlace: [f64; 3] = [-200000.0, -200000.0, 200000.0];
const DisplayRetries: [u64; 3] = [1000, 4000, 10000];
const Movable: u8 = 2;

struct Opaque(*mut c_void);
unsafe impl Send for Opaque {}
unsafe impl Sync for Opaque {}

#[derive(Clone)]
struct Entry {
    Owner: String,
    Key: String,
    Name: String,
    Description: String,
    Map: String,
    Spawn: [f64; 3],
    Daylight: bool,
    Value: i32,
    Build: Trigger,
    Data: Arc<Opaque>,
}

static Types: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static Opening: Mutex<Option<i32>> = Mutex::new(None);
static BuiltWorld: AtomicUsize = AtomicUsize::new(0);
static OpenTrampoline: AtomicUsize = AtomicUsize::new(0);

type OpenLevelFn = unsafe extern "system" fn(usize, u64, bool, usize);

pub fn add(Owner: &str, Key: &str, Name: &str, Description: &str, Map: &str, Spawn: [f64; 3], Daylight: bool, Build: Trigger, Data: *mut c_void) -> Result<(), String> {
    if Key.trim().is_empty() || Map.trim().is_empty() {
        return Err("a world type needs a key and a map".into());
    }
    let Value = typeValue(Key);
    let Ok(mut List) = Types.lock() else { return Err("the world type list is unavailable".into()) };
    if let Some(Known) = List.iter().find(|Known| Known.Value == Value) {
        return Err(format!("world type {Key} clashes with {} from {}", Known.Key, Known.Owner));
    }
    List.push(Entry {
        Owner: Owner.to_string(),
        Key: Key.trim().to_string(),
        Name: if Name.is_empty() { Key.to_string() } else { Name.to_string() },
        Description: Description.to_string(),
        Map: Map.trim().to_string(),
        Spawn,
        Daylight,
        Value,
        Build,
        Data: Arc::new(Opaque(Data)),
    });
    writeDebug(&format!("worlds: {Owner} added world type {Key} ({Name}) on {Map}, value {Value}"));
    Ok(())
}

pub fn removeOwner(Owner: &str) {
    if let Ok(mut List) = Types.lock() {
        List.retain(|Known| Known.Owner != Owner);
    }
}

fn entryOf(Value: i32) -> Option<Entry> {
    Types.lock().ok()?.iter().find(|Known| Known.Value == Value).cloned()
}

fn resolve(Raw: &str) -> Option<i32> {
    let Wanted = Raw.trim().trim_matches('"');
    if Wanted.is_empty() {
        return None;
    }
    if let Ok(Number) = Wanted.parse::<f64>() {
        let Value = Number.round() as i32;
        if Value == FacilityValue {
            return None;
        }
        if entryOf(Value).is_some() {
            return Some(Value);
        }
        writeWarn(&format!("worlds: world type {Value} is not provided by any loaded mod; the normal map loads"));
        return None;
    }
    if Wanted.eq_ignore_ascii_case(FacilityName) {
        return None;
    }
    let Found = Types.lock().ok().and_then(|List| List.iter().find(|Known| Known.Key.eq_ignore_ascii_case(Wanted)).map(|Known| Known.Value));
    if Found.is_none() {
        writeWarn(&format!("worlds: world type {Wanted} is not provided by any loaded mod; the normal map loads"));
    }
    Found
}

fn iniValue(Text: &str) -> Option<String> {
    Text.lines().find_map(|Line| {
        let (Key, Value) = Line.split_once('=')?;
        Key.trim().eq_ignore_ascii_case(WorldTypeSetting).then(|| Value.trim().to_string())
    })
}

fn commandLineValue() -> Option<String> {
    let Prefix = format!("-{WorldTypeSetting}=").to_ascii_lowercase();
    std::env::args().find_map(|Argument| Argument.to_ascii_lowercase().starts_with(&Prefix).then(|| Argument[Prefix.len()..].to_string()))
}

fn chosen() -> (String, Option<i32>) {
    let World = science_server::activeWorldName();
    if let Some(Forced) = commandLineValue() {
        return (World, resolve(&Forced));
    }
    let Saved = science_server::worldFolderOf(&World).and_then(|Folder| std::fs::read_to_string(Folder.join("SandboxSettings.ini")).ok()).and_then(|Text| iniValue(&Text));
    let Value = Saved.as_deref().and_then(resolve);
    (World, Value)
}

fn shortName(Path: &str) -> &str {
    let Last = Path.rsplit('/').next().unwrap_or(Path);
    Last.split('.').next().unwrap_or(Last)
}

unsafe extern "system" fn openLevelDetour(Context: usize, LevelName: u64, Absolute: bool, Options: usize) {
    let Name = unsafe { fnameToString(&LevelName as *const u64 as usize) };
    let mut Target = LevelName;
    if shortName(&Name).eq_ignore_ascii_case(FacilityName) {
        let (World, Picked) = chosen();
        if let Ok(mut Slot) = Opening.lock() {
            *Slot = Picked;
        }
        if let Some(Found) = Picked.and_then(entryOf) {
            Target = makeFName(&Found.Map);
            writeLog(&format!("worlds: {World} is a {} world ({}); opening {} instead of {Name}", Found.Name, Found.Key, Found.Map));
        }
    } else if let Ok(mut Slot) = Opening.lock() {
        *Slot = None;
    }
    let Original: OpenLevelFn = unsafe { std::mem::transmute(OpenTrampoline.load(Ordering::Acquire)) };
    unsafe { Original(Context, Target, Absolute, Options) }
}

fn opening() -> Option<Entry> {
    let Value = Opening.lock().ok().and_then(|Slot| *Slot)?;
    let Found = entryOf(Value)?;
    let Here = science::engine::world()?.name();
    shortName(&Found.Map).eq_ignore_ascii_case(&Here).then_some(Found)
}

fn daylight() -> usize {
    let mut Made = 0;
    if let Some(Sun) = world::spawn(SunClass, Transform::at([0.0, 0.0, 20000.0]).rotated(-50.0, 35.0, 0.0)) {
        if let Some(Light) = Sun.component("LightComponent") {
            world::setMobility(Light, Movable);
            Light.call("SetAtmosphereSunLight", |Arguments| {
                Arguments.setBool("bNewValue", true);
            });
        }
        Made += 1;
    }
    if world::spawn(SkyClass, Transform::at([0.0, 0.0, 0.0])).is_some() {
        Made += 1;
    }
    if let Some(Sky) = world::spawn(SkyLightClass, Transform::at([0.0, 0.0, 1000.0])) {
        if let Some(Light) = Sky.component("LightComponent") {
            world::setMobility(Light, Movable);
            Light.setBool("bRealTimeCapture", true);
            Light.call("RecaptureSky", |_| {});
        }
        Made += 1;
    }
    Made
}

const DisplayTemplate: &str = "/Game/Blueprints/Environment/Special/3D_ItemDisplay_BP.3D_ItemDisplay_BP_C:Item_RenderTarget_GEN_VARIABLE";
const SkyFlags: [&str; 4] = ["Atmosphere", "Fog", "Cloud", "VolumetricFog"];

fn hideSkyFromDisplayTemplate() -> bool {
    if world::classOf(DisplayClass).is_none() {
        return false;
    }
    let Some(Template) = Object::find(DisplayTemplate) else { return false };
    let Some(mut Settings) = science::table::List::of(Template, "ShowFlagSettings") else { return false };
    for Flag in SkyFlags {
        let Known = (0..Settings.len()).find(|Index| Settings.element(*Index).and_then(|Item| Item.getString("ShowFlagName")).as_deref() == Some(Flag));
        let Index = match Known {
            Some(Found) => Found,
            None => match Settings.push() {
                Some(Added) => Added,
                None => continue,
            },
        };
        if let Some(mut Item) = Settings.element(Index) {
            Item.setString("ShowFlagName", Flag);
            Item.setBool("Enabled", false);
        }
    }
    true
}

fn itemDisplay() -> Option<Object> {
    science::engine::actorsOf(DisplayClass).into_iter().next().or_else(|| {
        let Hidden = hideSkyFromDisplayTemplate();
        writeDebug(&format!("worlds: crafting preview without sky {Hidden}"));
        world::spawn(DisplayClass, Transform::at(DisplayPlace)).map(|Made| Made.object())
    })
}

fn linkItemDisplay() -> usize {
    if net::mode() == NetMode::DedicatedServer {
        return 0;
    }
    let Some(Display) = itemDisplay() else {
        writeWarn("worlds: the crafting preview could not be set up");
        return 0;
    };
    science::engine::actorsOf(ControllerClass)
        .into_iter()
        .filter(|Controller| Controller.getObject(DisplayField).is_none() && Controller.set::<usize>(DisplayField, Display.address()))
        .count()
}

fn setUpLocal() {
    let Linked = linkItemDisplay();
    writeDebug(&format!("worlds: crafting preview ready, {Linked} controller(s) linked"));
    let Here = science::engine::world().map(|Found| Found.address()).unwrap_or(0);
    for Delay in DisplayRetries {
        science::engine::runLater(std::time::Duration::from_millis(Delay), move || {
            if science::engine::world().map(|Found| Found.address()) == Some(Here) {
                linkItemDisplay();
            }
        });
    }
}

fn runBuild(Found: &Entry) {
    if let Some(Here) = science::engine::world() {
        BuiltWorld.store(Here.address(), Ordering::Release);
    }
    let Data = Found.Data.clone();
    let Build = Found.Build;
    withSource(&Found.Owner, || unsafe { Build(Data.0) });
}

fn prepare(GameMode: usize, Found: &Entry) {
    let Mode = Object(GameMode);
    let Saving = Mode.setBool("DebugSaving", true);
    let Starts = [world::spawn(PlayerStartClass, Transform::at(Found.Spawn)).is_some(), world::spawn(WorldStartClass, Transform::at(Found.Spawn)).is_some()];
    let Clock = world::spawn(DayNightClass, Transform::at([0.0, 0.0, 0.0]));
    let Running = Clock.map(|Manager| Manager.object().setBool("HavePlayersLeftStartingZone", true)).unwrap_or(false);
    let Stored = sandbox::setInt(WorldTypeSetting, Found.Value);
    let Lights = if net::mode() != NetMode::DedicatedServer && Found.Daylight { daylight() } else { 0 };
    if net::mode() != NetMode::DedicatedServer {
        setUpLocal();
    }
    let Applied = Mode
        .call("LevelLoad_ApplySavedWorldData", |Arguments| {
            Arguments.setString("LevelName", shortName(&Found.Map));
            Arguments.set::<i32>("Iteration (0-4)", 0);
            Arguments.setBool("DoAllIterationsAtOnce", true);
            Arguments.setBool("Persistent", true);
        })
        .is_some();
    let Loaded = Mode.setBool("PersistentSaveDataLoaded", true);
    writeLog(&format!(
        "worlds: {} world started; saving {Saving}, save applied {Applied}, loaded {Loaded}, player start {}, world start {}, day and night {} (clock running {Running}), type stored {Stored}, {Lights} sky actor(s)",
        Found.Name,
        Starts[0],
        Starts[1],
        Clock.is_some()
    ));
}

fn onGameModeBegin(Call: &mut EventCall) {
    let Found = opening();
    if let Some(Found) = &Found {
        prepare(Call.Object, Found);
    }
    Call.callOriginal();
    if let Some(Found) = &Found {
        runBuild(Found);
    }
}

fn onValuesArrived(_: &mut EventCall) {
    if net::mode() != NetMode::Client {
        return;
    }
    science_engine::runOnGameThread(|| {
        let Some(Here) = science::engine::world() else { return };
        if BuiltWorld.load(Ordering::Acquire) == Here.address() {
            return;
        }
        let Value = sandbox::getInt(WorldTypeSetting);
        if Value == FacilityValue {
            return;
        }
        BuiltWorld.store(Here.address(), Ordering::Release);
        let Some(Found) = entryOf(Value) else {
            writeWarn(&format!("worlds: this server uses world type {Value}, which no mod here provides"));
            return;
        };
        let Lights = if Found.Daylight { daylight() } else { 0 };
        setUpLocal();
        writeLog(&format!("worlds: joined a {} world ({}); {Lights} sky actor(s)", Found.Name, Found.Key));
        runBuild(&Found);
    });
}

unsafe extern "C" fn optionSetup(_: *mut c_void) {
    defineOption();
}

fn defineOption() {
    let Listed: Vec<(String, i32, String)> = Types.lock().map(|List| List.iter().map(|Known| (Known.Name.clone(), Known.Value, Known.Description.clone())).collect()).unwrap_or_default();
    if Listed.is_empty() {
        return;
    }
    let mut Options = vec![("Facility".to_string(), FacilityValue.to_string())];
    Options.extend(Listed.iter().map(|(Name, Value, _)| (Name.clone(), Value.to_string())));
    let Notes: Vec<String> = Listed.iter().filter(|(_, _, Text)| !Text.is_empty()).map(|(Name, _, Text)| format!("{Name}: {Text}")).collect();
    let mut Description = "The map this world is played on. Facility is the normal game; the others come from mods. Changing it later opens the other map; each map keeps its own save.".to_string();
    if !Notes.is_empty() {
        Description = format!("{Description}\n\n{}", Notes.join("\n"));
    }
    let Wanted = Setting {
        Key: WorldTypeSetting.to_string(),
        Name: "World Type".to_string(),
        Description,
        Section: "World".to_string(),
        Kind: Kind::Choice,
        Default: FacilityValue.to_string(),
        Minimum: 0.0,
        Maximum: Listed.iter().map(|(_, Value, _)| *Value).max().unwrap_or(0) as f64,
        Step: 1.0,
        Digits: 0,
        Options,
        Ruleset: Ruleset::Normal,
    };
    if !Wanted.register() {
        writeWarn("worlds: the World Type sandbox setting could not be added");
    }
}

pub fn afterModsStarted() {
    let Count = Types.lock().map(|List| List.len()).unwrap_or(0);
    if Count == 0 {
        return;
    }
    crate::mods::onTablesCore(optionSetup);
    writeLog(&format!("worlds: {Count} world type(s) from mods; pick one with the World Type sandbox setting"));
}

pub fn start() {
    let Target = address("OpenLevel");
    if Target == 0 {
        writeWarn("worlds: OpenLevel was not found; mod world types cannot replace the map");
        return;
    }
    if let Err(Problem) = unsafe { installDetour(Target, openLevelDetour as *const () as usize, &OpenTrampoline) } {
        writeWarn(&format!("worlds: {Problem}"));
        return;
    }
    patchEvent(CoreSource, GameModeBegin, PatchMode::Override(Arc::new(onGameModeBegin)));
    patchEvent(CoreSource, ValuesArrived, PatchMode::Extend(Arc::new(onValuesArrived)));
    writeDebug("worlds: map opening hooked");
}
