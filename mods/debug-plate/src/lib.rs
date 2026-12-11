#![allow(non_snake_case, non_upper_case_globals)]

use std::collections::HashMap;
use std::sync::Mutex;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;
use std::time::Duration;

use science::net::{self, Client, NetMode};
use science::world::{self, Actor, Transform};
use science::engine::Object;
use science::render::{Material, Texture};
use science::sandbox::{self, Setting};
use science::worlds::{self, WorldType};
use science::entities::{Entity, Frozen, Passive};
use science::npcs::{self, Npc};
use science::{effects, sound};
use science::{Mod, items, player, scienceMod};

const SkyCenter: [f64; 3] = [0.0, 0.0, 300000.0];
const GroundCenter: [f64; 3] = [0.0, 0.0, -50.0];
const FlatWorld: &str = "science.debug-plate.flat";
const PlateScale: [f64; 3] = [100.0, 100.0, 1.0];
const PlateTop: f64 = 50.0;
const Hammer: &str = "science_debug_hammer";
const CubeClass: &str = "/Game/Blueprints/Environment/Destructibles/Abiotic_GenericDestructible_BP.Abiotic_GenericDestructible_BP_C";
const GridMaterial: &str = "/Engine/EngineMaterials/WorldGridMaterial.WorldGridMaterial";
const BluntDamage: &str = "/Game/Blueprints/DamageTypes/DamageType_Blunt.DamageType_Blunt_C";
const CubeOffset: [f64; 3] = [800.0, 0.0, 150.0];
const DefaultHealth: i32 = 300;
const HealthSetting: &str = "DebugPlateCubeHealth";
const CubeRadius: f64 = 2000.0;

static Built: AtomicUsize = AtomicUsize::new(0);
static Cube: Mutex<Option<Actor>> = Mutex::new(None);
static Returns: Mutex<Option<HashMap<String, [f64; 3]>>> = Mutex::new(None);
static FullHealth: Mutex<Option<HashMap<(usize, usize), f64>>> = Mutex::new(None);

scienceMod! {
    Identity: "science.debug-plate",
    Name: "Debug Plate",
    Side: Both,
    Start: start,
}

const CubeKnife: &str = "science_debug_cube_knife";
const KnifeModel: &str = "models/cube_knife.obj";
const KnifeIcon: &str = "icons/cube_knife.png";
const WhiteMaterial: &str = "/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial";

fn knifeModel() -> Option<Object> {
    let White = Object::load("/Script/Engine.MaterialInterface", WhiteMaterial);
    science::models::load(KnifeModel, science::models::ObjOptions::default(), White)
}

fn tagNoImpact(Found: Actor) {
    let Tag = science::engine::makeName("noimpact");
    if let Some(mut Tags) = science::table::List::of(Found.object(), "Tags")
        && let Some(Index) = Tags.push()
    {
        Tags.set::<u64>(Index, Tag);
    }
    for Mesh in science::render::meshes(Found.object()) {
        if let Some(mut Tags) = science::table::List::of(Mesh, "ComponentTags")
            && let Some(Index) = Tags.push()
        {
            Tags.set::<u64>(Index, Tag);
        }
    }
}

fn at(Offset: [f64; 3]) -> [f64; 3] {
    let Center = center();
    [Center[0] + Offset[0], Center[1] + Offset[1], Center[2] + Offset[2]]
}

fn center() -> [f64; 3] {
    if worlds::isActive(FlatWorld) { GroundCenter } else { SkyCenter }
}

fn autoTest() -> bool {
    std::env::current_exe().ok().and_then(|Exe| Some(Exe.parent()?.join("SCIENCE").join("debug-plate-auto.txt"))).map(|File| File.exists()).unwrap_or(false)
}

