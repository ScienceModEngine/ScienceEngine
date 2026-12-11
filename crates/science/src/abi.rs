use std::ffi::c_void;

pub const AbiVersion: u32 = 15;
pub const MinimumAbi: u32 = 2;

pub type ModHandle = usize;
pub type CallHandle = *mut c_void;
pub type Handler = unsafe extern "C" fn(UserData: *mut c_void, Call: CallHandle);
pub type Trigger = unsafe extern "C" fn(UserData: *mut c_void);
pub type ValueHandler = unsafe extern "C" fn(UserData: *mut c_void, Value: f32);
pub type UiHandler = unsafe extern "C" fn(UserData: *mut c_void, Target: u64, Event: u32, Value: f32);
pub type NetHandler = unsafe extern "C" fn(UserData: *mut c_void, Client: u64, Data: *const u8, Size: usize);
pub type ObjectHandler = unsafe extern "C" fn(UserData: *mut c_void, Object: usize);
pub type GameEventHandler = unsafe extern "C" fn(UserData: *mut c_void, Event: u32, Client: u64, Detail: Text);

pub const NetStandalone: u32 = 0;
pub const NetDedicatedServer: u32 = 1;
pub const NetListenServer: u32 = 2;
pub const NetClient: u32 = 3;
pub const SendToServer: u64 = 0;
pub const SendToEveryone: u64 = u64::MAX;
pub const ListenOnServer: u32 = 0;
pub const ListenOnClient: u32 = 1;
pub const GamePlayerJoined: u32 = 0;
pub const GamePlayerLeft: u32 = 1;
pub const GamePlayerSaved: u32 = 2;
pub const GameWorldLoaded: u32 = 3;
pub const GameWorldSaved: u32 = 4;
pub const GameWorldUnloaded: u32 = 5;
pub const GameMapLoaded: u32 = 6;
pub const GameMapUnloaded: u32 = 7;
pub const GameConnected: u32 = 8;
pub const GameDisconnected: u32 = 9;
pub const ClientTextName: u32 = 0;
pub const ClientTextSaveId: u32 = 1;
pub const ClientTextMods: u32 = 2;
pub const ClientObjectController: u32 = 0;
pub const ClientObjectPlayerState: u32 = 1;
pub const ClientObjectSave: u32 = 2;
pub const ClientFlagLocal: u32 = 0;
pub const CallObjectTarget: u32 = 0;
pub const CallObjectFunction: u32 = 1;
pub const CallObjectParams: u32 = 2;
pub const ClientFlagScience: u32 = 1;
pub const DataWorld: u64 = 0;
pub const ServerTextMods: u32 = 0;

pub const LoaderReady: u32 = 0;
pub const LoaderEngineReady: u32 = 1;
pub const LoaderTitleScreen: u32 = 2;

pub const ElementRect: u32 = 0;
pub const ElementImage: u32 = 1;
pub const ElementText: u32 = 2;
pub const ElementMaterial: u32 = 3;
pub const ElementShader: u32 = 4;
pub const ElementEffect: u32 = 5;
pub const ElementTexture: u32 = 6;

pub const PropVisible: u32 = 0;
pub const PropPosition: u32 = 1;
pub const PropSize: u32 = 2;
pub const PropColor: u32 = 3;
pub const PropRotation: u32 = 4;
pub const PropAnchor: u32 = 5;
pub const PropScale: u32 = 6;
pub const PropAlpha: u32 = 7;
pub const PropLayer: u32 = 8;
pub const PropCursor: u32 = 9;
pub const PropInteractive: u32 = 10;
pub const PropText: u32 = 11;
pub const PropFont: u32 = 12;
pub const PropFontSize: u32 = 13;
pub const PropAlign: u32 = 14;
pub const PropTextShadow: u32 = 15;
pub const PropOutline: u32 = 16;
pub const PropImage: u32 = 17;
pub const PropCoords: u32 = 18;
pub const PropPixelated: u32 = 19;
pub const PropRadius: u32 = 20;
pub const PropBorder: u32 = 21;
pub const PropGradient: u32 = 22;
pub const PropShadow: u32 = 23;
pub const PropMaterial: u32 = 24;
pub const PropMaterialScalar: u32 = 25;
pub const PropMaterialVector: u32 = 26;
pub const PropMaterialTexture: u32 = 27;
pub const PropHovered: u32 = 28;
pub const PropTextSize: u32 = 29;
pub const PropShader: u32 = 30;
pub const PropShaderParam: u32 = 31;
pub const PropShaderTexture: u32 = 32;

