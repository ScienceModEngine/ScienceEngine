use crate::engine::{Object, gameplayStatics, world};

pub const StaticMeshActorClass: &str = "/Script/Engine.StaticMeshActor";
pub const PointLightClass: &str = "/Script/Engine.PointLight";
pub const CubeMesh: &str = "/Engine/BasicShapes/Cube.Cube";
pub const PlaneMesh: &str = "/Engine/BasicShapes/Plane.Plane";
pub const SphereMesh: &str = "/Engine/BasicShapes/Sphere.Sphere";
pub const CylinderMesh: &str = "/Engine/BasicShapes/Cylinder.Cylinder";
pub const WearParameter: &str = "Durability";
pub const CrackedWoodMaterial: &str = "/Game/Models/Items/Deployable/M_Makeshift_Crate.M_Makeshift_Crate";
pub const WhiteGridTexture: &str = "/Engine/EngineMaterials/DefaultWhiteGrid.DefaultWhiteGrid";
const AlwaysSpawn: u8 = 1;
const OverrideRootScale: u8 = 0;
const AdjustIfPossible: u8 = 2;
const DefaultScale: u8 = 2;
const Movable: u8 = 2;
const Fixed: u8 = 0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Transform {
    pub Location: [f64; 3],
    pub Rotation: [f64; 3],
    pub Scale: [f64; 3],
}

impl Transform {
    pub fn at(Location: [f64; 3]) -> Transform {
        Transform { Location, Rotation: [0.0; 3], Scale: [1.0; 3] }
    }

    pub fn rotated(mut self, Pitch: f64, Yaw: f64, Roll: f64) -> Transform {
        self.Rotation = [Pitch, Yaw, Roll];
        self
    }

    pub fn scaled(mut self, Scale: [f64; 3]) -> Transform {
        self.Scale = Scale;
        self
    }

    pub fn quaternion(&self) -> [f64; 4] {
        let [Pitch, Yaw, Roll] = self.Rotation.map(|Degrees| Degrees.to_radians() * 0.5);
        let (SP, CP) = Pitch.sin_cos();
        let (SY, CY) = Yaw.sin_cos();
        let (SR, CR) = Roll.sin_cos();
        [CR * SP * SY - SR * CP * CY, -CR * SP * CY - SR * CP * SY, CR * CP * SY - SR * SP * CY, CR * CP * CY + SR * SP * SY]
    }

    pub(crate) fn write(&self, Target: &mut crate::table::Value) {
        Target.set::<[f64; 4]>("Rotation", self.quaternion());
        Target.set::<[f64; 3]>("Translation", self.Location);
        Target.set::<[f64; 3]>("Scale3D", self.Scale);
    }
}

pub fn classOf(ClassPath: &str) -> Option<Object> {
    Object::find(ClassPath).or_else(|| Object::load("/Script/CoreUObject.Class", ClassPath)).or_else(|| Object::load("", ClassPath))
}

pub fn spawn(ClassPath: &str, Place: Transform) -> Option<Actor> {
    spawnWith(ClassPath, Place, |_| {})
}

pub fn spawnWith(ClassPath: &str, Place: Transform, Prepare: impl FnOnce(Actor)) -> Option<Actor> {
    spawnDeferred(ClassPath, Place, AlwaysSpawn, OverrideRootScale, Prepare)
}

pub fn spawnAdjusted(ClassPath: &str, Place: Transform, Prepare: impl FnOnce(Actor)) -> Option<Actor> {
    spawnDeferred(ClassPath, Place, AdjustIfPossible, DefaultScale, Prepare)
}

fn spawnDeferred(ClassPath: &str, Place: Transform, Collision: u8, ScaleMethod: u8, Prepare: impl FnOnce(Actor)) -> Option<Actor> {
    spawnOwned(ClassPath, Place, Collision, ScaleMethod, None, Prepare)
}