fn defineKnife() {
    let Model = knifeModel();
    let Made = items::define(CubeKnife, "knife")
        .map(|Item| {
            let Item = Item.name("Debug Cube Knife").description("A white block that cuts like a knife, built from an OBJ file in the mod. Harvest bodies with it.").iconImage(KnifeIcon);
            match Model {
                Some(Mesh) => Item.meshObject(Mesh).register(),
                None => Item.mesh(world::CubeMesh).register(),
            }
        })
        .unwrap_or(false);
    if !Made {
        science::warn("debug plate: the cube knife could not be defined");
    }
}

fn defineTool() {
    let Made = items::define(Hammer, "weapon_pipe")
        .map(|Item| {
            Item.name("Debug Hammer")
                .description("Breaks things on the debug plate.")
                .durability(100000.0)
                .weapon(|Weapon| {
                    Weapon.set::<f64>("DamagePerHit", 120.0);
                })
                .register()
        })
        .unwrap_or(false);
    if !Made {
        science::warn("debug plate: the debug hammer could not be defined");
    }
}

fn defineSettings() {
    let Made = Setting::number(HealthSetting, "Debug Cube Health", DefaultHealth, 10, 5000)
        .describe("How much damage the breakable cube on the debug plate takes before it breaks.")
        .section("Debug Plate")
        .register();
    if !Made {
        science::warn("debug plate: the cube health setting could not be registered");
    }
}

fn setup() {
    defineTool();
    defineKnife();
    defineSettings();
}

fn cubeHealth() -> f64 {
    let Wanted = sandbox::getInt(HealthSetting);
    f64::from(if Wanted > 0 { Wanted } else { DefaultHealth })
}

fn buildPlate() {
    let Here = science::engine::world().map(|Found| Found.address()).unwrap_or(0);
    if Here == 0 || Built.swap(Here, Ordering::AcqRel) == Here {
        return;
    }
    let Center = center();
    let Plate = world::meshActor(world::CubeMesh, Transform::at(Center).scaled(PlateScale));
    if let Some(Plate) = Plate {
        tagNoImpact(Plate);
    }
    if let (Some(Plate), Some(Grid)) = (Plate, science::engine::Object::load("/Script/Engine.Material", GridMaterial))
        && let Some(Component) = Plate.component("StaticMeshComponent")
    {
        world::setMaterial(Component, 0, Grid);
    }
    let mut Lights = 0;
    if net::mode() != NetMode::DedicatedServer {
        for X in [-3000.0, 0.0, 3000.0] {
            for Y in [-3000.0, 0.0, 3000.0] {
                if world::pointLight(at([X, Y, 1200.0]), 80000.0, 6000.0, [1.0, 0.97, 0.9, 1.0]).is_some() {
                    Lights += 1;
                }
            }
        }
    }
    science::info(&format!("debug plate: plate {} at {Center:?}, {Lights} light(s)", if Plate.is_some() { "built" } else { "missing" }));
}

fn shapeCube(Found: Actor) {
    if let Some(Component) = Found.component("StaticMesh") {
        world::setMobility(Component, 2);
        world::setMesh(Component, world::CubeMesh);
        if net::mode() != NetMode::DedicatedServer
            && let Some(Instance) = Material::find(world::CrackedWoodMaterial).and_then(|Found| Found.instance())
        {
            if let Some(Grid) = Object::load("/Script/Engine.Texture2D", world::WhiteGridTexture) {
                Instance.texture("Texture", Texture::Object(Grid));
            }
            Instance.applyTo(Component, 0);
            Instance.release();
        }
    }
    Found.setScale([2.0, 2.0, 2.0]);
    if let Some(Crash) = sound::asset(sound::BreakSound) {
        Found.object().set::<usize>("BreakSFX", Crash.address());
    }
    let Now = Found.object().get::<f64>("Health").filter(|Health| *Health > 0.0).unwrap_or_else(cubeHealth);
    if let Ok(mut Map) = FullHealth.lock() {
        Map.get_or_insert_with(HashMap::new).entry(cubeKey(Found)).or_insert(Now);
    }
    showDamage(Found);
}

