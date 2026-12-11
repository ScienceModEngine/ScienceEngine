use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use science::engine::{Object, runLater, runOnGameThread};
use science::entities::{Entity, IgnorePlayers, Passive};
use science::npcs::{self, Npc};
use science::player::{self, Player};
use science::render::{Material, Texture};
use science::skinned::{self, Animated};
use science::world::Transform;
use science::{Mod, net};

use crate::{PlateTop, at};

pub const CritterRow: &str = "science_debug_critter";
const BaseRow: &str = "Peccary";
const Model: &str = "models/critter.gltf";
const Fur: &str = "textures/critter.png";
const BaseMaterial: &str = "/Game/Models/Items/Food/M_AlienDough.M_AlienDough";
const ModelScale: f32 = 1.6;
const FleeRadius: f64 = 700.0;
const CalmRadius: f64 = 1000.0;
const FleeSpeed: f32 = 800.0;
const FleeAcceleration: f32 = 4000.0;
const WatchRadius: f64 = 1800.0;
const TurnRate: f64 = 540.0;
const WalkSpeed: f32 = 150.0;
const RunAbove: f64 = 40.0;
const Most: usize = 4;
const Spot: [f64; 3] = [700.0, -700.0, PlateTop + 80.0];
const KeepWithin: f64 = 4200.0;
const SteerEvery: Duration = Duration::from_millis(10);
const LookupEvery: Duration = Duration::from_millis(250);
const CutStages: [(f32, &str); 3] = [(0.15, "textures/critter_cut1.png"), (0.45, "textures/critter_cut2.png"), (0.75, "textures/critter_cut3.png")];
const AnimateEvery: Duration = Duration::from_millis(100);
const PanicFor: Duration = Duration::from_secs(4);
const Mirrored: [&str; 2] = ["CutDamage", "BloodAmount"];

struct Dressed {
    Critter: usize,
    Path: String,
    Look: Animated,
    Clip: &'static str,
    Shown: [f32; 2],
    Paint: Option<Object>,
    Stage: usize,
}

struct Lookup {
    Taken: Option<Instant>,
    Critters: Vec<Npc>,
    Players: Vec<Player>,
}

static Looks: Mutex<Vec<Dressed>> = Mutex::new(Vec::new());
static Fleeing: Mutex<Option<HashSet<usize>>> = Mutex::new(None);
static Steering: AtomicBool = AtomicBool::new(false);
static SteerQueued: AtomicBool = AtomicBool::new(false);
static Animating: AtomicBool = AtomicBool::new(false);
static AnimateQueued: AtomicBool = AtomicBool::new(false);
static Panicked: Mutex<Option<HashMap<usize, Instant>>> = Mutex::new(None);
static Prepared: Mutex<Option<HashSet<usize>>> = Mutex::new(None);
static Recent: Mutex<Lookup> = Mutex::new(Lookup { Taken: None, Critters: Vec::new(), Players: Vec::new() });
static Braking: Mutex<Option<HashMap<usize, (f32, f32)>>> = Mutex::new(None);

fn alive(Critter: usize, Path: &str) -> bool {
    Object::find(Path) == Some(Object(Critter))
}

fn bodyMaterial(Who: Npc) -> Option<Object> {
    Who.body()?.call("GetMaterial", |Arguments| {
        Arguments.set::<i32>("ElementIndex", 0);
    })?
    .getObject("ReturnValue")
}

fn furMaterial(Who: Npc) -> Option<Object> {
    let Game = bodyMaterial(Who).map(|Found| if Found.className().contains("Dynamic") { Found.getObject("Parent").unwrap_or(Found) } else { Found });
    let Base = Game.map(Material).or_else(|| Material::find(BaseMaterial))?;
    let Instance = Base.instance()?;
    Instance.texture("Texture", Texture::Mod(Fur)).vector("Color", science::ui::Color::White);
    Some(Instance.object())
}

