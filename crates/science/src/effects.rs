use crate::engine::{Object, gameState, library, nameText, world};
use crate::table::Table;
use crate::world::Transform;

pub const DebrisEffect: &str = "/Game/Particles/Niagara_Debris.Niagara_Debris";
pub const DebrisTable: &str = "/Game/Blueprints/DataTables/DT_Debris.DT_Debris";
pub const GenericDebris: &str = "generic";
const NiagaraLibrary: &str = "/Script/Niagara.Default__NiagaraFunctionLibrary";
const SystemClass: &str = "/Script/Niagara.NiagaraSystem";
const MeshClass: &str = "/Script/Engine.StaticMesh";
const ActorClass: &str = "/Script/Engine.Actor";
const GibSlots: usize = 11;
const NoPooling: u8 = 0;
const KeepRelativeOffset: u8 = 0;

pub fn system(Path: &str) -> Option<Object> {
    Object::find(Path).or_else(|| Object::load(SystemClass, Path))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Effect(pub Object);

impl Effect {
    pub fn object(self) -> Object {
        self.0
    }

    fn setVariable(self, Function: &str, Name: &str, Fill: impl FnOnce(&mut crate::engine::Params)) -> bool {
        self.0
            .call(Function, |Arguments| {
                Arguments.setName("InVariableName", Name);
                Fill(Arguments);
            })
            .is_some()
    }

    pub fn setFloat(self, Name: &str, Value: f32) -> bool {
        self.setVariable("SetVariableFloat", Name, |Arguments| {
            Arguments.set::<f32>("InValue", Value);
        })
    }

    pub fn setInt(self, Name: &str, Value: i32) -> bool {
        self.setVariable("SetVariableInt", Name, |Arguments| {
            Arguments.set::<i32>("InValue", Value);
        })
    }

    pub fn setBool(self, Name: &str, Value: bool) -> bool {
        self.setVariable("SetVariableBool", Name, |Arguments| {
            Arguments.setBool("InValue", Value);
        })
    }

    pub fn setColor(self, Name: &str, Color: [f32; 4]) -> bool {
        self.setVariable("SetVariableLinearColor", Name, |Arguments| {
            Arguments.set::<[f32; 4]>("InValue", Color);
        })
    }

    pub fn setVector(self, Name: &str, Value: [f64; 3]) -> bool {
        self.setVariable("SetVariableVec3", Name, |Arguments| {
            Arguments.set::<[f64; 3]>("InValue", Value);
        })
    }

    pub fn setPosition(self, Name: &str, Value: [f64; 3]) -> bool {
        self.setVariable("SetVariablePosition", Name, |Arguments| {
            Arguments.set::<[f64; 3]>("InValue", Value);
        })
    }

    pub fn setMesh(self, Name: &str, Mesh: &str) -> bool {
        let Some(Found) = Object::load(MeshClass, Mesh) else { return false };
        self.setVariable("SetVariableStaticMesh", Name, |Arguments| {
            Arguments.setObject("InValue", Found);
        })
    }

    pub fn setBounds(self, Extent: [f64; 3]) -> bool {
        self.0
            .call("SetSystemFixedBounds", |Arguments| {
                if let Some(mut Bounds) = Arguments.value("LocalBounds") {
                    Bounds.set::<[f64; 3]>("Min", Extent.map(|Half| -Half));
                    Bounds.set::<[f64; 3]>("Max", Extent);
                    Bounds.set::<u8>("IsValid", 1);
                }
            })
            .is_some()
    }

    pub fn stop(self) -> bool {
        self.0.call("Deactivate", |_| {}).is_some()
    }

    pub fn kill(self) -> bool {
        self.0.call("DeactivateImmediate", |_| {}).is_some()
    }
}

pub fn spawn(Path: &str, Location: [f64; 3]) -> Option<Effect> {
    spawnWith(Path, Transform::at(Location))
}

pub fn spawnWith(Path: &str, Place: Transform) -> Option<Effect> {
    let (Library, Context, Template) = (library(NiagaraLibrary)?, world()?, system(Path)?);
    Library
        .call("SpawnSystemAtLocation", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.setObject("SystemTemplate", Template);
            Arguments.set::<[f64; 3]>("Location", Place.Location);
            Arguments.set::<[f64; 3]>("Rotation", Place.Rotation);
            Arguments.set::<[f64; 3]>("Scale", Place.Scale);
            Arguments.setBool("bAutoDestroy", true);
            Arguments.setBool("bAutoActivate", true);
            Arguments.set::<u8>("PoolingMethod", NoPooling);
            Arguments.setBool("bPreCullCheck", true);
        })?
        .getObject("ReturnValue")
        .map(Effect)
}