fn showDamage(Found: Actor) {
    if net::mode() == NetMode::DedicatedServer {
        return;
    }
    let Known = FullHealth.lock().ok().and_then(|Map| Map.as_ref()?.get(&cubeKey(Found)).copied());
    let Most = Known.unwrap_or_else(cubeHealth).max(1.0);
    let Left = Found.object().get::<f64>("Health").unwrap_or(Most);
    Found.setWear((1.0 - Left / Most) as f32);
}

fn cubeKey(Found: Actor) -> (usize, usize) {
    (science::engine::world().map(|Here| Here.address()).unwrap_or(0), Found.object().address())
}

fn isPlateCube(Found: Actor) -> bool {
    Found.distanceTo(at(CubeOffset)) < CubeRadius
}

fn spawnCube() -> Option<Actor> {
    let Found = world::spawnWith(CubeClass, Transform::at(at(CubeOffset)), |Fresh| {
        Fresh.object().set::<f64>("Health", cubeHealth());
    })?;
    shapeCube(Found);
    if let Ok(mut Slot) = Cube.lock() {
        *Slot = Some(Found);
    }
    Some(Found)
}

fn cubes() -> Vec<Actor> {
    science::engine::actorsOf(CubeClass).into_iter().map(Actor).filter(|Found| isPlateCube(*Found)).collect()
}

fn cubeState(Found: Actor) -> String {
    format!("health {:.0}, broken {}", Found.object().get::<f64>("Health").unwrap_or(-1.0), Found.object().getBool("Broken").unwrap_or(false))
}

fn arrive(Target: Client) {
    buildPlate();
    let Existing = cubes();
    if Existing.iter().all(|Found| Found.object().getBool("Broken").unwrap_or(false)) {
        for Found in Existing {
            if let Ok(mut Map) = FullHealth.lock()
                && let Some(Known) = Map.as_mut()
            {
                Known.remove(&cubeKey(Found));
            }
            Found.destroy();
        }
        match spawnCube() {
            Some(Found) => science::info(&format!("debug plate: breakable cube spawned ({})", cubeState(Found))),
            None => science::warn("debug plate: the breakable cube could not be spawned"),
        }
    }
    let Some(Visitor) = player::of(Target).or_else(player::local) else {
        science::warn("debug plate: no character for the player");
        return;
    };
    let Key = Target.id();
    let Back = Returns.lock().ok().and_then(|mut Map| Map.get_or_insert_with(HashMap::new).remove(&Key));
    if let Some(Position) = Back {
        Visitor.teleport(Position, 0.0);
        science::info(&format!("debug plate: {} went back to {Position:?}", Visitor.name()));
        return;
    }
    if let Ok(mut Map) = Returns.lock() {
        Map.get_or_insert_with(HashMap::new).insert(Key, Visitor.position());
    }
    let Moved = Visitor.teleport(at([0.0, 0.0, PlateTop + 120.0]), 0.0);
    if Visitor.count(Hammer) == 0 {
        Visitor.give(Hammer, 1);
    }
    if Visitor.count(CubeKnife) == 0 {
        Visitor.give(CubeKnife, 1);
    }
    science::info(&format!("debug plate: {} teleported {Moved}, now at {:?}, carries {} debug hammer(s)", Visitor.name(), Visitor.position(), Visitor.count(Hammer)));
    if autoTest() {
        science::engine::runLater(Duration::from_secs(15), move || {
            science::info(&format!("debug plate test: 15 s later {} is at {:?}", Visitor.name(), Visitor.position()));
        });
    }
}

fn damageTest() {
    let Found = cubes();
    let Some(First) = Found.first().copied() else {
        science::warn("debug plate test: no cube to hit");
        return;
    };
    science::info(&format!("debug plate test: cube before hits: {}", cubeState(First)));
    for Hit in 1..=3 {
        let Dealt = world::pointDamage(First.object(), 120.0, BluntDamage, None);
        science::info(&format!("debug plate test: hit {Hit} dealt {Dealt}: {}", cubeState(First)));
    }
}

