use std::ffi::c_void;

use crate::abi::{Text, WorldTypeSpec};
use crate::{link, sandbox};

pub const WorldTypeSetting: &str = "ScienceWorldType";
pub const EmptyMap: &str = "/Game/Maps/Empty";
pub const FacilityMap: &str = "/Game/Maps/Facility";
pub const FacilityValue: i32 = 0;

pub fn typeValue(Key: &str) -> i32 {
    let mut Hash: u32 = 0x811c_9dc5;
    for Byte in Key.trim().to_ascii_lowercase().bytes() {
        Hash ^= u32::from(Byte);
        Hash = Hash.wrapping_mul(0x0100_0193);
    }
    let Value = (Hash & 0x7fff_ffff) as i32;
    if Value == FacilityValue { 1 } else { Value }
}

pub struct WorldType {
    pub Key: String,
    pub Name: String,
    pub Description: String,
    pub Map: String,
    pub Spawn: [f64; 3],
    pub Daylight: bool,
    Build: Option<Box<dyn Fn() + Send + Sync>>,
}

impl WorldType {
    pub fn new(Key: &str, Name: &str) -> WorldType {
        WorldType { Key: Key.to_string(), Name: Name.to_string(), Description: String::new(), Map: EmptyMap.to_string(), Spawn: [0.0, 0.0, 200.0], Daylight: true, Build: None }
    }

    pub fn describe(mut self, Text: &str) -> Self {
        self.Description = Text.to_string();
        self
    }

    pub fn map(mut self, Path: &str) -> Self {
        self.Map = Path.to_string();
        self
    }

    pub fn spawnAt(mut self, Location: [f64; 3]) -> Self {
        self.Spawn = Location;
        self
    }

    pub fn daylight(mut self, On: bool) -> Self {
        self.Daylight = On;
        self
    }

    pub fn onBuild(mut self, Run: impl Fn() + Send + Sync + 'static) -> Self {
        self.Build = Some(Box::new(Run));
        self
    }

    pub fn value(&self) -> i32 {
        typeValue(&self.Key)
    }

    pub fn register(self) -> bool {
        let Some(Link) = link() else { return false };
        let Spec = WorldTypeSpec {
            Key: Text::from(&self.Key),
            Name: Text::from(&self.Name),
            Description: Text::from(&self.Description),
            Map: Text::from(&self.Map),
            Spawn: self.Spawn,
            Daylight: self.Daylight,
        };
        let Boxed: Box<dyn Fn() + Send + Sync> = self.Build.unwrap_or_else(|| Box::new(|| {}));
        let UserData = Box::into_raw(Box::new(Boxed)) as *mut c_void;
        unsafe { (Link.Table.addWorldType)(Link.Handle, &Spec, crate::runTrigger, UserData) }
    }
}

pub fn active() -> i32 {
    sandbox::getInt(WorldTypeSetting)
}

pub fn isActive(Key: &str) -> bool {
    let Current = active();
    Current != FacilityValue && Current == typeValue(Key)
}

pub fn isCustom() -> bool {
    active() != FacilityValue
}