pub fn attach(Path: &str, Target: Object, Socket: &str, Offset: [f64; 3]) -> Option<Effect> {
    let Template = system(Path)?;
    let Component = if Target.isAPath(ActorClass) { Target.getObject("RootComponent")? } else { Target };
    library(NiagaraLibrary)?
        .call("SpawnSystemAttached", |Arguments| {
            Arguments.setObject("SystemTemplate", Template);
            Arguments.setObject("AttachToComponent", Component);
            Arguments.setName("AttachPointName", Socket);
            Arguments.set::<[f64; 3]>("Location", Offset);
            Arguments.set::<u8>("LocationType", KeepRelativeOffset);
            Arguments.setBool("bAutoDestroy", true);
            Arguments.setBool("bAutoActivate", true);
            Arguments.set::<u8>("PoolingMethod", NoPooling);
            Arguments.setBool("bPreCullCheck", true);
        })?
        .getObject("ReturnValue")
        .map(Effect)
}

pub fn broadcast(Path: &str, Location: [f64; 3], Sound: Option<&str>) -> bool {
    if !crate::net::isServer() {
        crate::warn("effects::broadcast runs on the server; on a client use effects::spawn");
        return false;
    }
    let (Some(State), Some(Template)) = (gameState(), system(Path)) else { return false };
    let Played = Sound.and_then(crate::sound::asset);
    State
        .call("Broadcast_SpawnParticleSystemAtLocation", |Arguments| {
            Arguments.setObject("NiagaraSystem", Template);
            if let Some(Played) = Played {
                Arguments.setObject("SoundToPlay", Played);
            }
            if let Some(mut Slot) = Arguments.value("Transform") {
                Transform::at(Location).write(&mut Slot);
            }
        })
        .is_some()
}

pub fn bounds(Target: Object) -> Option<([f64; 3], [f64; 3])> {
    if Target.isAPath(ActorClass) {
        let mut Result = Target.call("GetActorBounds", |Arguments| {
            Arguments.setBool("bOnlyCollidingComponents", false);
            Arguments.setBool("bIncludeFromChildActors", false);
        })?;
        return Some((Result.get::<[f64; 3]>("Origin")?, Result.get::<[f64; 3]>("BoxExtent")?));
    }
    let mut Result = library("/Script/Engine.Default__KismetSystemLibrary")?.call("GetComponentBounds", |Arguments| {
        Arguments.setObject("Component", Target);
    })?;
    Some((Result.get::<[f64; 3]>("Origin")?, Result.get::<[f64; 3]>("BoxExtent")?))
}

pub fn debrisMeshes(Row: &str) -> Vec<String> {
    let Some(Found) = Table::find(DebrisTable).and_then(|Found| Found.row(Row)) else { return Vec::new() };
    let Some(List) = Found.list("DebrisMeshes") else { return Vec::new() };
    (0..List.len())
        .filter_map(|Index| {
            let Pointer = List.elementPointer(Index)?;
            let (Package, Asset) = unsafe { (std::ptr::read_unaligned(Pointer.add(8) as *const u64), std::ptr::read_unaligned(Pointer.add(16) as *const u64)) };
            let (Package, Asset) = (nameText(Package), nameText(Asset));
            (!Package.is_empty() && Package != "None").then(|| format!("{Package}.{Asset}"))
        })
        .collect()
}

pub fn debris(Target: Object, Row: &str) -> Option<Effect> {
    let (Origin, Extent) = bounds(Target)?;
    let Made = spawn(DebrisEffect, Origin)?;
    Made.setVector("BoxMidpoint", [0.0; 3]);
    Made.setVector("BoxSize", Extent);
    Made.setBounds(Extent.map(|Half| Half * 3.0 + 300.0));
    let Meshes = debrisMeshes(Row);
    if !Meshes.is_empty() {
        let mut Seed = (Origin[0].to_bits() ^ Origin[1].to_bits().rotate_left(21) ^ Origin[2].to_bits().rotate_left(42)) as usize;
        for Slot in 1..=GibSlots {
            Seed = Seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            Made.setMesh(&format!("Gib{Slot}"), &Meshes[(Seed >> 33) % Meshes.len()]);
        }
    }
    Some(Made)
}

pub fn breakEffect(Target: Object) -> Option<Effect> {
    let Made = debris(Target, GenericDebris)?;
    if let Some((Origin, _)) = bounds(Target) {
        crate::sound::play(crate::sound::BreakSound, Origin);
    }
    Some(Made)
}