fn buildFlatWorld() {
    buildPlate();
    if net::isServer() && cubes().is_empty() {
        match spawnCube() {
            Some(Found) => science::info(&format!("debug plate: flat world built, cube spawned ({})", cubeState(Found))),
            None => science::warn("debug plate: the breakable cube could not be spawned"),
        }
    }
}

const JokeLeyak: &str = "science_debug_leyak";
const GhostMaterial: &str = "/Game/Textures/M_AbioticHologram_ExorSpirit.M_AbioticHologram_ExorSpirit";
const PoseableClass: &str = "/Script/Engine.PoseableMeshComponent";
const ActorClass: &str = "/Script/Engine.Actor";
const ZipStep: f64 = 260.0;
const ZipEvery: Duration = Duration::from_millis(60);
const GhostEvery: Duration = Duration::from_millis(80);
const GhostLife: Duration = Duration::from_millis(600);

static Joking: AtomicBool = AtomicBool::new(false);
static Ghosting: AtomicBool = AtomicBool::new(false);
static Seed: AtomicU64 = AtomicU64::new(0x9e37_79b9_7f4a_7c15);
static ZipTargets: Mutex<Option<HashMap<usize, [f64; 3]>>> = Mutex::new(None);
static Ghosts: Mutex<VecDeque<(Actor, Instant)>> = Mutex::new(VecDeque::new());
static ZipCount: AtomicU64 = AtomicU64::new(0);
static GhostReported: AtomicBool = AtomicBool::new(false);

fn random() -> f64 {
    let mut Value = Seed.load(Ordering::Relaxed);
    Value ^= Value << 13;
    Value ^= Value >> 7;
    Value ^= Value << 17;
    Seed.store(Value, Ordering::Relaxed);
    (Value >> 11) as f64 / (1u64 << 53) as f64
}

fn defineJoke() {
    let Made = Entity::new(JokeLeyak, "Leyak")
        .name("Leyak?")
        .behaviour(Passive)
        .behaviour(Frozen)
        .onSpawn(|Who| {
            if net::isServer() {
                Who.object().set::<bool>("HasBeenXrayed", true);
                Who.object().markDirty("HasBeenXrayed");
                Who.object().call("OnRep_HasBeenXrayed", |_| {});
            }
            startGhosts();
        })
        .register();
    if !Made {
        science::warn("debug plate: the joke Leyak could not be registered");
    }
}

fn distance(A: [f64; 3], B: [f64; 3]) -> f64 {
    ((A[0] - B[0]).powi(2) + (A[1] - B[1]).powi(2) + (A[2] - B[2]).powi(2)).sqrt()
}

fn zipStep() {
    let Leyaks = npcs::ofRow(JokeLeyak);
    if ZipCount.fetch_add(1, Ordering::Relaxed) % 33 == 0
        && let Some(First) = Leyaks.first()
    {
        science::info(&format!("debug plate: joke Leyak zipping at {:?}", First.location().map(|Axis| Axis.round())));
    }
    let Players: Vec<[f64; 3]> = player::all().into_iter().map(|Found| Found.position()).collect();
    let Ok(mut Guard) = ZipTargets.lock() else { return };
    let Targets = Guard.get_or_insert_with(HashMap::new);
    for Leyak in Leyaks {
        let Here = Leyak.location();
        let Some(Chased) = Players.iter().copied().min_by(|A, B| distance(*A, Here).total_cmp(&distance(*B, Here))) else { continue };
        let Key = Leyak.object().address();
        if distance(Chased, Here) > 2500.0 {
            Leyak.teleport([Chased[0] + 500.0, Chased[1], Chased[2]]);
            Targets.remove(&Key);
            continue;
        }
        let Goal = match Targets.get(&Key) {
            Some(Goal) if distance(*Goal, Here) > ZipStep => *Goal,
            _ => {
                let Angle = random() * std::f64::consts::TAU;
                let Radius = 300.0 + random() * 700.0;
                let Fresh = [Chased[0] + Angle.cos() * Radius, Chased[1] + Angle.sin() * Radius, Chased[2]];
                Targets.insert(Key, Fresh);
                Fresh
            }
        };
        let Gap = distance(Goal, Here).max(1.0);
        let Step = ZipStep.min(Gap) / Gap;
        let Next = [Here[0] + (Goal[0] - Here[0]) * Step, Here[1] + (Goal[1] - Here[1]) * Step, Here[2] + (Goal[2] - Here[2]) * Step];
        Leyak.teleport(Next);
        let Yaw = (Chased[1] - Next[1]).atan2(Chased[0] - Next[0]).to_degrees();
        Leyak.object().call("K2_SetActorRotation", |Arguments| {
            Arguments.set::<[f64; 3]>("NewRotation", [0.0, Yaw, 0.0]);
            Arguments.setBool("bTeleportPhysics", true);
        });
    }
}