pub(crate) fn spawnOwned(ClassPath: &str, Place: Transform, Collision: u8, ScaleMethod: u8, Owner: Option<Object>, Prepare: impl FnOnce(Actor)) -> Option<Actor> {
    let (Library, Context, Class) = (gameplayStatics()?, world()?, classOf(ClassPath)?);
    let Made = Library
        .call("BeginDeferredActorSpawnFromClass", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.setObject("ActorClass", Class);
            if let Some(mut Slot) = Arguments.value("SpawnTransform") {
                Place.write(&mut Slot);
            }
            Arguments.set::<u8>("CollisionHandlingOverride", Collision);
            if let Some(Owner) = Owner {
                Arguments.setObject("Owner", Owner);
            }
            Arguments.set::<u8>("TransformScaleMethod", ScaleMethod);
        })?
        .getObject("ReturnValue")?;
    Prepare(Actor(Made));
    let Finished = Library.call("FinishSpawningActor", |Arguments| {
        Arguments.setObject("Actor", Made);
        if let Some(mut Slot) = Arguments.value("SpawnTransform") {
            Place.write(&mut Slot);
        }
        Arguments.set::<u8>("TransformScaleMethod", ScaleMethod);
    });
    Finished.and_then(|mut Result| Result.getObject("ReturnValue")).map(Actor)
}

pub fn meshActor(Mesh: &str, Place: Transform) -> Option<Actor> {
    meshActorOf(Object::load("/Script/Engine.StaticMesh", Mesh)?, Place)
}

pub fn meshActorOf(Mesh: Object, Place: Transform) -> Option<Actor> {
    let Found = spawn(StaticMeshActorClass, Place)?;
    let Component = Found.component("StaticMeshComponent")?;
    setMobility(Component, Movable);
    setMeshObject(Component, Mesh);
    Found.setScale(Place.Scale);
    Some(Found)
}

pub fn floor(Mesh: &str, Place: Transform) -> Option<Actor> {
    floorOf(Object::load("/Script/Engine.StaticMesh", Mesh)?, Place)
}

pub fn floorOf(Mesh: Object, Place: Transform) -> Option<Actor> {
    let Found = meshActorOf(Mesh, Place)?;
    setMobility(Found.component("StaticMeshComponent")?, Fixed);
    Some(Found)
}

pub fn pointLight(Location: [f64; 3], Intensity: f32, Radius: f32, Color: [f32; 4]) -> Option<Actor> {
    let Found = spawn(PointLightClass, Transform::at(Location))?;
    let Light = Found.component("LightComponent")?;
    setMobility(Light, Movable);
    Light.call("SetIntensity", |Arguments| {
        Arguments.set::<f32>("NewIntensity", Intensity);
    });
    Light.call("SetAttenuationRadius", |Arguments| {
        Arguments.set::<f32>("NewRadius", Radius);
    });
    Light.call("SetLightColor", |Arguments| {
        Arguments.set::<[f32; 4]>("NewLightColor", Color);
        Arguments.setBool("bSRGB", true);
    });
    Some(Found)
}

pub fn setMobility(Component: Object, Mobility: u8) -> bool {
    Component
        .call("SetMobility", |Arguments| {
            Arguments.set::<u8>("NewMobility", Mobility);
        })
        .is_some()
}

pub fn setMesh(Component: Object, Mesh: &str) -> bool {
    Object::load("/Script/Engine.StaticMesh", Mesh).is_some_and(|Found| setMeshObject(Component, Found))
}

pub fn setMeshObject(Component: Object, Mesh: Object) -> bool {
    Component
        .call("SetStaticMesh", |Arguments| {
            Arguments.setObject("NewMesh", Mesh);
        })
        .and_then(|mut Result| Result.getBool("ReturnValue"))
        .unwrap_or(false)
}

