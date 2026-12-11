use crate::engine::{Object, actorsOf, enumName, enumValue};
use crate::table::{Table, Value};
use crate::world::{self, Actor, Transform};

pub const NpcTable: &str = "/Game/Blueprints/DataTables/DT_NPCList.DT_NPCList";
pub const SpawnTable: &str = "/Game/Blueprints/DataTables/DT_NPCSpawns.DT_NPCSpawns";
pub const NpcClass: &str = "/Game/Blueprints/Characters/NPCs/NPC_Base_ParentBP.NPC_Base_ParentBP_C";
pub const ControllerClass: &str = "/Game/Blueprints/Characters/NPCs/Abiotic_AI_Controller_ParentBP.Abiotic_AI_Controller_ParentBP_C";
pub const FactionEnum: &str = "/Script/AbioticFactor.EFactions";
pub const KillDamageType: &str = "/Game/Blueprints/DamageTypes/DamageType_Blunt.DamageType_Blunt_C";
pub const PuppetController: &str = "/Game/Blueprints/Characters/NPCs/AI_Controller_Braindead.AI_Controller_Braindead_C";
const MovingStatus: u8 = 3;
const SnapToTarget: u8 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Melee {
    ForwardSwing = 1,
    PowerAttack = 2,
    SpinAttack = 3,
    ForwardStomp = 4,
    BehindCounterAttack = 5,
    Grab = 6,
    High = 9,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Brain<'a> {
    Game,
    Puppet,
    Tree(&'a str),
}
const HealthFields: [&str; 6] = ["HP_Head", "HP_Torso", "HP_LeftArm", "HP_RightArm", "HP_LeftLeg", "HP_RightLeg"];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Faction {
    HostileToAllExceptSameType,
    HostileToAll,
    Scientists,
    Military,
    EvilScientists,
    PlanetX,
    Keystone,
    WeirdScientists,
    MadScientists,
    Undead,
    Puppeteer,
    Pillager,
    Maggots,
    FleshFauna,
    Mother,
    HostileVogoth,
    Sangur,
}

impl Faction {
    pub const All: [Faction; 17] = [
        Faction::HostileToAllExceptSameType,
        Faction::HostileToAll,
        Faction::Scientists,
        Faction::Military,
        Faction::EvilScientists,
        Faction::PlanetX,
        Faction::Keystone,
        Faction::WeirdScientists,
        Faction::MadScientists,
        Faction::Undead,
        Faction::Puppeteer,
        Faction::Pillager,
        Faction::Maggots,
        Faction::FleshFauna,
        Faction::Mother,
        Faction::HostileVogoth,
        Faction::Sangur,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Faction::HostileToAllExceptSameType => "HostileToAllExceptSameType",
            Faction::HostileToAll => "HostileToAll",
            Faction::Scientists => "Scientists",
            Faction::Military => "Military",
            Faction::EvilScientists => "EvilScientists",
            Faction::PlanetX => "PlanetX",
            Faction::Keystone => "Keystone",
            Faction::WeirdScientists => "WeirdScientists",
            Faction::MadScientists => "MadScientists",
            Faction::Undead => "Undead",
            Faction::Puppeteer => "Puppeteer",
            Faction::Pillager => "Pillager",
            Faction::Maggots => "Maggots",
            Faction::FleshFauna => "FleshFauna",
            Faction::Mother => "Mother",
            Faction::HostileVogoth => "HostileVogoth",
            Faction::Sangur => "Sangur",
        }
    }

    pub fn value(self) -> Option<u8> {
        enumValue(FactionEnum, self.name()).map(|Found| Found as u8)
    }

    pub fn fromValue(Value: u8) -> Option<Faction> {
        let Name = enumName(FactionEnum, i64::from(Value))?;
        Faction::All.into_iter().find(|Known| Known.name().eq_ignore_ascii_case(&Name))
    }
}

pub fn table() -> Option<Table> {
    Table::find(NpcTable)
}

pub fn rows() -> Vec<String> {
    table().map(|Found| Found.names()).unwrap_or_default()
}

pub fn exists(Row: &str) -> bool {
    table().map(|Found| Found.has(Row)).unwrap_or(false)
}

pub fn row(Row: &str) -> Option<Value> {
    table()?.row(Row)
}

pub fn displayName(Row: &str) -> String {
    row(Row).and_then(|Found| Found.getText("DisplayName")).unwrap_or_default()
}