pub const AnchorTopLeft: u32 = 0;
pub const AnchorTop: u32 = 1;
pub const AnchorTopRight: u32 = 2;
pub const AnchorLeft: u32 = 3;
pub const AnchorCenter: u32 = 4;
pub const AnchorRight: u32 = 5;
pub const AnchorBottomLeft: u32 = 6;
pub const AnchorBottom: u32 = 7;
pub const AnchorBottomRight: u32 = 8;

pub const EventHoverStart: u32 = 0;
pub const EventHoverEnd: u32 = 1;
pub const EventPress: u32 = 2;
pub const EventRelease: u32 = 3;
pub const EventClick: u32 = 4;
pub const EventDestroyed: u32 = 5;

pub const LevelInfo: u32 = 0;
pub const LevelWarn: u32 = 1;
pub const LevelError: u32 = 2;
pub const LevelCrash: u32 = 3;
pub const LevelDebug: u32 = 4;

pub const KindEvent: u32 = 0;
pub const KindKey: u32 = 1;

pub const ModeExtend: u32 = 0;
pub const ModeOverride: u32 = 1;
pub const ModeRemove: u32 = 2;

pub const FieldTarget: u32 = 0;
pub const FieldObject: u32 = 1;
pub const FieldKey: u32 = 2;
pub const FieldAction: u32 = 3;
pub const FieldSource: u32 = 4;

pub const SideClient: u32 = 1;
pub const SideServer: u32 = 2;
pub const SideBoth: u32 = 3;

pub const ObjectName: u32 = 0;
pub const ObjectClassName: u32 = 1;
pub const ObjectLinkClass: u32 = 0;
pub const ObjectLinkOuter: u32 = 1;
pub const ObjectLinkSuper: u32 = 2;
pub const ObjectLinkAlive: u32 = 3;

pub const PageAudio: u32 = 0;
pub const PageGameplay: u32 = 1;
pub const PageVideo: u32 = 2;
pub const PageControls: u32 = 3;
pub const PageAccessibility: u32 = 4;

pub const SettingSlider: u32 = 0;
pub const SettingCheckbox: u32 = 1;

pub const StateNone: u32 = 0;
pub const StatePressed: u32 = 1;
pub const StateReleased: u32 = 2;
pub const StateRepeat: u32 = 3;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Text {
    pub Data: *const u8,
    pub Length: usize,
}

impl Text {
    pub const fn from(Value: &str) -> Text {
        Text { Data: Value.as_ptr(), Length: Value.len() }
    }

    pub unsafe fn read(&self) -> String {
        if self.Data.is_null() || self.Length == 0 {
            return String::new();
        }
        String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(self.Data, self.Length) }).into_owned()
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FieldEntry {
    pub Field: usize,
    pub Name: u64,
    pub Type: u64,
    pub Offset: usize,
    pub Size: usize,
    pub Flags: u64,
    pub ArrayDim: u32,
    pub BitMask: u8,
}