fn mirror(Who: Npc, Look: Animated, Shown: [f32; 2]) -> [f32; 2] {
    let Some(Source) = bodyMaterial(Who) else { return Shown };
    let mut Now = Shown;
    for (Index, Name) in Mirrored.iter().enumerate() {
        let Value = Source
            .call("K2_GetScalarParameterValue", |Arguments| {
                Arguments.setName("ParameterName", Name);
            })
            .and_then(|mut Result| Result.get::<f32>("ReturnValue"))
            .unwrap_or(0.0);
        if (Value - Shown[Index]).abs() > 0.001 {
            science::info(&format!("debug plate critter: {Name} {Value:.3} copied onto the model"));
            Look.Mesh.call("SetScalarParameterValueOnMaterials", |Arguments| {
                Arguments.setName("ParameterName", Name);
                Arguments.set::<f32>("ParameterValue", Value);
            });
            Now[Index] = Value;
        }
    }
    Now
}

fn cutStage(Cut: f32) -> usize {
    CutStages.iter().filter(|(Above, _)| Cut >= *Above).count()
}

fn showCuts(Critter: usize, Cut: f32) {
    let Wanted = cutStage(Cut);
    let Found = Looks.lock().ok().and_then(|List| List.iter().find(|Found| Found.Critter == Critter).map(|Found| (Found.Paint, Found.Stage)));
    let Some((Some(Paint), Stage)) = Found else { return };
    if Wanted == Stage {
        return;
    }
    let Image = if Wanted == 0 { Fur } else { CutStages[Wanted - 1].1 };
    science::render::MaterialInstance(Paint).texture("Texture", Texture::Mod(Image));
    if let Ok(mut List) = Looks.lock()
        && let Some(Found) = List.iter_mut().find(|Found| Found.Critter == Critter)
    {
        Found.Stage = Wanted;
    }
}

fn halfHeight(Who: Npc) -> f64 {
    Who.object()
        .getObject("CapsuleComponent")
        .and_then(|Capsule| Capsule.call("GetScaledCapsuleHalfHeight", |_| {}))
        .and_then(|mut Result| Result.get::<f32>("ReturnValue"))
        .unwrap_or(40.0) as f64
}

fn dress(Who: Npc) {
    if net::mode() == net::NetMode::DedicatedServer {
        return;
    }
    let Path = Who.object().path();
    let Known = Looks.lock().map(|List| List.iter().any(|Found| Found.Critter == Who.object().0)).unwrap_or(true);
    if Known {
        return;
    }
    let Paint = furMaterial(Who);
    let Some(Look) = skinned::attach(Who.actor(), Model, Paint, Transform::at([0.0, 0.0, -halfHeight(Who)])) else {
        science::warn("debug plate: the critter model could not be built");
        return;
    };
    Look.setScale(ModelScale);
    Look.play("Idle", true, 1.0);
    if let Ok(mut List) = Looks.lock() {
        List.push(Dressed { Critter: Who.object().0, Path, Look, Clip: "Idle", Shown: [0.0; 2], Paint, Stage: 0 });
    }
    for Delay in [300, 2000] {
        runLater(Duration::from_millis(Delay), move || {
            if npcs::ofRow(CritterRow).contains(&Who) {
                science::bodies::hideSkin(Who.object(), true);
            }
        });
    }
    startAnimating();
}

fn nearestPlayer(Here: [f64; 3], Players: &[[f64; 3]]) -> Option<([f64; 3], f64)> {
    Players.iter().map(|Place| (*Place, ((Place[0] - Here[0]).powi(2) + (Place[1] - Here[1]).powi(2)).sqrt())).min_by(|A, B| A.1.total_cmp(&B.1))
}