fn startZipping() {
    if Joking.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        while Joking.load(Ordering::Acquire) {
            std::thread::sleep(ZipEvery);
            science::engine::runOnGameThread(zipStep);
        }
    });
}

fn ghostOf(Leyak: Npc) -> Option<Actor> {
    let Source = Leyak.object().getObject("Mesh")?;
    let Asset = Source.call("GetSkeletalMeshAsset", |_| {})?.getObject("ReturnValue")?;
    let Place = Source.call("K2_GetComponentToWorld", |_| {})?.value("ReturnValue")?.copy();
    let Holder = world::spawn(ActorClass, Transform::at(Leyak.location()))?;
    let Class = Object::find(PoseableClass)?;
    let Pose = Holder
        .object()
        .call("AddComponentByClass", |Arguments| {
            Arguments.setObject("Class", Class);
            Arguments.setBool("bManualAttachment", false);
            if let Some(mut Relative) = Arguments.value("RelativeTransform") {
                Relative.set::<[f64; 4]>("Rotation", [0.0, 0.0, 0.0, 1.0]);
                Relative.set::<[f64; 3]>("Translation", [0.0; 3]);
                Relative.set::<[f64; 3]>("Scale3D", [1.0; 3]);
            }
            Arguments.setBool("bDeferredFinish", false);
        })?
        .getObject("ReturnValue")?;
    Pose.call("SetSkinnedAssetAndUpdate", |Arguments| {
        Arguments.setObject("NewMesh", Asset);
        Arguments.setBool("bReinitPose", true);
    });
    Pose.call("K2_SetWorldTransform", |Arguments| {
        Arguments.setValue("NewTransform", &Place);
        Arguments.setBool("bTeleport", true);
    });
    Pose.call("CopyPoseFromSkeletalComponent", |Arguments| {
        Arguments.setObject("InComponentToCopy", Source);
    });
    if let Some(Look) = Object::load("/Script/Engine.MaterialInterface", GhostMaterial) {
        let Slots = Pose.call("GetNumMaterials", |_| {}).and_then(|mut Result| Result.get::<i32>("ReturnValue")).unwrap_or(1);
        for Slot in 0..Slots.max(1) {
            world::setMaterial(Pose, Slot, Look);
        }
    }
    Some(Holder)
}

fn ghostTick() -> bool {
    let Leyaks = npcs::ofRow(JokeLeyak);
    for Leyak in &Leyaks {
        let Made = ghostOf(*Leyak);
        if !GhostReported.swap(true, Ordering::AcqRel) {
            science::info(&format!("debug plate: first Leyak ghost made {}", Made.is_some()));
        }
        if let Some(Made) = Made
            && let Ok(mut List) = Ghosts.lock()
        {
            List.push_back((Made, Instant::now()));
        }
    }
    if let Ok(mut List) = Ghosts.lock() {
        while List.front().is_some_and(|(_, Born)| Born.elapsed() >= GhostLife) {
            if let Some((Old, _)) = List.pop_front() {
                Old.destroy();
            }
        }
        return !Leyaks.is_empty() || !List.is_empty();
    }
    !Leyaks.is_empty()
}

