use std::sync::Arc;

use crate::engine::{Object, gameplayStatics, world};
use crate::table::{Table, Value};
use crate::world::{self as place, Transform};
use crate::{Event, Mod, PatchId, net};

pub const ProjectileTable: &str = "/Game/Blueprints/DataTables/DT_Projectiles.DT_Projectiles";
pub const ProjectileClass: &str = "/Game/Blueprints/Projectiles/AbioticProjectile_ParentBP.AbioticProjectile_ParentBP_C";
const AdjustIfPossible: u8 = 2;
const DefaultScale: u8 = 2;

#[derive(Clone, Copy, Debug)]
pub enum Kind<'a> {
    Class(&'a str),
    Row(&'a str),
}

pub fn table() -> Option<Table> {
    Table::find(ProjectileTable)
}

pub fn rows() -> Vec<String> {
    table().map(|Found| Found.names()).unwrap_or_default()
}

pub fn defineRow(Name: &str, From: &str, Edit: impl FnOnce(&mut Value)) -> bool {
    let Some(Holder) = table() else { return false };
    let Some(mut Row) = Holder.copyRow(From) else { return false };
    Edit(&mut Row);
    Holder.add(Name, &Row)
}

fn classOfRow(Row: &str) -> String {
    table()
        .and_then(|Found| Found.row(Row))
        .and_then(|Found| crate::items::softPath(&Found, "OptionalProjectileClass"))
        .filter(|Path| !Path.is_empty() && Path != "None.None")
        .unwrap_or_else(|| ProjectileClass.to_string())
}

fn rotationOf(Direction: [f64; 3]) -> [f64; 3] {
    let Flat = (Direction[0] * Direction[0] + Direction[1] * Direction[1]).sqrt();
    [Direction[2].atan2(Flat).to_degrees(), Direction[1].atan2(Direction[0]).to_degrees(), 0.0]
}

fn normalize(Direction: [f64; 3]) -> [f64; 3] {
    let Length = (Direction[0] * Direction[0] + Direction[1] * Direction[1] + Direction[2] * Direction[2]).sqrt();
    if Length <= 1e-6 { [1.0, 0.0, 0.0] } else { Direction.map(|Axis| Axis / Length) }
}

pub fn fire(Chosen: Kind, From: [f64; 3], Direction: [f64; 3], Speed: Option<f64>, Damage: f64, Owner: Option<Object>) -> Option<Projectile> {
    if !net::isServer() {
        crate::warn("projectiles::fire runs on the server");
        return None;
    }
    let Aim = normalize(Direction);
    let (Class, Row) = match Chosen {
        Kind::Class(Path) => (Path.to_string(), None),
        Kind::Row(Name) => (classOfRow(Name), Some(Name.to_string())),
    };
    let Rotation = rotationOf(Aim);
    let Place = Transform { Location: From, Rotation, Scale: [1.0; 3] };
    place::spawnOwned(&Class, Place, AdjustIfPossible, DefaultScale, Owner, |Fresh| {
        let Made = Fresh.object();
        if let Some(Name) = &Row
            && let Some(mut Handle) = Made.value("ProjectileDataRowHandle")
        {
            Handle.setName("RowName", Name);
        }
        Made.set::<f64>("DamageFromWeapon", Damage);
        if let Some(Speed) = Speed {
            Made.set::<[f64; 3]>("VelocityOverride", Aim.map(|Axis| Axis * Speed));
        }
        if let Some(Owner) = Owner {
            Made.set::<usize>("Instigator", Owner.0);
        }
    })
    .map(|Made| Projectile(Made.object()))
}

pub fn explode(At: [f64; 3], Damage: f32, Inner: f32, Outer: f32, DamageType: &str, Causer: Option<Object>) -> bool {
    if !net::isServer() {
        return false;
    }
    let (Some(Library), Some(Context), Some(Kind)) = (gameplayStatics(), world(), place::classOf(DamageType)) else { return false };
    Library
        .call("ApplyRadialDamageWithFalloff", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.set::<f32>("BaseDamage", Damage);
            Arguments.set::<f32>("MinimumDamage", Damage * 0.5);
            Arguments.set::<[f64; 3]>("Origin", At);
            Arguments.set::<f32>("DamageInnerRadius", Inner);
            Arguments.set::<f32>("DamageOuterRadius", Outer);
            Arguments.set::<f32>("DamageFalloff", 1.0);
            Arguments.setObject("DamageTypeClass", Kind);
            if let Some(Causer) = Causer {
                Arguments.setObject("DamageCauser", Causer);
            }
        })
        .and_then(|mut Result| Result.getBool("ReturnValue"))
        .unwrap_or(false)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Projectile(pub Object);

impl Projectile {
    pub fn object(self) -> Object {
        self.0
    }

    pub fn damage(self) -> f64 {
        self.0.get::<f64>("DamageFromWeapon").unwrap_or(0.0)
    }

    pub fn setDamage(self, Value: f64) -> bool {
        self.0.set::<f64>("DamageFromWeapon", Value)
    }

    pub fn row(self) -> String {
        self.0.value("ProjectileDataRowHandle").and_then(|Handle| Handle.getName("RowName")).unwrap_or_default()
    }

    pub fn location(self) -> [f64; 3] {
        place::Actor(self.0).location()
    }

    pub fn velocity(self) -> [f64; 3] {
        self.0.call("GetVelocity", |_| {}).and_then(|mut Result| Result.get::<[f64; 3]>("ReturnValue")).unwrap_or_default()
    }

    pub fn owner(self) -> Option<Object> {
        self.0.getObject("Owner")
    }

    pub fn setHoming(self, Target: Object) -> bool {
        self.0.call("FlushNetDormancy", |_| {});
        let Done = self.0.set::<usize>("HomingTarget", Target.0);
        self.0.markDirty("HomingTarget");
        Done
    }

    pub fn detonate(self) -> bool {
        self.0.call("Detonate", |_| {}).is_some()
    }

    pub fn destroy(self) -> bool {
        place::Actor(self.0).destroy()
    }
}

pub fn isProjectile(Target: Object) -> bool {
    Target.isAPath(ProjectileClass)
}

pub struct ProjectileHit {
    pub Projectile: Projectile,
    pub Target: Option<Object>,
    pub Damage: f64,
    pub Cancel: bool,
}

pub fn onSpawn(Science: &Mod, Handler: impl Fn(Projectile) + Send + Sync + 'static) -> PatchId {
    let Run = Arc::new(Handler);
    Science.overrideEvent("*:ReceiveBeginPlay", move |Event: &mut Event| {
        let Run = Run.clone();
        crate::entities::once(Event, 20, move |Event| {
            if let Some(Found) = Event.object().filter(|Found| isProjectile(*Found)) {
                Run(Projectile(Found));
            }
            Event.callOriginal();
        });
    })
}

pub fn onHit(Science: &Mod, Handler: impl Fn(&mut ProjectileHit) + Send + Sync + 'static) -> PatchId {
    let Run = Arc::new(Handler);
    Science.overrideEvent("*:DoProjectileDamageEvent", move |Event: &mut Event| {
        let Run = Run.clone();
        crate::entities::once(Event, 21, move |Event| {
            if net::isServer()
                && let Some(Found) = Event.object().filter(|Found| isProjectile(*Found))
            {
                let Shot = Projectile(Found);
                let mut Hit = ProjectileHit { Projectile: Shot, Target: Found.getObject("LastHitActor"), Damage: Shot.damage(), Cancel: false };
                Run(&mut Hit);
                Shot.setDamage(if Hit.Cancel { 0.0 } else { Hit.Damage.max(0.0) });
            }
            Event.callOriginal();
        });
    })
}