fn animate() {
    let Work: Vec<(usize, String, Animated, &'static str, [f32; 2])> = Looks.lock().map(|List| List.iter().map(|Found| (Found.Critter, Found.Path.clone(), Found.Look, Found.Clip, Found.Shown)).collect()).unwrap_or_default();
    if Work.is_empty() {
        Animating.store(false, Ordering::Release);
        return;
    }
    let Players: Vec<[f64; 3]> = player::all().into_iter().map(Player::position).collect();
    for (Critter, Path, Look, Playing, Shown) in Work {
        if !alive(Critter, &Path) {
            if let Ok(mut List) = Looks.lock() {
                List.retain(|Found| Found.Critter != Critter);
            }
            continue;
        }
        let Body = Npc(Object(Critter));
        if Body.object().getBool("IsGibbed").unwrap_or(false) {
            Look.setHidden(true);
            continue;
        }
        let Now = mirror(Body, Look, Shown);
        showCuts(Critter, Now[0]);
        if Now != Shown
            && let Ok(mut List) = Looks.lock()
            && let Some(Found) = List.iter_mut().find(|Found| Found.Critter == Critter)
        {
            Found.Shown = Now;
        }
        if Body.isDead() {
            if Playing != "Death" {
                die(Critter);
            }
            continue;
        }
        let Velocity = Object(Critter).call("GetVelocity", |_| {}).and_then(|mut Result| Result.get::<[f64; 3]>("ReturnValue")).unwrap_or([0.0; 3]);
        let Speed = (Velocity[0] * Velocity[0] + Velocity[1] * Velocity[1]).sqrt();
        let Here = Object(Critter).call("K2_GetActorLocation", |_| {}).and_then(|mut Result| Result.get::<[f64; 3]>("ReturnValue")).unwrap_or([0.0; 3]);
        let Wanted = if Speed > RunAbove {
            "Run"
        } else if nearestPlayer(Here, &Players).is_some_and(|(_, Distance)| Distance < WatchRadius) {
            "Watch"
        } else {
            "Idle"
        };
        if Wanted != Playing {
            let Rate = if Wanted == "Run" { (Speed / 550.0).clamp(0.8, 2.2) as f32 } else { 1.0 };
            Look.play(Wanted, true, Rate);
            if let Ok(mut List) = Looks.lock()
                && let Some(Found) = List.iter_mut().find(|Found| Found.Critter == Critter)
            {
                Found.Clip = Wanted;
            }
        }
    }
}

fn lookOf(Critter: usize) -> Option<Animated> {
    Looks.lock().ok()?.iter().find(|Found| Found.Critter == Critter).map(|Found| Found.Look)
}

fn die(Critter: usize) {
    let Some(Look) = lookOf(Critter) else { return };
    Look.play("Death", false, 1.0);
    if let Ok(mut List) = Looks.lock()
        && let Some(Found) = List.iter_mut().find(|Found| Found.Critter == Critter)
    {
        Found.Clip = "Death";
    }
}

fn startAnimating() {
    if Animating.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        while Animating.load(Ordering::Acquire) {
            std::thread::sleep(AnimateEvery);
            if !AnimateQueued.swap(true, Ordering::AcqRel) {
                runOnGameThread(|| {
                    animate();
                    AnimateQueued.store(false, Ordering::Release);
                });
            }
        }
    });
}

fn awayFrom(Here: [f64; 3], Threat: [f64; 3]) -> [f64; 2] {
    let (Dx, Dy) = (Here[0] - Threat[0], Here[1] - Threat[1]);
    let Length = (Dx * Dx + Dy * Dy).sqrt().max(1.0);
    let mut Direction = [Dx / Length, Dy / Length];
    if crate::enabled() {
        let Center = crate::center();
        let (Rx, Ry) = (Here[0] - Center[0], Here[1] - Center[1]);
        let Out = (Rx * Rx + Ry * Ry).sqrt();
        if Out > KeepWithin * 0.85 {
            let Radial = [Rx / Out, Ry / Out];
            let Outward = Direction[0] * Radial[0] + Direction[1] * Radial[1];
            if Outward > 0.0 {
                Direction = [Direction[0] - Radial[0] * Outward, Direction[1] - Radial[1] * Outward];
                let Left = (Direction[0] * Direction[0] + Direction[1] * Direction[1]).sqrt();
                Direction = if Left < 0.2 { [-Radial[1], Radial[0]] } else { [Direction[0] / Left, Direction[1] / Left] };
            }
        }
    }
    Direction
}