fn startGhosts() {
    if net::mode() == NetMode::DedicatedServer || Ghosting.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        let mut Quiet = Instant::now();
        loop {
            std::thread::sleep(GhostEvery);
            let (Sender, Receiver) = std::sync::mpsc::channel();
            science::engine::runOnGameThread(move || {
                let _ = Sender.send(ghostTick());
            });
            if Receiver.recv_timeout(Duration::from_secs(2)).unwrap_or(false) {
                Quiet = Instant::now();
            } else if Quiet.elapsed() > Duration::from_secs(3) {
                break;
            }
        }
        Ghosting.store(false, Ordering::Release);
    });
}

fn isJoke(Event: &science::Event) -> bool {
    Event.object().map(|Found| Npc(Found).row() == JokeLeyak).unwrap_or(false)
}

fn cameraTour() {
    use science::camera::{self, Hold, Key, Shot};
    if camera::isControlled() {
        let Released = camera::release(1.0);
        science::info(&format!("debug plate: camera tour stopped, control back {Released}"));
        return;
    }
    let Focus = cubes().first().map(|Found| Found.location()).unwrap_or_else(|| at(CubeOffset));
    let Keys: Vec<Key> = (0..=8)
        .map(|Index| {
            let Turn = Index as f64 / 8.0 * std::f64::consts::TAU;
            let Spot = [Focus[0] + Turn.cos() * 700.0, Focus[1] + Turn.sin() * 700.0, Focus[2] + 250.0 - Index as f64 * 15.0];
            Key { At: Index as f64 * 0.75, Shot: Shot::looking(Spot, Focus).fov(70.0 + Index as f32 * 2.0) }
        })
        .collect();
    let Taken = camera::takeControl(Hold::Cutscene, 0.6);
    let Started = camera::play(&Keys, false, Some(|| {
        camera::fade(0.0, 1.0, 0.4, [0.0, 0.0, 0.0, 1.0], true);
        science::engine::runLater(Duration::from_millis(450), || {
            let Released = camera::release(0.0);
            camera::fade(1.0, 0.0, 0.6, [0.0, 0.0, 0.0, 1.0], false);
            science::info(&format!("debug plate: camera tour finished, control back {Released}, still held {}", camera::isControlled()));
        });
    }));
    science::info(&format!("debug plate: camera tour around {Focus:?}: control {Taken}, playing {Started}, view {:?}", camera::current().map(|Found| Found.Location)));
}

fn toggleJoke(Target: Client) {
    let Existing = npcs::ofRow(JokeLeyak);
    if !Existing.is_empty() {
        Joking.store(false, Ordering::Release);
        for Leyak in Existing {
            Leyak.actor().destroy();
        }
        science::info("debug plate: the joke Leyak is gone");
        return;
    }
    buildPlate();
    let Some(Visitor) = player::of(Target).or_else(player::local) else { return };
    if Visitor.position()[2] < center()[2] - 1000.0 || distance(Visitor.position(), center()) > 6000.0 {
        if let Ok(mut Map) = Returns.lock() {
            Map.get_or_insert_with(HashMap::new).insert(Target.id(), Visitor.position());
        }
        Visitor.teleport(at([0.0, 0.0, PlateTop + 120.0]), 0.0);
    }
    let Here = Visitor.position();
    match npcs::spawn(JokeLeyak, [Here[0] + 600.0, Here[1], Here[2] + 50.0]) {
        Some(Leyak) => {
            let Beside = [Here[0] + 600.0, Here[1], Here[2]];
            for Delay in [150, 600, 1500] {
                science::engine::runLater(Duration::from_millis(Delay), move || {
                    Leyak.teleport(Beside);
                });
            }
            science::info(&format!("debug plate: the joke Leyak is here ({:?})", Leyak.location()));
            startZipping();
        }
        None => science::warn("debug plate: the joke Leyak could not be spawned"),
    }
}