pub fn classOf(Row: &str) -> Option<String> {
    crate::items::softPath(&row(Row)?, "NPCSpawnClass").filter(|Path| !Path.is_empty())
}

pub struct NpcDefinition {
    pub Name: String,
    Row: Value,
    Holder: Table,
}

pub fn define(Name: &str, From: &str) -> Option<NpcDefinition> {
    let Holder = table()?;
    let Row = Holder.copyRow(From)?;
    Some(NpcDefinition { Name: Name.to_string(), Row, Holder })
}

pub fn edit(Name: &str) -> Option<NpcDefinition> {
    define(Name, Name)
}

impl NpcDefinition {
    pub fn name(mut self, Text: &str) -> Self {
        self.Row.setText("DisplayName", Text);
        self
    }

    pub fn health(mut self, Total: f64) -> Self {
        let Current: f64 = HealthFields.iter().filter_map(|Field| self.Row.get::<f64>(Field)).sum();
        if Current > 0.0 {
            self = self.healthScale(Total / Current);
        }
        self
    }

    pub fn healthScale(mut self, Scale: f64) -> Self {
        for Field in HealthFields {
            if let Some(Value) = self.Row.get::<f64>(Field) {
                self.Row.set::<f64>(Field, Value * Scale);
            }
        }
        self
    }

    pub fn limbHealth(mut self, Values: [f64; 6]) -> Self {
        for (Field, Value) in HealthFields.iter().zip(Values) {
            self.Row.set::<f64>(Field, Value);
        }
        self
    }

    pub fn melee(mut self, Damage: f64) -> Self {
        self.Row.set::<f64>("MeleeAttackDamagePerHit", Damage);
        self
    }

    pub fn ranged(mut self, Damage: f64) -> Self {
        self.Row.set::<f64>("RangedAttackDamagePerHit", Damage);
        self
    }

    pub fn speed(mut self, Walk: f64, Sprint: f64) -> Self {
        self.Row.set::<f64>("DefaultWalkSpeed", Walk);
        self.Row.set::<f64>("DefaultSprintSpeed", Sprint);
        self
    }

    pub fn faction(mut self, Chosen: Faction) -> Self {
        if let Some(Value) = Chosen.value() {
            self.Row.set::<u8>("DefaultFaction", Value);
        }
        self
    }

    pub fn doors(mut self, CanOpen: bool) -> Self {
        self.Row.setBool("CanOpenDoors", CanOpen);
        self
    }

    pub fn xp(mut self, Multiplier: f64) -> Self {
        self.Row.set::<f64>("NPC_Hit_XP_Multiplier", Multiplier);
        self
    }

    pub fn puppet(mut self) -> Self {
        self.Row.setAsset("AIControllerClass", PuppetController);
        self.Row.setAsset("BehaviorTree", "");
        self
    }

    pub fn noLoot(self) -> Self {
        if let Some(mut Loot) = self.Row.list("PotentialLootWhenKilled") {
            Loot.resize(0);
        }
        self
    }

    pub fn edit(mut self, Change: impl FnOnce(&mut Value)) -> Self {
        Change(&mut self.Row);
        self
    }

    pub fn row(&self) -> &Value {
        &self.Row
    }

    pub fn register(self) -> bool {
        self.Holder.add(&self.Name, &self.Row)
    }
}

pub fn addToSpawns(SpawnRow: &str, Row: &str, Weight: f32) -> bool {
    let Some(Holder) = Table::find(SpawnTable) else { return false };
    let Some(Copy) = Holder.copyRow(SpawnRow) else { return false };
    let Some(mut Entries) = Copy.list("SpawnEntries") else { return false };
    let Some(Index) = Entries.push() else { return false };
    if let Some(mut Entry) = Entries.element(Index) {
        Entry.setRowName("NPCToSpawn", Row);
        Entry.set::<f32>("SpawnChanceWeight", Weight);
        Entry.setBool("bUsesNormalLoadUnloadLogic", true);
    }
    Holder.add(SpawnRow, &Copy)
}