fn prepare(Critter: Npc, Movement: Option<Object>) {
    let Fresh = Prepared.lock().map(|mut Known| Known.get_or_insert_with(HashSet::new).insert(Critter.object().0)).unwrap_or(false);
    if !Fresh {
        return;
    }
    Critter.object().setBool("bUseControllerRotationYaw", false);
    Critter.object().call("SetAnimRootMotionTranslationScale", |Arguments| {
        Arguments.set::<f32>("InAnimRootMotionTranslationScale", 0.0);
    });
    if let Some(Movement) = Movement {
        Movement.set::<[f64; 3]>("RotationRate", [0.0, TurnRate, 0.0]);
        science::info(&format!(
            "debug plate critter: rotation by the engine (orient {:?}, controller {:?}, pawn yaw {:?}, rate {:?})",
            Movement.getBool("bOrientRotationToMovement"),
            Movement.getBool("bUseControllerDesiredRotation"),
            Critter.object().getBool("bUseControllerRotationYaw"),
            Movement.get::<[f64; 3]>("RotationRate")
        ));
    }
}

fn face(Critter: Npc, Movement: Option<Object>, Running: bool, Watch: Option<[f64; 3]>) {
    if let Some(Movement) = Movement {
        Movement.setBool("bOrientRotationToMovement", Running);
        Movement.setBool("bUseControllerDesiredRotation", !Running && Watch.is_some());
    }
    let Some(Brain) = Critter.object().getObject("Controller") else { return };
    match (Running, Watch) {
        (false, Some(Point)) => {
            Brain.call("K2_SetFocalPoint", |Arguments| {
                Arguments.set::<[f64; 3]>("FP", Point);
            });
        }
        _ => {
            Brain.call("K2_ClearFocus", |_| {});
        }
    }
}

fn panicking(Critter: Npc) -> bool {
    Panicked.lock().ok().and_then(|Known| Known.as_ref().and_then(|Map| Map.get(&Critter.object().0).copied())).is_some_and(|Until| Instant::now() < Until)
}

fn panic(Critter: Npc) {
    if let Ok(mut Known) = Panicked.lock() {
        Known.get_or_insert_with(HashMap::new).insert(Critter.object().0, Instant::now() + PanicFor);
    }
}

fn lookup() -> (Vec<Npc>, Vec<Player>) {
    let Ok(mut Cache) = Recent.lock() else { return (Vec::new(), Vec::new()) };
    if Cache.Taken.is_none_or(|Taken| Taken.elapsed() >= LookupEvery) {
        Cache.Critters = npcs::ofRow(CritterRow);
        Cache.Players = player::all();
        Cache.Taken = Some(Instant::now());
    }
    (Cache.Critters.clone(), Cache.Players.clone())
}

fn setBraking(Critter: Npc, Movement: Object, Running: bool) {
    let Ok(mut Guard) = Braking.lock() else { return };
    let Saved = Guard.get_or_insert_with(HashMap::new);
    let Key = Critter.object().0;
    if Running {
        if !Saved.contains_key(&Key) {
            Saved.insert(Key, (Movement.get::<f32>("BrakingDecelerationWalking").unwrap_or(2048.0), Movement.get::<f32>("BrakingFrictionFactor").unwrap_or(2.0)));
        }
        Movement.set::<f32>("BrakingDecelerationWalking", 0.0);
        Movement.set::<f32>("BrakingFrictionFactor", 0.0);
    } else if let Some((Deceleration, Friction)) = Saved.remove(&Key) {
        Movement.set::<f32>("BrakingDecelerationWalking", Deceleration);
        Movement.set::<f32>("BrakingFrictionFactor", Friction);
    }
}