fn start(Science: &Mod) -> Result<(), String> {
    if autoTest() {
        Science.extendEvent("Abiotic_PlayerCharacter_C:RefreshSelectedHotbarSlot", |Event| {
            let Some(Character) = Event.object() else { return };
            science::engine::runLater(Duration::from_millis(400), move || {
                let Shown = Character.getObject("CurrentFPItemMesh").and_then(|Mesh| Mesh.getObject("StaticMesh")).map(|Mesh| Mesh.path());
                science::info(&format!("debug plate test: hand shows {Shown:?} for {:?}", Character.getName("CurrentItemRow")));
            });
        });
    }
    Science.onReady(|| science::info(&format!("debug plate: every mod has started ({} loaded)", science::mods::loaded().len())));
    Science.onEngineReady(|| science::info(&format!("debug plate: the engine is ready (world {})", science::engine::world().is_some())));
    Science.onTitleScreen(|| science::info("debug plate: the title screen is up"));
    Science.onMapLoad(|_| {
        let Here: Vec<String> = science::mods::installed().iter().map(|Entry| format!("{} {} ({:?})", Entry.Identity, Entry.Version, Entry.State)).collect();
        science::info(&format!("debug plate: mods here: {}", Here.join(", ")));
    });
    Science.onTables(setup);
    items::useModel(CubeKnife, KnifeModel);
    items::useIcon(CubeKnife, KnifeIcon);
    science::character::skipCreation(Science);
    defineJoke();
    for Blocked in ["TriggerViewedByTarget", "CheckViewedByTargetDistance", "PrepareLeyakDespawn", "OnDespawn", "DamageTargetInZone", "LeyakDamageTarget", "DoLeyakGrabAttack"] {
        Science.overrideEvent(format!("NPC_Leyak_C:{Blocked}").as_str(), |Event| {
            if !isJoke(Event) {
                Event.callOriginal();
            }
        });
    }
    Science.overrideEvent("NPC_Leyak_C:ReceiveTick", |Event| {
        if !(net::isServer() && isJoke(Event)) {
            Event.callOriginal();
        }
    });
    for Blocked in ["AI_Controller_Leyak_C:Despawn", "AI_Controller_Leyak_C:ReceiveTick", "Abiotic_AI_Controller_ParentBP_C:Despawn"] {
        Science.overrideEvent(Blocked, |Event| {
            let Driving = Event.object().and_then(|Brain| Brain.getObject("Pawn")).map(|Pawn| Npc(Pawn).row() == JokeLeyak).unwrap_or(false);
            if !Driving {
                Event.callOriginal();
            }
        });
    }
    let Joke = Science.channel("leyak");
    Joke.onServer(|Target, _| toggleJoke(Target));
    let JokeKey = Science.channel("leyak");
    Science.keybind("Leyak joke", "F9", move || {
        JokeKey.toServer(b"toggle");
    });
    let Registered = WorldType::new(FlatWorld, "Debug Flat World")
        .describe("A flat, lit grid with a breakable cube, for testing.")
        .spawnAt([0.0, 0.0, 200.0])
        .onBuild(buildFlatWorld)
        .register();
    if !Registered {
        science::warn("debug plate: the flat world type could not be registered");
    }
    Science.extendEvent("Abiotic_GenericDestructible_BP_C:OnRep_Health", |Event| {
        if let Some(Target) = Event.object().map(Actor)
            && isPlateCube(Target)
        {
            showDamage(Target);
        }
    });
    for (Target, Field) in [("Abiotic_GenericDestructible_BP_C:ReceivePointDamage", "Damage"), ("Abiotic_GenericDestructible_BP_C:ReceiveRadialDamage", "DamageReceived")] {
        Science.extendEvent(Target, move |Event| {
            if let Some(Hit) = Event.object().map(Actor)
                && isPlateCube(Hit)
            {
                let Name = |Param: &str| Event.param::<usize>(Param).filter(|Address| *Address != 0).map(|Address| Object(Address).name()).unwrap_or_default();
                science::info(&format!(
                    "debug plate: cube took {:?} {} damage (type {}, by {}, causer {}); {}",
                    Event.param::<f32>(Field),
                    if Field == "Damage" { "point" } else { "radial" },
                    Name("DamageType"),
                    Name("InstigatedBy"),
                    Name("DamageCauser"),
                    cubeState(Hit)
                ));
            }
        });
    }
    Science.extendEvent("Abiotic_GenericDestructible_BP_C:OnRep_Broken", |Event| {
        if net::mode() != NetMode::DedicatedServer
            && let Some(Target) = Event.object().map(Actor)
            && isPlateCube(Target)
            && Target.object().getBool("Broken").unwrap_or(false)
            && let Some(Mesh) = Target.component("StaticMesh")
        {
            let Shown = effects::debris(Mesh, effects::GenericDebris).is_some();
            science::info(&format!("debug plate: cube broke, debris effect {Shown}"));
        }
    });
    Science.extendEvent("Abiotic_GenericDestructible_BP_C:ReceiveBeginPlay", |Event| {
        if net::mode() == NetMode::Client
            && let Some(Target) = Event.object().map(Actor)
            && isPlateCube(Target)
        {
            shapeCube(Target);
        }
    });
    let Go = Science.channel("go");
    let Notify = Science.channel("built");
    Go.onServer(move |Target, _| {
        arrive(Target);
        Notify.toClient(Target, b"built");
        if autoTest() {
            science::engine::runLater(Duration::from_secs(8), damageTest);
            science::engine::runLater(Duration::from_secs(4), move || {
                if let Some(Visitor) = player::of(Target) {
                    science::info(&format!("debug plate test: cube knife in hotbar slot {:?}, held {}", Visitor.hotbarSlot(CubeKnife), Visitor.hold(CubeKnife)));
                }
            });
            science::engine::runLater(Duration::from_secs(7), move || {
                if let Some(Visitor) = player::of(Target) {
                    science::info(&format!("debug plate test: switched to the hammer: {}", Visitor.hold(Hammer)));
                }
            });
            science::engine::runLater(Duration::from_secs(14), move || toggleJoke(Target));
            science::engine::runLater(Duration::from_secs(26), move || toggleJoke(Target));
        }
    });
    let Shaper = Science.channel("built");
    Shaper.onClient(|_| {
        for Found in cubes() {
            shapeCube(Found);
        }
    });
    let Requester = Science.channel("go");
    Science.keybind("Camera tour", "F10", || science::engine::runOnGameThread(cameraTour));
    Science.keybind("Debug plate", "F8", move || {
        if net::mode() == NetMode::Client {
            buildPlate();
        }
        Requester.toServer(b"go");
    });
    let Announce = Science.channel("go");
    Science.onMapLoad(move |Map| {
        if autoTest() && Map != "MainMenu" {
            science::engine::runLater(Duration::from_secs(25), || {
                let Where = player::local().map(|Found| (Found.position(), Found.totalHealth(), Found.isAlive()));
                science::info(&format!("debug plate test: flat world {}, local player {Where:?}, cubes {}", worlds::isActive(FlatWorld), cubes().len()));
            });
        }
        let Joined = net::mode() == NetMode::Client || (net::mode() == NetMode::Standalone && Map != "MainMenu");
        if Joined && autoTest() {
            let Asker = Announce.clone();
            science::engine::runLater(Duration::from_secs(30), move || {
                science::info("debug plate test: going to the plate");
                if net::mode() == NetMode::Client {
                    buildPlate();
                }
                Asker.toServer(b"go");
            });
            science::engine::runLater(Duration::from_secs(36), cameraTour);
        }
    });
    Ok(())
}
