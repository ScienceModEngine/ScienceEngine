#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

pub const SdkVersion: &str = env!("CARGO_PKG_VERSION");

pub mod abi;
pub mod camera;
pub mod effects;
pub mod entities;
pub mod engine;
pub mod guns;
pub mod interact;
mod game;
pub mod nav;
pub mod net;
pub mod npcs;
pub mod raw;
pub mod render;
pub mod table;
pub mod player;
pub mod projectiles;
pub mod items;
pub mod loot;
pub mod models;
pub mod modifiers;
pub mod mods;
pub mod recipes;
pub mod benches;
pub mod bodies;
pub mod bots;
pub mod character;
pub mod sandbox;
pub mod skinned;
pub mod sound;
pub mod status;
pub mod world;
pub mod worlds;
pub mod ui;
mod keys;

pub use game::{Action, KeybindSection, TitleButton};
pub use keys::Key;

use std::any::Any;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use abi::{Api, CallHandle, ModHandle, Text};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Client,
    Server,
    Both,
}

impl Side {
    pub const fn code(self) -> u32 {
        match self {
            Side::Client => abi::SideClient,
            Side::Server => abi::SideServer,
            Side::Both => abi::SideBoth,
        }
    }

    pub fn fromCode(Code: u32) -> Option<Side> {
        match Code {
            abi::SideClient => Some(Side::Client),
            abi::SideServer => Some(Side::Server),
            abi::SideBoth => Some(Side::Both),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Side::Client => "client",
            Side::Server => "server",
            Side::Both => "both",
        }
    }
}

pub(crate) struct Link {
    pub(crate) Table: &'static Api,
    pub(crate) Handle: ModHandle,
}

static Linked: OnceLock<Link> = OnceLock::new();
static PanicAlerted: AtomicBool = AtomicBool::new(false);

pub(crate) fn link() -> Option<&'static Link> {
    Linked.get()
}

pub trait Target {
    fn pattern(&self) -> String;
}

impl Target for &str {
    fn pattern(&self) -> String {
        self.to_string()
    }
}

impl Target for String {
    fn pattern(&self) -> String {
        self.clone()
    }
}

impl Target for TitleButton {
    fn pattern(&self) -> String {
        self.target().to_string()
    }
}

impl Target for Action {
    fn pattern(&self) -> String {
        self.target()
    }
}

impl Target for Key {
    fn pattern(&self) -> String {
        self.name().to_string()
    }
}

pub trait Section {
    fn sectionName(&self) -> String;
}

impl Section for &str {
    fn sectionName(&self) -> String {
        self.to_string()
    }
}

impl Section for String {
    fn sectionName(&self) -> String {
        self.clone()
    }
}

impl Section for KeybindSection {
    fn sectionName(&self) -> String {
        self.name().to_string()
    }
}

pub unsafe trait Interface: Sized + Sync + 'static {
    const Name: &'static str;
    const Version: u32;
}

pub fn import<T: Interface>(Identity: &str) -> Result<&'static T, String> {
    let Some(Link) = link() else { return Err("SCIENCE! is not linked".into()) };
    let mut Published = 0u32;
    let Table = unsafe { (Link.Table.lookup)(Link.Handle, Text::from(Identity), Text::from(T::Name), &mut Published) };
    if Table.is_null() {
        return Err(format!("{Identity} does not provide the {} interface (is it installed and listed in Depends?)", T::Name));
    }
    if Published < T::Version {
        return Err(format!("{Identity} provides {} version {Published}, this mod needs version {} or newer", T::Name, T::Version));
    }
    Ok(unsafe { &*(Table as *const T) })
}