fn steer() {
    let (Critters, Everyone) = lookup();
    if Critters.is_empty() {
        if let Ok(mut Cache) = Recent.lock() {
            Cache.Taken = None;
        }
        Steering.store(false, Ordering::Release);
        return;
    }
    let Players: Vec<[f64; 3]> = Everyone.into_iter().map(Player::position).collect();
    let Ok(mut Guard) = Fleeing.lock() else { return };
    let Scared = Guard.get_or_insert_with(HashSet::new);
    for Critter in Critters {
        if !science::raw::isAlive(Critter.object()) {
            continue;
        }
        let Movement = Critter.object().getObject("CharacterMovement");
        if Critter.isDead() {
            if Scared.remove(&Critter.object().0)
                && let Some(Movement) = Movement
            {
                setBraking(Critter, Movement, false);
            }
            continue;
        }
        prepare(Critter, Movement);
        let Here = Critter.location();
        let Nearest = nearestPlayer(Here, &Players);
        let Key = Critter.object().0;
        let Afraid = panicking(Critter)
            || match Nearest {
                Some((_, Distance)) if Distance < FleeRadius => true,
                Some((_, Distance)) if Distance < CalmRadius => Scared.contains(&Key),
                _ => false,
            };
        let Some((Threat, Distance)) = Nearest else { continue };
        if !Afraid {
            if Scared.remove(&Key)
                && let Some(Movement) = Movement
            {
                Movement.set::<f32>("MaxWalkSpeed", WalkSpeed);
                setBraking(Critter, Movement, false);
                face(Critter, Some(Movement), false, (Distance < WatchRadius).then_some(Threat));
            } else if Distance < WatchRadius {
                face(Critter, Movement, false, Some(Threat));
            }
            continue;
        }
        if Scared.insert(Key)
            && let Some(Movement) = Movement
        {
            Movement.set::<f32>("MaxWalkSpeed", FleeSpeed);
            Movement.set::<f32>("MaxAcceleration", FleeAcceleration);
            setBraking(Critter, Movement, true);
            face(Critter, Some(Movement), true, None);
        }
        if let Some(Movement) = Movement {
            Movement.set::<f32>("MaxWalkSpeed", FleeSpeed);
        }
        let Direction = awayFrom(Here, Threat);
        Critter.object().call("AddMovementInput", |Arguments| {
            Arguments.set::<[f64; 3]>("WorldDirection", [Direction[0], Direction[1], 0.0]);
            Arguments.set::<f32>("ScaleValue", 1.0);
            Arguments.setBool("bForce", true);
        });
    }
}

fn startSteering() {
    if !net::isServer() || Steering.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        while Steering.load(Ordering::Acquire) {
            std::thread::sleep(SteerEvery);
            if !SteerQueued.swap(true, Ordering::AcqRel) {
                runOnGameThread(|| {
                    steer();
                    SteerQueued.store(false, Ordering::Release);
                });
            }
        }
    });
}

pub fn press(Presser: Player) {
    let Existing = npcs::ofRow(CritterRow);
    if Existing.len() >= Most {
        for Critter in Existing {
            Critter.actor().destroy();
        }
        crate::buttons::tell(Presser, "the critters are gone");
        return;
    }
    let Offset = Existing.len() as f64 * 140.0;
    match npcs::spawn(CritterRow, at([Spot[0] + Offset, Spot[1], Spot[2]])) {
        Some(_) => crate::buttons::tell(Presser, &format!("critter {} of {Most}: walk up to it and it runs away (press {} more time(s) to clear them)", Existing.len() + 1, Most - Existing.len())),
        None => science::warn("debug plate: the critter could not be spawned"),
    }
}

pub fn start(Science: &Mod) {
    Science.extendEvent("*:LocalPerformDeathSequence", |Event| {
        if let Some(Who) = Event.object()
            && lookOf(Who.0).is_some()
        {
            die(Who.0);
        }
    });
    Science.extendEvent("*:OnRep_IsGibbed", |Event| {
        if let Some(Who) = Event.object()
            && Who.getBool("IsGibbed").unwrap_or(false)
            && let Some(Look) = lookOf(Who.0)
        {
            Look.setHidden(true);
        }
    });
    let Made = Entity::new(CritterRow, BaseRow)
        .name("Debug Critter")
        .behaviour(Passive)
        .behaviour(IgnorePlayers)
        .health(60.0)
        .speed(WalkSpeed as f64, FleeSpeed as f64)
        .noLoot()
        .onDamage(|Who, _| {
            panic(Who);
            startSteering();
        })
        .onSpawn(|Who| {
            startSteering();
            runLater(Duration::from_millis(300), move || dress(Who));
        })
        .register();
    if !Made {
        science::warn("debug plate: the critter could not be registered");
    }
}
