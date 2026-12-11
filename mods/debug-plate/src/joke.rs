use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use science::engine::Object;
use science::entities::{Entity, Frozen, Passive};
use science::net::{self, NetMode};
use science::npcs::{self, Npc};
use science::player::{self, Player};
use science::world::{self, Actor, Transform};
use science::Mod;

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
static ZipQueued: AtomicBool = AtomicBool::new(false);

fn random() -> f64 {
    let mut Value = Seed.load(Ordering::Relaxed);
    Value ^= Value << 13;
    Value ^= Value >> 7;
    Value ^= Value << 17;
    Seed.store(Value, Ordering::Relaxed);
    (Value >> 11) as f64 / (1u64 << 53) as f64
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
            if !ZipQueued.swap(true, Ordering::AcqRel) {
                science::engine::runOnGameThread(|| {
                    zipStep();
                    ZipQueued.store(false, Ordering::Release);
                });
            }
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
        science::info("debug plate: Leyak ghosts stopped");
    });
}

fn isJoke(Event: &science::Event) -> bool {
    Event.object().map(|Found| Npc(Found).row() == JokeLeyak).unwrap_or(false)
}

pub fn toggle(Presser: Player) {
    let Existing = npcs::ofRow(JokeLeyak);
    if !Existing.is_empty() {
        Joking.store(false, Ordering::Release);
        for Leyak in Existing {
            Leyak.actor().destroy();
        }
        science::info("debug plate: the joke Leyak is gone");
        return;
    }
    if let Some(Target) = Presser.client() {
        crate::bringToPlate(Target);
    }
    let Here = Presser.position();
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

pub fn start(Science: &Mod) {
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
}