pub fn modVersion(Identity: &str) -> Option<String> {
    let Link = link()?;
    let mut Buffer = vec![0u8; 64];
    let Length = unsafe { (Link.Table.modLoaded)(Text::from(Identity), Buffer.as_mut_ptr(), Buffer.len()) };
    if Length == 0 {
        return None;
    }
    Buffer.truncate(Length.min(Buffer.len()));
    Some(String::from_utf8_lossy(&Buffer).into_owned())
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SettingsPage {
    Audio,
    Gameplay,
    Video,
    Controls,
    Accessibility,
}

impl SettingsPage {
    pub const fn code(self) -> u32 {
        match self {
            SettingsPage::Audio => abi::PageAudio,
            SettingsPage::Gameplay => abi::PageGameplay,
            SettingsPage::Video => abi::PageVideo,
            SettingsPage::Controls => abi::PageControls,
            SettingsPage::Accessibility => abi::PageAccessibility,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Setting {
    pub Page: SettingsPage,
    pub Checkbox: bool,
    pub Name: String,
    pub Label: String,
    pub Description: String,
    pub Section: String,
    pub Initial: f32,
    pub Min: f32,
    pub Max: f32,
    pub Step: f32,
}

impl Setting {
    pub fn slider(Page: SettingsPage, Name: &str, Label: &str) -> Setting {
        Setting { Page, Checkbox: false, Name: Name.to_string(), Label: Label.to_string(), Description: String::new(), Section: String::new(), Initial: 50.0, Min: 0.0, Max: 100.0, Step: 1.0 }
    }

    pub fn checkbox(Page: SettingsPage, Name: &str, Label: &str) -> Setting {
        Setting { Page, Checkbox: true, Name: Name.to_string(), Label: Label.to_string(), Description: String::new(), Section: String::new(), Initial: 0.0, Min: 0.0, Max: 1.0, Step: 1.0 }
    }

    pub fn range(mut self, Min: f32, Max: f32) -> Setting {
        self.Min = Min;
        self.Max = Max;
        self
    }

    pub fn initial(mut self, Value: f32) -> Setting {
        self.Initial = Value;
        self
    }

    pub fn on(mut self, Value: bool) -> Setting {
        self.Initial = if Value { 1.0 } else { 0.0 };
        self
    }

    pub fn step(mut self, Value: f32) -> Setting {
        self.Step = Value;
        self
    }

    pub fn description(mut self, Text: &str) -> Setting {
        self.Description = Text.to_string();
        self
    }

    pub fn section(mut self, Placed: impl Section) -> Setting {
        self.Section = Placed.sectionName();
        self
    }
}

pub fn setting(Name: &str) -> f32 {
    link().map(|Link| unsafe { (Link.Table.settingValue)(Link.Handle, Text::from(Name)) }).unwrap_or(0.0)
}

pub fn settingOn(Name: &str) -> bool {
    setting(Name) >= 0.5
}

unsafe extern "C" fn runValue(UserData: *mut c_void, Value: f32) {
    let Handler = unsafe { &*(UserData as *const Box<dyn Fn(f32) + Send + Sync>) };
    if let Err(Payload) = catch_unwind(AssertUnwindSafe(|| Handler(Value))) {
        reportPanic(Payload.as_ref());
    }
}

pub type Run<C> = Box<dyn Fn(&mut C) + Send + Sync>;

pub enum Mode<C> {
    Extend(Run<C>),
    Override(Run<C>),
    Remove,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PatchId(pub u64);

pub trait FromCall {
    fn fromCall(Call: CallHandle) -> Self;
}

pub struct Event {
    Call: CallHandle,
}

pub struct KeyEvent {
    Call: CallHandle,
}

impl FromCall for Event {
    fn fromCall(Call: CallHandle) -> Self {
        Event { Call }
    }
}

impl FromCall for KeyEvent {
    fn fromCall(Call: CallHandle) -> Self {
        KeyEvent { Call }
    }
}

fn readField(Call: CallHandle, Field: u32) -> String {
    let Some(Link) = link() else { return String::new() };
    let mut Buffer = vec![0u8; 256];
    let Needed = unsafe { (Link.Table.callText)(Call, Field, Buffer.as_mut_ptr(), Buffer.len()) };
    if Needed > Buffer.len() {
        Buffer = vec![0u8; Needed];
        unsafe { (Link.Table.callText)(Call, Field, Buffer.as_mut_ptr(), Buffer.len()) };
    }
    Buffer.truncate(Needed.min(Buffer.len()));
    String::from_utf8_lossy(&Buffer).into_owned()
}

fn callState(Call: CallHandle) -> u32 {
    link().map(|Link| unsafe { (Link.Table.callState)(Call) }).unwrap_or(abi::StateNone)
}

fn setField(Call: CallHandle, Field: u32, Value: &str) -> bool {
    link().map(|Link| unsafe { (Link.Table.callSetText)(Call, Field, Text::from(Value)) }).unwrap_or(false)
}

fn callOriginalOf(Call: CallHandle) {
    if let Some(Link) = link() {
        unsafe { (Link.Table.callOriginal)(Call) }
    }
}

impl Event {
    pub fn callOriginal(&mut self) {
        callOriginalOf(self.Call);
    }

    pub fn target(&self) -> String {
        readField(self.Call, abi::FieldTarget)
    }

    pub fn functionName(&self) -> String {
        let Target = self.target();
        Target.rsplit(':').next().unwrap_or_default().to_string()
    }

    pub fn objectName(&self) -> String {
        readField(self.Call, abi::FieldObject)
    }

    pub fn source(&self) -> String {
        readField(self.Call, abi::FieldSource)
    }

    pub fn object(&self) -> Option<engine::Object> {
        let Found = link().map(|Link| unsafe { (Link.Table.callObject)(self.Call, abi::CallObjectTarget) }).unwrap_or(0);
        if Found == 0 { None } else { Some(engine::Object(Found)) }
    }

    pub fn function(&self) -> Option<engine::Function> {
        let Found = link().map(|Link| unsafe { (Link.Table.callObject)(self.Call, abi::CallObjectFunction) }).unwrap_or(0);
        if Found == 0 { None } else { Some(engine::Function(Found)) }
    }

    pub fn paramValue(&self, Name: &str) -> Option<table::Value> {
        let Function = self.function()?;
        let Nested = table::inner(Function.0, Name)?.Struct?;
        let (Pointer, _) = self.paramPointer(Name)?;
        Some(unsafe { table::Value::at(Nested, Pointer) })
    }

    pub fn paramList(&self, Name: &str) -> Option<table::List> {
        let Function = self.function()?;
        let Link = link()?;
        let Params = unsafe { (Link.Table.callObject)(self.Call, abi::CallObjectParams) };
        if Params == 0 {
            return None;
        }
        table::List::inStruct(Function.0, Name, Params as *mut u8)
    }

    pub fn paramPointer(&self, Name: &str) -> Option<(*mut u8, usize)> {
        let Link = link()?;
        let mut Size = 0usize;
        let Pointer = unsafe { (Link.Table.callParam)(self.Call, Text::from(Name), &mut Size) };
        if Pointer.is_null() { None } else { Some((Pointer, Size)) }
    }

    pub fn param<T: Copy>(&self, Name: &str) -> Option<T> {
        let (Pointer, Size) = self.paramPointer(Name)?;
        if Size < std::mem::size_of::<T>() {
            return None;
        }
        Some(unsafe { std::ptr::read_unaligned(Pointer as *const T) })
    }

    pub fn setParam<T: Copy>(&mut self, Name: &str, Value: T) -> bool {
        let Some((Pointer, Size)) = self.paramPointer(Name) else { return false };
        if Size < std::mem::size_of::<T>() {
            return false;
        }
        unsafe { std::ptr::write_unaligned(Pointer as *mut T, Value) };
        true
    }

    pub fn action(&self) -> Option<Action> {
        Action::fromName(&readField(self.Call, abi::FieldAction))
    }

    pub fn actionName(&self) -> Option<String> {
        Some(readField(self.Call, abi::FieldAction)).filter(|Name| !Name.is_empty())
    }

    pub fn key(&self) -> Option<Key> {
        Key::fromName(&readField(self.Call, abi::FieldKey))
    }

    pub fn setKey(&mut self, Key: Key) -> bool {
        setField(self.Call, abi::FieldKey, Key.name())
    }

    pub fn pressed(&self) -> bool {
        callState(self.Call) == abi::StatePressed
    }

    pub fn released(&self) -> bool {
        callState(self.Call) == abi::StateReleased
    }
}

impl KeyEvent {
    pub fn callOriginal(&mut self) {
        callOriginalOf(self.Call);
    }

    pub fn key(&self) -> Option<Key> {
        Key::fromName(&readField(self.Call, abi::FieldKey))
    }

    pub fn setKey(&mut self, Key: Key) -> bool {
        setField(self.Call, abi::FieldKey, Key.name())
    }

    pub fn pressed(&self) -> bool {
        callState(self.Call) == abi::StatePressed
    }

    pub fn released(&self) -> bool {
        callState(self.Call) == abi::StateReleased
    }

    pub fn repeat(&self) -> bool {
        callState(self.Call) == abi::StateRepeat
    }

    pub fn source(&self) -> String {
        readField(self.Call, abi::FieldSource)
    }
}

fn panicText(Payload: &(dyn Any + Send)) -> String {
    Payload
        .downcast_ref::<&str>()
        .map(|Text| Text.to_string())
        .or_else(|| Payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".to_string())
}

pub(crate) fn reportPanic(Payload: &(dyn Any + Send)) {
    let Text = panicText(Payload);
    error(&format!("a handler panicked: {Text}"));
    if !PanicAlerted.swap(true, Ordering::Relaxed)
        && let Some(Link) = link()
    {
        unsafe { (Link.Table.alert)(Link.Handle, Text::from("Mod crashed"), Text::from(&format!("a handler panicked: {Text}"))) };
    }
}

unsafe extern "C" fn runHandler<C: FromCall>(UserData: *mut c_void, Call: CallHandle) {
    let Handler = unsafe { &*(UserData as *const Run<C>) };
    let mut Wrapped = C::fromCall(Call);
    if let Err(Payload) = catch_unwind(AssertUnwindSafe(|| Handler(&mut Wrapped))) {
        reportPanic(Payload.as_ref());
    }
}

unsafe extern "C" fn runTrigger(UserData: *mut c_void) {
    let Handler = unsafe { &*(UserData as *const Box<dyn Fn() + Send + Sync>) };
    if let Err(Payload) = catch_unwind(AssertUnwindSafe(|| Handler())) {
        reportPanic(Payload.as_ref());
    }
}

fn logAt(Level: u32, Message: &str) {
    if let Some(Link) = link() {
        unsafe { (Link.Table.log)(Link.Handle, Level, Text::from(Message)) };
    }
}

pub fn debug(Message: &str) {
    logAt(abi::LevelDebug, Message);
}

pub fn info(Message: &str) {
    logAt(abi::LevelInfo, Message);
}

pub fn warn(Message: &str) {
    logAt(abi::LevelWarn, Message);
}

pub fn error(Message: &str) {
    logAt(abi::LevelError, Message);
}

#[derive(Clone, Copy)]
pub struct Mod {
    Handle: ModHandle,
}

impl Mod {
    pub fn info(&self, Message: &str) {
        info(Message);
    }

    pub fn warn(&self, Message: &str) {
        warn(Message);
    }

    pub fn error(&self, Message: &str) {
        error(Message);
    }

    pub fn alert(&self, Title: &str, Detail: &str) {
        if let Some(Link) = link() {
            unsafe { (Link.Table.alert)(self.Handle, Text::from(Title), Text::from(Detail)) };
        }
    }

    fn patch<C: FromCall + 'static>(&self, Kind: u32, Pattern: String, Chosen: Mode<C>) -> PatchId {
        let Some(Link) = link() else { return PatchId(0) };
        let (Code, Handler, UserData): (u32, Option<abi::Handler>, *mut c_void) = match Chosen {
            Mode::Remove => (abi::ModeRemove, None, std::ptr::null_mut()),
            Mode::Extend(Handler) => (abi::ModeExtend, Some(runHandler::<C>), Box::into_raw(Box::new(Handler)) as *mut c_void),
            Mode::Override(Handler) => (abi::ModeOverride, Some(runHandler::<C>), Box::into_raw(Box::new(Handler)) as *mut c_void),
        };
        PatchId(unsafe { (Link.Table.patch)(self.Handle, Kind, Text::from(&Pattern), Code, Handler, UserData) })
    }

    pub fn patchEvent(&self, Target: impl Target, Chosen: Mode<Event>) -> PatchId {
        self.patch(abi::KindEvent, Target.pattern(), Chosen)
    }

    pub fn removeEvent(&self, Target: impl Target) -> PatchId {
        self.patchEvent(Target, Mode::Remove)
    }

    pub fn overrideEvent(&self, Target: impl Target, Handler: impl Fn(&mut Event) + Send + Sync + 'static) -> PatchId {
        self.patchEvent(Target, Mode::Override(Box::new(Handler)))
    }

    pub fn extendEvent(&self, Target: impl Target, Handler: impl Fn(&mut Event) + Send + Sync + 'static) -> PatchId {
        self.patchEvent(Target, Mode::Extend(Box::new(Handler)))
    }

    pub fn patchKey(&self, Target: impl Target, Chosen: Mode<KeyEvent>) -> PatchId {
        self.patch(abi::KindKey, Target.pattern(), Chosen)
    }

    pub fn removeKey(&self, Target: impl Target) -> PatchId {
        self.patchKey(Target, Mode::Remove)
    }

    pub fn overrideKey(&self, Target: impl Target, Handler: impl Fn(&mut KeyEvent) + Send + Sync + 'static) -> PatchId {
        self.patchKey(Target, Mode::Override(Box::new(Handler)))
    }

    pub fn extendKey(&self, Target: impl Target, Handler: impl Fn(&mut KeyEvent) + Send + Sync + 'static) -> PatchId {
        self.patchKey(Target, Mode::Extend(Box::new(Handler)))
    }

    pub fn onKey(&self, Handler: impl Fn(&mut KeyEvent) + Send + Sync + 'static) -> PatchId {
        self.extendKey("*", Handler)
    }

    pub fn removeAction(&self, Chosen: Action) -> PatchId {
        self.removeEvent(Chosen)
    }

    pub fn overrideAction(&self, Chosen: Action, Handler: impl Fn(&mut Event) + Send + Sync + 'static) -> PatchId {
        self.overrideEvent(Chosen, Handler)
    }

    pub fn extendAction(&self, Chosen: Action, Handler: impl Fn(&mut Event) + Send + Sync + 'static) -> PatchId {
        self.extendEvent(Chosen, Handler)
    }

    pub fn onAction(&self, Handler: impl Fn(&mut Event) + Send + Sync + 'static) -> PatchId {
        self.extendEvent(Action::AnyPattern, Handler)
    }

    pub fn onTables(&self, Setup: impl Fn() + Send + Sync + 'static) -> bool {
        let Some(Link) = link() else { return false };
        let Boxed: Box<dyn Fn() + Send + Sync> = Box::new(Setup);
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        unsafe { (Link.Table.onTables)(self.Handle, runTrigger, UserData) }
    }

    fn onLoaderEvent(&self, Kind: u32, Run: impl Fn() + Send + Sync + 'static) -> bool {
        let Some(Link) = link() else { return false };
        let Boxed: Box<dyn Fn() + Send + Sync> = Box::new(Run);
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        unsafe { (Link.Table.onLoaderEvent)(self.Handle, Kind, runTrigger, UserData) }
    }

    pub fn onReady(&self, Run: impl Fn() + Send + Sync + 'static) -> bool {
        self.onLoaderEvent(abi::LoaderReady, Run)
    }

    pub fn onEngineReady(&self, Run: impl Fn() + Send + Sync + 'static) -> bool {
        self.onLoaderEvent(abi::LoaderEngineReady, Run)
    }

    pub fn onTitleScreen(&self, Run: impl Fn() + Send + Sync + 'static) -> bool {
        self.onLoaderEvent(abi::LoaderTitleScreen, Run)
    }

    pub fn keybind(&self, Name: &str, Default: &str, Handler: impl Fn() + Send + Sync + 'static) -> bool {
        self.keybindIn("", Name, Default, Handler)
    }

    pub fn keybindIn(&self, Placed: impl Section, Name: &str, Default: &str, Handler: impl Fn() + Send + Sync + 'static) -> bool {
        let Some(Link) = link() else { return false };
        let Boxed: Box<dyn Fn() + Send + Sync> = Box::new(Handler);
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        let Chosen = Placed.sectionName();
        unsafe { (Link.Table.keybind)(self.Handle, Text::from(&Chosen), Text::from(Name), Text::from(Default), runTrigger, UserData) }
    }

    pub fn addSetting(&self, Chosen: Setting) -> bool {
        let Some(Link) = link() else { return false };
        let Spec = abi::SettingSpec {
            Page: Chosen.Page.code(),
            Kind: if Chosen.Checkbox { abi::SettingCheckbox } else { abi::SettingSlider },
            Name: Text::from(&Chosen.Name),
            Label: Text::from(&Chosen.Label),
            Description: Text::from(&Chosen.Description),
            Section: Text::from(&Chosen.Section),
            Initial: Chosen.Initial,
            Min: Chosen.Min,
            Max: Chosen.Max,
            Step: Chosen.Step,
        };
        unsafe { (Link.Table.addSetting)(self.Handle, &Spec) }
    }

    pub fn onSetting(&self, Name: &str, Handler: impl Fn(f32) + Send + Sync + 'static) -> bool {
        let Some(Link) = link() else { return false };
        let Boxed: Box<dyn Fn(f32) + Send + Sync> = Box::new(Handler);
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        unsafe { (Link.Table.onSetting)(self.Handle, Text::from(Name), runValue, UserData) }
    }

    pub fn publish<T: Interface>(&self, Table: &'static T) -> bool {
        let Some(Link) = link() else { return false };
        unsafe { (Link.Table.publish)(self.Handle, Text::from(T::Name), T::Version, Table as *const T as *const c_void) }
    }

    pub fn unpatch(&self, Id: PatchId) -> bool {
        link().map(|Link| unsafe { (Link.Table.unpatch)(self.Handle, Id.0) }).unwrap_or(false)
    }

    pub fn isDown(&self, Wanted: Key) -> bool {
        link().map(|Link| unsafe { (Link.Table.keyDown)(Text::from(Wanted.name())) }).unwrap_or(false)
    }
}

fn installPanicHook() {
    std::panic::set_hook(Box::new(|Info| {
        let Where = Info.location().map(|Location| format!(" at {}:{}", Location.file(), Location.line())).unwrap_or_default();
        error(&format!("panic: {}{Where}", panicText(Info.payload())));
    }));
}

#[doc(hidden)]
pub fn assetBytes(Path: &str) -> Option<Vec<u8>> {
    let Link = link()?;
    let Size = unsafe { (Link.Table.assetBytes)(Link.Handle, Text::from(Path), std::ptr::null_mut(), 0) };
    if Size == usize::MAX {
        return None;
    }
    let mut Bytes = vec![0u8; Size];
    unsafe { (Link.Table.assetBytes)(Link.Handle, Text::from(Path), Bytes.as_mut_ptr(), Size) };
    Some(Bytes)
}

pub fn linkLoader(Table: &'static Api, Handle: ModHandle) {
    let _ = Linked.set(Link { Table, Handle });
}

pub struct Loading {
    Handle: ModHandle,
}

impl Loading {
    pub fn step(&self, Step: &str) {
        if let Some(Link) = link() {
            unsafe { (Link.Table.loadingStep)(self.Handle, Text::from(Step)) };
        }
    }

    pub fn progress(&self, Fraction: f32) {
        if let Some(Link) = link() {
            unsafe { (Link.Table.loadingProgress)(self.Handle, Fraction) };
        }
    }

    pub fn shader(&self, Name: &str, Source: &str) -> bool {
        link().map(|Link| unsafe { (Link.Table.loadingShader)(self.Handle, Text::from(Name), Text::from(Source)) }).unwrap_or(false)
    }
}

unsafe fn runStage(Table: *const Api, Handle: ModHandle, Doing: &str, Run: impl FnOnce(&Mod) -> Result<(), String>) -> bool {
    if Table.is_null() {
        return false;
    }
    let Table: &'static Api = unsafe { &*Table };
    if Table.Abi < abi::AbiVersion {
        return false;
    }
    let _ = Linked.set(Link { Table, Handle });
    installPanicHook();
    let Science = Mod { Handle };
    let Reason = match catch_unwind(AssertUnwindSafe(|| Run(&Science))) {
        Ok(Ok(())) => return true,
        Ok(Err(Reason)) => Reason,
        Err(Payload) => format!("panicked while {Doing}: {}", panicText(Payload.as_ref())),
    };
    unsafe { (Table.fail)(Handle, Text::from(&Reason)) };
    false
}

pub unsafe fn registerMod(Table: *const Api, Handle: ModHandle, Register: fn(&Mod, &Loading) -> Result<(), String>) -> bool {
    unsafe { runStage(Table, Handle, "registering", |Science| Register(Science, &Loading { Handle })) }
}

pub unsafe fn startMod(Table: *const Api, Handle: ModHandle, Start: fn(&Mod) -> Result<(), String>) -> bool {
    unsafe { runStage(Table, Handle, "starting", Start) }
}

#[macro_export]
macro_rules! scienceMod {
    (
        Identity: $Identity:expr,
        Name: $Name:expr,
        Side: $Side:ident
        $(, Depends: [$($Depends:expr),* $(,)?])?
        $(, Optional: [$($Optional:expr),* $(,)?])?
        $(, Parts: [$($Part:ident),* $(,)?])?
        $(, Register: $Register:path)?
        $(, Start: $Start:path)?
        $(,)?
    ) => {
        static ScienceDependencies: &[$crate::abi::Dependency] = &[
            $($($crate::abi::Dependency::required($Depends),)*)?
            $($($crate::abi::Dependency::optional($Optional),)*)?
        ];

        fn scienceStartAll(ScienceModValue: &$crate::Mod) -> ::core::result::Result<(), ::std::string::String> {
            let _ = ScienceModValue;
            $($( $Part::setup(ScienceModValue).map_err(|ScienceReason| ::std::format!("{}: {}", ::core::stringify!($Part), ScienceReason))?; )*)?
            $( $Start(ScienceModValue)?; )?
            Ok(())
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn scienceModInfo() -> $crate::abi::ModInfo {
            $crate::abi::ModInfo {
                Abi: $crate::abi::AbiVersion,
                Identity: $crate::abi::Text::from($Identity),
                Name: $crate::abi::Text::from($Name),
                Version: $crate::abi::Text::from(env!("CARGO_PKG_VERSION")),
                Side: $crate::Side::$Side.code(),
            }
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn scienceModSdk() -> $crate::abi::Text {
            $crate::abi::Text::from($crate::SdkVersion)
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn scienceModDepends(ScienceCount: *mut usize) -> *const $crate::abi::Dependency {
            if !ScienceCount.is_null() {
                unsafe { *ScienceCount = ScienceDependencies.len() };
            }
            ScienceDependencies.as_ptr()
        }

        $(
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn scienceModRegister(ScienceApiTable: *const $crate::abi::Api, ScienceHandle: $crate::abi::ModHandle) -> bool {
                unsafe { $crate::registerMod(ScienceApiTable, ScienceHandle, $Register) }
            }
        )?

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn scienceModStart(ScienceApiTable: *const $crate::abi::Api, ScienceHandle: $crate::abi::ModHandle) -> bool {
            unsafe { $crate::startMod(ScienceApiTable, ScienceHandle, scienceStartAll) }
        }
    };
}