pub fn removeFromSpawns(Row: &str) -> usize {
    let Some(Holder) = Table::find(SpawnTable) else { return 0 };
    let mut Changed = 0;
    for SpawnRow in Holder.names() {
        let Some(Copy) = Holder.copyRow(&SpawnRow) else { continue };
        let Some(Entries) = Copy.list("SpawnEntries") else { continue };
        let Kept: Vec<(String, f32, String, bool)> = (0..Entries.len())
            .filter_map(|Index| {
                let Entry = Entries.element(Index)?;
                Some((Entry.rowName("NPCToSpawn")?, Entry.get::<f32>("SpawnChanceWeight").unwrap_or(1.0), Entry.rowName("WorldFlagRequired").unwrap_or_default(), Entry.getBool("bUsesNormalLoadUnloadLogic").unwrap_or(true)))
            })
            .collect();
        if !Kept.iter().any(|(Name, ..)| Name.eq_ignore_ascii_case(Row)) {
            continue;
        }
        let Remaining: Vec<_> = Kept.into_iter().filter(|(Name, ..)| !Name.eq_ignore_ascii_case(Row)).collect();
        let Some(mut Fresh) = Copy.list("SpawnEntries") else { continue };
        if !Fresh.resize(Remaining.len()) {
            continue;
        }
        for (Index, (Name, Weight, Flag, Normal)) in Remaining.iter().enumerate() {
            if let Some(mut Entry) = Fresh.element(Index) {
                Entry.setRowName("NPCToSpawn", Name);
                Entry.set::<f32>("SpawnChanceWeight", *Weight);
                Entry.setRowName("WorldFlagRequired", if Flag.is_empty() { "None" } else { Flag });
                Entry.setBool("bUsesNormalLoadUnloadLogic", *Normal);
            }
        }
        if Holder.add(&SpawnRow, &Copy) {
            Changed += 1;
        }
    }
    Changed
}

pub fn spawn(Row: &str, Location: [f64; 3]) -> Option<Npc> {
    spawnWith(Row, Transform::at(Location), |_| {})
}

pub fn spawnWith(Row: &str, Place: Transform, Prepare: impl FnOnce(Npc)) -> Option<Npc> {
    if !crate::net::isServer() {
        crate::warn(&format!("npcs::spawn({Row}) runs on the server"));
        return None;
    }
    let Some(Class) = classOf(Row) else {
        crate::warn(&format!("npcs::spawn: {Row} is not an NPC row"));
        return None;
    };
    world::spawnAdjusted(&Class, Place, |Fresh| {
        if let Some(mut Handle) = Fresh.object().value("NPCRow") {
            Handle.setName("RowName", Row);
        }
        Prepare(Npc(Fresh.object()));
    })
    .map(|Made| Npc(Made.object()))
}

pub fn all() -> Vec<Npc> {
    actorsOf(NpcClass).into_iter().map(Npc).collect()
}

pub fn near(Location: [f64; 3], Radius: f64) -> Vec<Npc> {
    all().into_iter().filter(|Found| Found.actor().distanceTo(Location) <= Radius).collect()
}

pub fn ofRow(Row: &str) -> Vec<Npc> {
    all().into_iter().filter(|Found| Found.row().eq_ignore_ascii_case(Row)).collect()
}