impl FieldEntry {
    pub const fn empty() -> FieldEntry {
        FieldEntry { Field: 0, Name: 0, Type: 0, Offset: 0, Size: 0, Flags: 0, ArrayDim: 0, BitMask: 0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PropertyInfo {
    pub Offset: usize,
    pub Size: usize,
    pub Flags: u64,
    pub BitMask: u8,
    pub TypeLength: u8,
    pub TypeName: [u8; 62],
}

impl PropertyInfo {
    pub const fn empty() -> PropertyInfo {
        PropertyInfo { Offset: 0, Size: 0, Flags: 0, BitMask: 0, TypeLength: 0, TypeName: [0; 62] }
    }

    pub fn typeName(&self) -> String {
        String::from_utf8_lossy(&self.TypeName[..(self.TypeLength as usize).min(self.TypeName.len())]).into_owned()
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Dependency {
    pub Spec: Text,
    pub Optional: bool,
}

unsafe impl Sync for Dependency {}

impl Dependency {
    pub const fn required(Spec: &'static str) -> Dependency {
        Dependency { Spec: Text::from(Spec), Optional: false }
    }

    pub const fn optional(Spec: &'static str) -> Dependency {
        Dependency { Spec: Text::from(Spec), Optional: true }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WorldTypeSpec {
    pub Key: Text,
    pub Name: Text,
    pub Description: Text,
    pub Map: Text,
    pub Spawn: [f64; 3],
    pub Daylight: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SettingSpec {
    pub Page: u32,
    pub Kind: u32,
    pub Name: Text,
    pub Label: Text,
    pub Description: Text,
    pub Section: Text,
    pub Initial: f32,
    pub Min: f32,
    pub Max: f32,
    pub Step: f32,
}

#[repr(C)]
pub struct ModInfo {
    pub Abi: u32,
    pub Identity: Text,
    pub Name: Text,
    pub Version: Text,
    pub Side: u32,
}

#[repr(C)]
pub struct Api {
    pub Abi: u32,
    pub log: unsafe extern "C" fn(Mod: ModHandle, Level: u32, Message: Text),
    pub alert: unsafe extern "C" fn(Mod: ModHandle, Title: Text, Detail: Text),
    pub fail: unsafe extern "C" fn(Mod: ModHandle, Reason: Text),
    pub patch: unsafe extern "C" fn(Mod: ModHandle, Kind: u32, Target: Text, Mode: u32, Run: Option<Handler>, UserData: *mut c_void) -> u64,
    pub unpatch: unsafe extern "C" fn(Mod: ModHandle, Id: u64) -> bool,
    pub keybind: unsafe extern "C" fn(Mod: ModHandle, Section: Text, Name: Text, Default: Text, Run: Trigger, UserData: *mut c_void) -> bool,
    pub keyDown: unsafe extern "C" fn(Key: Text) -> bool,
    pub callOriginal: unsafe extern "C" fn(Call: CallHandle),
    pub callText: unsafe extern "C" fn(Call: CallHandle, Field: u32, Out: *mut u8, Capacity: usize) -> usize,
    pub callSetText: unsafe extern "C" fn(Call: CallHandle, Field: u32, Value: Text) -> bool,
    pub callParam: unsafe extern "C" fn(Call: CallHandle, Name: Text, Size: *mut usize) -> *mut u8,
    pub callState: unsafe extern "C" fn(Call: CallHandle) -> u32,
    pub symbol: unsafe extern "C" fn(Name: Text) -> usize,
    pub imageBase: unsafe extern "C" fn() -> usize,
    pub hookNative: unsafe extern "C" fn(Target: usize, Replacement: usize, Original: *mut usize) -> bool,
    pub isGameThread: unsafe extern "C" fn() -> bool,
    pub runOnGameThread: unsafe extern "C" fn(Run: Trigger, UserData: *mut c_void),
    pub findObject: unsafe extern "C" fn(Class: Text, Path: Text) -> usize,
    pub loadObject: unsafe extern "C" fn(Class: Text, Path: Text) -> usize,
    pub objectText: unsafe extern "C" fn(Object: usize, What: u32, Out: *mut u8, Capacity: usize) -> usize,
    pub objectLink: unsafe extern "C" fn(Object: usize, What: u32) -> usize,
    pub findFunction: unsafe extern "C" fn(Object: usize, Name: Text) -> usize,
    pub callFunction: unsafe extern "C" fn(Object: usize, Function: usize, Params: *mut u8),
    pub property: unsafe extern "C" fn(Struct: usize, Name: Text, Out: *mut PropertyInfo) -> bool,
    pub structSize: unsafe extern "C" fn(Struct: usize) -> usize,
    pub initStruct: unsafe extern "C" fn(Struct: usize, Memory: *mut u8),
    pub destroyStruct: unsafe extern "C" fn(Struct: usize, Memory: *mut u8),
    pub makeName: unsafe extern "C" fn(Value: Text) -> u64,
    pub nameText: unsafe extern "C" fn(Name: u64, Out: *mut u8, Capacity: usize) -> usize,
    pub makeString: unsafe extern "C" fn(Value: Text, Out: *mut u8),
    pub makeText: unsafe extern "C" fn(Value: Text, Out: *mut u8),
    pub publish: unsafe extern "C" fn(Mod: ModHandle, Name: Text, Version: u32, Table: *const c_void) -> bool,
    pub lookup: unsafe extern "C" fn(Mod: ModHandle, Identity: Text, Name: Text, Version: *mut u32) -> *const c_void,
    pub modLoaded: unsafe extern "C" fn(Identity: Text, Version: *mut u8, Capacity: usize) -> usize,
    pub addSetting: unsafe extern "C" fn(Mod: ModHandle, Spec: *const SettingSpec) -> bool,
    pub settingValue: unsafe extern "C" fn(Mod: ModHandle, Name: Text) -> f32,
    pub onSetting: unsafe extern "C" fn(Mod: ModHandle, Name: Text, Run: ValueHandler, UserData: *mut c_void) -> bool,
    pub uiCreatePanel: unsafe extern "C" fn(Mod: ModHandle, Name: Text) -> u64,
    pub uiCreateElement: unsafe extern "C" fn(Mod: ModHandle, Panel: u64, Kind: u32, Name: Text) -> u64,
    pub uiDestroy: unsafe extern "C" fn(Mod: ModHandle, Target: u64) -> bool,
    pub uiSet: unsafe extern "C" fn(Mod: ModHandle, Target: u64, Property: u32, Values: *const f32, Count: usize, Value: Text) -> bool,
    pub uiGet: unsafe extern "C" fn(Mod: ModHandle, Target: u64, Property: u32, Out: *mut f32, Capacity: usize) -> usize,
    pub uiOnEvent: unsafe extern "C" fn(Mod: ModHandle, Target: u64, Run: UiHandler, UserData: *mut c_void) -> bool,
    pub uiScreen: unsafe extern "C" fn(Out: *mut f32) -> bool,
    pub loadingStep: unsafe extern "C" fn(Mod: ModHandle, Step: Text),
    pub loadingProgress: unsafe extern "C" fn(Mod: ModHandle, Fraction: f32),
    pub netMode: unsafe extern "C" fn() -> u32,
    pub netSend: unsafe extern "C" fn(Mod: ModHandle, Channel: Text, Target: u64, Data: *const u8, Size: usize) -> bool,
    pub netListen: unsafe extern "C" fn(Mod: ModHandle, Channel: Text, Side: u32, Run: NetHandler, UserData: *mut c_void) -> bool,
    pub clientList: unsafe extern "C" fn(Out: *mut u64, Capacity: usize) -> usize,
    pub clientText: unsafe extern "C" fn(Client: u64, What: u32, Out: *mut u8, Capacity: usize) -> usize,
    pub clientObject: unsafe extern "C" fn(Client: u64, What: u32) -> usize,
    pub clientFlag: unsafe extern "C" fn(Client: u64, What: u32) -> bool,
    pub clientKick: unsafe extern "C" fn(Client: u64, Reason: Text) -> bool,
    pub onGameEvent: unsafe extern "C" fn(Mod: ModHandle, Run: GameEventHandler, UserData: *mut c_void) -> bool,
    pub dataGet: unsafe extern "C" fn(Mod: ModHandle, Scope: u64, Key: Text, Out: *mut u8, Capacity: usize) -> isize,
    pub dataSet: unsafe extern "C" fn(Mod: ModHandle, Scope: u64, Key: Text, Data: *const u8, Size: usize) -> bool,
    pub dataRemove: unsafe extern "C" fn(Mod: ModHandle, Scope: u64, Key: Text) -> bool,
    pub serverText: unsafe extern "C" fn(What: u32, Out: *mut u8, Capacity: usize) -> usize,
    pub currentWorld: unsafe extern "C" fn() -> usize,
    pub consoleCommand: unsafe extern "C" fn(Command: Text) -> bool,
    pub loadingShader: unsafe extern "C" fn(Mod: ModHandle, Name: Text, Source: Text) -> bool,
    pub assetReplaceTexture: unsafe extern "C" fn(Mod: ModHandle, Target: Text, Image: Text) -> bool,
    pub assetOnLoad: unsafe extern "C" fn(Mod: ModHandle, Target: Text, Run: ObjectHandler, UserData: *mut c_void) -> bool,
    pub objectKeep: unsafe extern "C" fn(Object: usize, Keep: bool) -> bool,
    pub uiObject: unsafe extern "C" fn(Mod: ModHandle, Target: u64) -> usize,
    pub imageObject: unsafe extern "C" fn(Mod: ModHandle, Image: Text) -> usize,
    pub propertyInner: unsafe extern "C" fn(Struct: usize, Name: Text, Out: *mut PropertyInfo) -> usize,
    pub copyStruct: unsafe extern "C" fn(Struct: usize, Dest: *mut u8, Source: *const u8),
    pub arrayResize: unsafe extern "C" fn(Struct: usize, Name: Text, Container: *mut u8, Count: usize) -> *mut u8,
    pub objectsOf: unsafe extern "C" fn(Class: usize, Out: *mut usize, Capacity: usize) -> usize,
    pub objectIsA: unsafe extern "C" fn(Object: usize, Class: usize) -> bool,
    pub textValue: unsafe extern "C" fn(Pointer: *const u8, Out: *mut u8, Capacity: usize) -> usize,
    pub tableRowNames: unsafe extern "C" fn(Table: usize, Out: *mut u64, Capacity: usize) -> usize,
    pub tableRow: unsafe extern "C" fn(Table: usize, Name: u64) -> *mut u8,
    pub tableAddRow: unsafe extern "C" fn(Mod: ModHandle, Table: usize, Name: u64, Row: *const u8) -> bool,
    pub tableRemoveRow: unsafe extern "C" fn(Mod: ModHandle, Table: usize, Name: u64) -> bool,
    pub callObject: unsafe extern "C" fn(Call: CallHandle, What: u32) -> usize,
    pub onTables: unsafe extern "C" fn(Mod: ModHandle, Run: Trigger, UserData: *mut c_void) -> bool,
    pub addWorldType: unsafe extern "C" fn(Mod: ModHandle, Spec: *const WorldTypeSpec, Build: Trigger, UserData: *mut c_void) -> bool,
    pub assetBytes: unsafe extern "C" fn(Mod: ModHandle, Path: Text, Out: *mut u8, Capacity: usize) -> usize,
    pub modList: unsafe extern "C" fn(Out: *mut u8, Capacity: usize) -> usize,
    pub onLoaderEvent: unsafe extern "C" fn(Mod: ModHandle, Kind: u32, Run: Trigger, UserData: *mut c_void) -> bool,
    pub fieldList: unsafe extern "C" fn(Struct: usize, Out: *mut FieldEntry, Capacity: usize) -> usize,
    pub childList: unsafe extern "C" fn(Struct: usize, Out: *mut usize, Capacity: usize) -> usize,
    pub patchMemory: unsafe extern "C" fn(Address: usize, Bytes: *const u8, Size: usize) -> bool,
}