pub fn setMaterial(Component: Object, Slot: i32, Material: Object) -> bool {
    Component
        .call("SetMaterial", |Arguments| {
            Arguments.set::<i32>("ElementIndex", Slot);
            Arguments.setObject("Material", Material);
        })
        .is_some()
}

pub fn setScalarOnMaterials(Component: Object, Name: &str, Value: f32) -> bool {
    Component
        .call("SetScalarParameterValueOnMaterials", |Arguments| {
            Arguments.setName("ParameterName", Name);
            Arguments.set::<f32>("ParameterValue", Value);
        })
        .is_some()
}

pub fn setWear(Component: Object, Damage: f32) -> bool {
    setScalarOnMaterials(Component, WearParameter, Damage.clamp(0.0, 1.0))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Actor(pub Object);

impl Actor {
    pub fn object(self) -> Object {
        self.0
    }

    pub fn component(self, Name: &str) -> Option<Object> {
        self.0.getObject(Name)
    }

    pub fn location(self) -> [f64; 3] {
        self.0.call("K2_GetActorLocation", |_| {}).and_then(|mut Result| Result.get::<[f64; 3]>("ReturnValue")).unwrap_or_default()
    }

    pub fn setLocation(self, Location: [f64; 3]) -> bool {
        self.0
            .call("K2_SetActorLocation", |Arguments| {
                Arguments.set::<[f64; 3]>("NewLocation", Location);
                Arguments.setBool("bSweep", false);
                Arguments.setBool("bTeleport", true);
            })
            .and_then(|mut Result| Result.getBool("ReturnValue"))
            .unwrap_or(false)
    }

    pub fn scale(self) -> [f64; 3] {
        self.0.call("GetActorScale3D", |_| {}).and_then(|mut Result| Result.get::<[f64; 3]>("ReturnValue")).unwrap_or([1.0; 3])
    }

    pub fn setScale(self, Scale: [f64; 3]) -> bool {
        self.0
            .call("SetActorScale3D", |Arguments| {
                Arguments.set::<[f64; 3]>("NewScale3D", Scale);
            })
            .is_some()
    }

    pub fn setHidden(self, Hidden: bool) -> bool {
        self.0
            .call("SetActorHiddenInGame", |Arguments| {
                Arguments.setBool("bNewHidden", Hidden);
            })
            .is_some()
    }

    pub fn setCollision(self, Enabled: bool) -> bool {
        self.0
            .call("SetActorEnableCollision", |Arguments| {
                Arguments.setBool("bNewActorEnableCollision", Enabled);
            })
            .is_some()
    }

    pub fn destroy(self) -> bool {
        self.0.call("K2_DestroyActor", |_| {}).is_some()
    }

    pub fn setWear(self, Damage: f32) -> usize {
        crate::render::meshes(self.0).into_iter().filter(|Mesh| setWear(*Mesh, Damage)).count()
    }

    pub fn distanceTo(self, Location: [f64; 3]) -> f64 {
        let Here = self.location();
        ((Here[0] - Location[0]).powi(2) + (Here[1] - Location[1]).powi(2) + (Here[2] - Location[2]).powi(2)).sqrt()
    }
}

pub fn pointDamage(Target: Object, Amount: f32, DamageType: &str, Causer: Option<Object>) -> bool {
    let (Some(Library), Some(Kind)) = (gameplayStatics(), classOf(DamageType)) else { return false };
    Library
        .call("ApplyPointDamage", |Arguments| {
            Arguments.setObject("DamagedActor", Target);
            Arguments.set::<f32>("BaseDamage", Amount);
            Arguments.set::<[f64; 3]>("HitFromDirection", [0.0, 0.0, -1.0]);
            if let Some(Causer) = Causer {
                Arguments.setObject("DamageCauser", Causer);
            }
            Arguments.setObject("DamageTypeClass", Kind);
        })
        .and_then(|mut Result| Result.get::<f32>("ReturnValue"))
        .map(|Dealt| Dealt > 0.0)
        .unwrap_or(false)
}