pub fn isNpc(Target: Object) -> bool {
    Target.isAPath(NpcClass)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Npc(pub Object);

impl Npc {
    pub fn object(self) -> Object {
        self.0
    }

    pub fn actor(self) -> Actor {
        Actor(self.0)
    }

    pub fn row(self) -> String {
        self.0.value("NPCRow").and_then(|Handle| Handle.getName("RowName")).unwrap_or_default()
    }

    pub fn name(self) -> String {
        displayName(&self.row())
    }

    pub fn location(self) -> [f64; 3] {
        self.actor().location()
    }

    pub fn teleport(self, Location: [f64; 3]) -> bool {
        self.actor().setLocation(Location)
    }

    pub fn health(self) -> f32 {
        self.0.call("GetTotalHealth", |_| {}).and_then(|mut Result| Result.get::<f32>("ReturnValue")).unwrap_or(0.0)
    }

    pub fn maxHealth(self) -> f32 {
        self.0.call("GetMaxTotalHealth", |_| {}).and_then(|mut Result| Result.get::<f32>("ReturnValue")).unwrap_or(0.0)
    }

    pub fn limbHealth(self, Part: crate::player::Limb) -> f32 {
        self.0
            .call("GetLimbHealth", |Arguments| {
                Arguments.set::<u8>("Limb", Part.code());
            })
            .and_then(|mut Result| Result.get::<f32>("ReturnValue"))
            .unwrap_or(0.0)
    }

    pub fn setLimbHealth(self, Part: crate::player::Limb, Value: f32) -> bool {
        self.0
            .call("SetLimbHealth", |Arguments| {
                Arguments.set::<u8>("Limb", Part.code());
                Arguments.set::<f32>("Health", Value);
            })
            .is_some()
    }

    pub fn heal(self, Amount: f32) -> bool {
        crate::player::Limb::All.iter().all(|Part| {
            let Most = self
                .0
                .call("GetMaxLimbHealth", |Arguments| {
                    Arguments.set::<u8>("Limb", Part.code());
                })
                .and_then(|mut Result| Result.get::<f32>("ReturnValue"))
                .unwrap_or(0.0);
            Most <= 0.0 || self.setLimbHealth(*Part, (self.limbHealth(*Part) + Amount).min(Most))
        })
    }

    pub fn isDead(self) -> bool {
        self.0.getBool("IsDead").unwrap_or(false)
    }

    pub fn kill(self) -> bool {
        world::pointDamage(self.0, 1.0e7, KillDamageType, None)
    }

    pub fn damage(self, Amount: f32, DamageType: &str, Causer: Option<Object>) -> bool {
        world::pointDamage(self.0, Amount, DamageType, Causer)
    }

    fn setReplicated<T: Copy>(self, Name: &str, Value: T) -> bool {
        self.0.call("FlushNetDormancy", |_| {});
        let Done = self.0.set::<T>(Name, Value);
        self.0.markDirty(Name);
        Done
    }

    pub fn faction(self) -> Option<Faction> {
        Faction::fromValue(self.0.get::<u8>("Faction")?)
    }

    pub fn setFaction(self, Chosen: Faction) -> bool {
        Chosen.value().map(|Value| self.setReplicated::<u8>("Faction", Value)).unwrap_or(false)
    }

    pub fn freeze(self, Frozen: bool) -> bool {
        self.setReplicated::<bool>("FreezeAI", Frozen)
    }

    pub fn invincible(self, On: bool) -> bool {
        self.setReplicated::<bool>("Invincible", On)
    }

    pub fn setScale(self, Scale: f64) -> bool {
        let Done = self.actor().setScale([Scale; 3]);
        if let Some(Body) = self.0.getObject("Mesh")
            && let Some(Physics) = Body.call("GetPhysicsAsset", |_| {}).and_then(|mut Result| Result.getObject("ReturnValue"))
        {
            Body.call("SetPhysicsAsset", |Arguments| {
                Arguments.setObject("NewPhysicsAsset", Physics);
                Arguments.setBool("bForceReInit", true);
            });
        }
        Done
    }

    pub fn controller(self) -> Option<Object> {
        self.0.getObject("NPC_Controller").or_else(|| self.0.getObject("Controller"))
    }

    pub fn target(self) -> Option<Object> {
        self.controller()?.call("GetCurrentCombatTarget", |_| {})?.getObject("ReturnValue")
    }

    pub fn setTarget(self, Target: Option<Object>) -> bool {
        let Some(Brain) = self.controller() else { return false };
        Brain
            .call("SetCurrentCombatTarget", |Arguments| {
                if let Some(Target) = Target {
                    Arguments.setObject("CombatTarget", Target);
                }
            })
            .is_some()
    }

    pub fn forget(self) -> bool {
        self.controller().and_then(|Brain| Brain.call("ForgetCurrentTarget", |_| {})).is_some()
    }

    pub fn addStatus(self, Row: &str, Seconds: Option<f32>) -> bool {
        crate::status::apply(self.0, Row, Seconds)
    }

    pub fn removeStatus(self, Row: &str) -> bool {
        crate::status::remove(self.0, Row)
    }

    pub fn hasStatus(self, Row: &str) -> bool {
        crate::status::has(self.0, Row)
    }

    fn brain(self) -> Option<Object> {
        self.controller()
    }

    fn moveCall(self, Goal: Result<[f64; 3], Object>, Acceptance: f32, Pathfinding: bool) -> bool {
        let Some(Brain) = self.brain() else { return false };
        let Function = if Goal.is_ok() { "MoveToLocation" } else { "MoveToActor" };
        Brain
            .call(Function, |Arguments| {
                match Goal {
                    Ok(Location) => {
                        Arguments.set::<[f64; 3]>("Dest", Location);
                        Arguments.setBool("bProjectDestinationToNavigation", true);
                    }
                    Err(Target) => {
                        Arguments.setObject("Goal", Target);
                    }
                }
                Arguments.set::<f32>("AcceptanceRadius", Acceptance);
                Arguments.setBool("bStopOnOverlap", true);
                Arguments.setBool("bUsePathfinding", Pathfinding);
                Arguments.setBool("bCanStrafe", false);
                Arguments.setBool("bAllowPartialPath", true);
            })
            .and_then(|mut Result| Result.get::<u8>("ReturnValue"))
            .map(|Outcome| Outcome != 0)
            .unwrap_or(false)
    }

    pub fn moveTo(self, Location: [f64; 3], Acceptance: f32) -> bool {
        self.moveCall(Ok(Location), Acceptance, true)
    }

    pub fn moveStraight(self, Location: [f64; 3], Acceptance: f32) -> bool {
        self.moveCall(Ok(Location), Acceptance, false)
    }

    pub fn follow(self, Target: Object, Acceptance: f32) -> bool {
        self.moveCall(Err(Target), Acceptance, true)
    }

    pub fn stop(self) -> bool {
        self.brain().and_then(|Brain| Brain.call("StopMovement", |_| {})).is_some()
    }

    pub fn isMoving(self) -> bool {
        self.brain().and_then(|Brain| Brain.call("GetMoveStatus", |_| {})).and_then(|mut Result| Result.get::<u8>("ReturnValue")).map(|Status| Status == MovingStatus).unwrap_or(false)
    }

    pub fn lookAt(self, Target: Object) -> bool {
        self.brain()
            .and_then(|Brain| {
                Brain.call("K2_SetFocus", |Arguments| {
                    Arguments.setObject("NewFocus", Target);
                })
            })
            .is_some()
    }

    pub fn lookAtPoint(self, Location: [f64; 3]) -> bool {
        self.brain()
            .and_then(|Brain| {
                Brain.call("K2_SetFocalPoint", |Arguments| {
                    Arguments.set::<[f64; 3]>("FP", Location);
                })
            })
            .is_some()
    }

    pub fn clearLook(self) -> bool {
        self.brain().and_then(|Brain| Brain.call("K2_ClearFocus", |_| {})).is_some()
    }

    pub fn setSpeed(self, Walk: f64) -> bool {
        self.0.call("FlushNetDormancy", |_| {});
        let Done = match self.0.property("WalkSpeed").map(|Found| Found.TypeName) {
            Some(Kind) if Kind == "FloatProperty" => self.0.set::<f32>("WalkSpeed", Walk as f32),
            Some(_) => self.0.set::<f64>("WalkSpeed", Walk),
            None => false,
        };
        self.0.markDirty("WalkSpeed");
        self.0.call("OnRep_WalkSpeed", |_| {});
        Done
    }

    pub fn setBrain(self, Chosen: Brain) -> bool {
        let Some(Controller) = self.brain() else { return false };
        match Chosen {
            Brain::Game => Controller.getObject("BrainComponent").and_then(|Logic| Logic.call("RestartLogic", |_| {})).is_some(),
            Brain::Puppet => Controller
                .getObject("BrainComponent")
                .and_then(|Logic| {
                    Logic.call("StopLogic", |Arguments| {
                        Arguments.setString("Reason", "SCIENCE!");
                    })
                })
                .is_some(),
            Brain::Tree(Path) => {
                let Some(Tree) = Object::load("/Script/AIModule.BehaviorTree", Path) else { return false };
                Controller
                    .call("RunBehaviorTree", |Arguments| {
                        Arguments.setObject("BTAsset", Tree);
                    })
                    .and_then(|mut Result| Result.getBool("ReturnValue"))
                    .unwrap_or(false)
            }
        }
    }

    pub fn attack(self, Kind: Melee, At: [f64; 3]) -> bool {
        self.0
            .call("Server_DoMeleeAttackCustom", |Arguments| {
                Arguments.set::<u8>("MeleeAttackType", Kind as u8);
                Arguments.set::<[f64; 3]>("Location", At);
            })
            .is_some()
    }

    pub fn playMontage(self, Path: &str, Rate: f32, Lock: bool) -> bool {
        let Some(Montage) = Object::load("/Script/Engine.AnimMontage", Path) else { return false };
        self.0
            .call("PlayThirdPersonMontage", |Arguments| {
                Arguments.setBool("LockInPlace", Lock);
                Arguments.setObject("MontageToPlay", Montage);
                Arguments.setBool("HideHeldItemDuringAnim", false);
                Arguments.set::<f32>("PlayRate", Rate);
                Arguments.setBool("SecondaryUse", false);
            })
            .is_some()
    }

    pub fn body(self) -> Option<Object> {
        self.0.getObject("Mesh")
    }

    pub fn setBody(self, Mesh: &str, AnimClass: Option<&str>) -> bool {
        let Some(Skin) = self.body() else { return false };
        let Some(Asset) = Object::load("/Script/Engine.SkeletalMesh", Mesh) else { return false };
        Skin.call("SetSkinnedAssetAndUpdate", |Arguments| {
            Arguments.setObject("NewMesh", Asset);
            Arguments.setBool("bReinitPose", true);
        });
        if let Some(Path) = AnimClass
            && let Some(Class) = world::classOf(Path)
        {
            Skin.call("SetAnimClass", |Arguments| {
                Arguments.setObject("NewClass", Class);
            });
        }
        true
    }

    pub fn hideBody(self, Hidden: bool) -> bool {
        self.body()
            .and_then(|Skin| {
                Skin.call("SetVisibility", |Arguments| {
                    Arguments.setBool("bNewVisibility", !Hidden);
                    Arguments.setBool("bPropagateToChildren", false);
                })
            })
            .is_some()
    }

    pub fn attachPart(self, Mesh: &str, Bone: &str, Offset: [f64; 3], Scale: f64) -> Option<Actor> {
        self.attachPartActor(Object::load("/Script/Engine.StaticMesh", Mesh)?, Bone, Offset, Scale)
    }

    pub fn attachModel(self, Mesh: Object, Bone: &str, Offset: [f64; 3], Scale: f64) -> Option<Object> {
        let Skin = self.body()?;
        crate::bodies::attachRelative(self.0, Skin, Mesh, Bone, crate::bodies::Pose::at(Offset).scaled([Scale; 3]), false)
    }

    pub fn wearModel(self, Path: &str, Material: Option<Object>) -> usize {
        let Some(Skin) = self.body() else { return 0 };
        let Parts = crate::models::loadParts(Path, crate::models::ObjOptions::default(), Material);
        if Parts.is_empty() {
            crate::warn(&format!("npcs: {Path} has no parts to wear"));
            return 0;
        }
        let Root = crate::bodies::rootBone(Skin).unwrap_or_default();
        let mut Worn = 0;
        for (Name, Mesh) in &Parts {
            let Bone = if !Name.is_empty() && crate::bodies::hasBone(Skin, Name) { Name.clone() } else { Root.clone() };
            if crate::bodies::attach(self.0, Skin, *Mesh, &Bone, crate::bodies::Pose::Identity, false).is_some() {
                Worn += 1;
            }
        }
        crate::bodies::hideSkin(self.0, true);
        Worn
    }

    fn attachPartActor(self, Mesh: Object, Bone: &str, Offset: [f64; 3], Scale: f64) -> Option<Actor> {
        let Skin = self.body()?;
        let Part = world::meshActorOf(Mesh, Transform::at(self.location()).scaled([Scale; 3]))?;
        Part.setCollision(false);
        Part.object().call("K2_AttachToComponent", |Arguments| {
            Arguments.setObject("Parent", Skin);
            Arguments.setName("SocketName", Bone);
            Arguments.set::<u8>("LocationRule", SnapToTarget);
            Arguments.set::<u8>("RotationRule", SnapToTarget);
            Arguments.set::<u8>("ScaleRule", 0);
            Arguments.setBool("bWeldSimulatedBodies", false);
        });
        Part.object().call("K2_SetActorRelativeLocation", |Arguments| {
            Arguments.set::<[f64; 3]>("NewRelativeLocation", Offset);
            Arguments.setBool("bSweep", false);
            Arguments.setBool("bTeleport", true);
        });
        Some(Part)
    }

    pub fn despawn(self) -> bool {
        if let Some(Brain) = self.controller()
            && Brain.call("Despawn", |_| {}).is_some()
        {
            return true;
        }
        self.actor().destroy()
    }
}
