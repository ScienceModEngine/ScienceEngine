use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::bodies::Pose;
use crate::engine::{Object, actorsOf};
use crate::net::{self, Channel, NetMode};
use crate::player::Player;
use crate::world::{self, Actor, Transform};

pub const HostClass: &str = "/Game/Blueprints/Environment/Switches/Button_Generic.Button_Generic_C";
const Lane: &str = "science.interact";
const MatchDistance: f64 = 5.0;
const PressGap: Duration = Duration::from_millis(400);
const WhiteMaterial: &str = "/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial";

type PressRun = Arc<dyn Fn(Player, Structure) + Send + Sync>;

#[derive(Clone)]
struct Kind {
    Key: String,
    Name: String,
    Model: Option<String>,
    Material: Option<String>,
    Scale: [f64; 3],
    Light: bool,
    Press: Option<PressRun>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Structure(pub Actor);

impl Structure {
    pub fn actor(self) -> Actor {
        self.0
    }

    pub fn key(self) -> Option<String> {
        keyOf(self.0)
    }

    pub fn location(self) -> [f64; 3] {
        self.0.location()
    }
}

struct Dressed {
    Actor: usize,
    Path: String,
    Key: String,
}

static Kinds: Mutex<Vec<Kind>> = Mutex::new(Vec::new());
static Known: Mutex<Vec<(String, [f64; 3])>> = Mutex::new(Vec::new());
static Shown: Mutex<Vec<Dressed>> = Mutex::new(Vec::new());
static Pressed: Mutex<Vec<(usize, Instant)>> = Mutex::new(Vec::new());
static Watching: AtomicBool = AtomicBool::new(false);
static Sender: OnceLock<Channel> = OnceLock::new();

pub struct StructureType(Kind);

pub fn define(Key: &str, Name: &str) -> StructureType {
    StructureType(Kind { Key: Key.to_string(), Name: Name.to_string(), Model: None, Material: None, Scale: [1.0; 3], Light: false, Press: None })
}

impl StructureType {
    pub fn model(mut self, Path: &str) -> Self {
        self.0.Model = Some(Path.to_string());
        self
    }

    pub fn material(mut self, Path: &str) -> Self {
        self.0.Material = Some(Path.to_string());
        self
    }

    pub fn scale(mut self, Scale: [f64; 3]) -> Self {
        self.0.Scale = Scale;
        self
    }

    pub fn light(mut self, On: bool) -> Self {
        self.0.Light = On;
        self
    }

    pub fn onPress(mut self, Run: impl Fn(Player, Structure) + Send + Sync + 'static) -> Self {
        self.0.Press = Some(Arc::new(Run));
        self
    }

    pub fn register(self) -> bool {
        if let Ok(mut List) = Kinds.lock() {
            List.retain(|Found| Found.Key != self.0.Key);
            List.push(self.0);
        }
        watch();
        true
    }
}

fn kind(Key: &str) -> Option<Kind> {
    Kinds.lock().ok()?.iter().find(|Found| Found.Key == Key).cloned()
}

fn distance(A: [f64; 3], B: [f64; 3]) -> f64 {
    ((A[0] - B[0]).powi(2) + (A[1] - B[1]).powi(2) + (A[2] - B[2]).powi(2)).sqrt()
}

fn alive(Found: &Dressed) -> bool {
    Object::find(&Found.Path) == Some(Object(Found.Actor))
}

pub fn keyOf(Target: Actor) -> Option<String> {
    let List = Shown.lock().ok()?;
    List.iter().find(|Found| Found.Actor == Target.object().0 && alive(Found)).map(|Found| Found.Key.clone())
}

pub fn placed(Key: &str) -> Vec<Structure> {
    let Ok(mut List) = Shown.lock() else { return Vec::new() };
    List.retain(alive);
    List.iter().filter(|Found| Found.Key == Key).map(|Found| Structure(Actor(Object(Found.Actor)))).collect()
}

fn meshOf(Path: &str) -> Option<Object> {
    if Path.starts_with('/') {
        return Object::load("/Script/Engine.StaticMesh", Path);
    }
    crate::models::get(Path).or_else(|| crate::models::load(Path, crate::models::ObjOptions::default(), Object::load("/Script/Engine.MaterialInterface", WhiteMaterial)))
}

fn dress(Target: Actor, Wanted: &Kind) {
    let Host = Target.object();
    Host.setText("ButtonName", &Wanted.Name);
    if let Some(Mesh) = Host.getObject("ButtonMesh") {
        if let Some(Model) = Wanted.Model.as_deref().and_then(meshOf) {
            world::setMeshObject(Mesh, Model);
            Mesh.call("K2_SetRelativeTransform", |Arguments| {
                if let Some(mut Place) = Arguments.value("NewTransform") {
                    Pose::Identity.scaled(Wanted.Scale).write(&mut Place);
                }
                Arguments.setBool("bSweep", false);
                Arguments.setBool("bTeleport", true);
            });
        }
        if let Some(Look) = Wanted.Material.as_deref().and_then(|Path| Object::load("/Script/Engine.MaterialInterface", Path)) {
            world::setMaterial(Mesh, 0, Look);
        }
    }
    if !Wanted.Light
        && let Some(Light) = Host.getObject("PointLight")
    {
        Light.call("SetVisibility", |Arguments| {
            Arguments.setBool("bNewVisibility", false);
            Arguments.setBool("bPropagateToChildren", false);
        });
    }
    if let Ok(mut List) = Shown.lock() {
        List.retain(|Found| Found.Actor != Host.0 && alive(Found));
        List.push(Dressed { Actor: Host.0, Path: Host.path(), Key: Wanted.Key.clone() });
    }
}

fn matchKnown(Target: Actor) -> Option<Kind> {
    let Here = Target.location();
    let Key = Known.lock().ok()?.iter().find(|(_, Spot)| distance(*Spot, Here) < MatchDistance).map(|(Key, _)| Key.clone())?;
    kind(&Key)
}

fn learn(Key: &str, Spot: [f64; 3]) {
    if let Ok(mut List) = Known.lock() {
        List.retain(|(_, Old)| distance(*Old, Spot) >= MatchDistance);
        List.push((Key.to_string(), Spot));
    }
    let Some(Wanted) = kind(Key) else { return };
    for Host in actorsOf(HostClass) {
        let Target = Actor(Host);
        if distance(Target.location(), Spot) < MatchDistance {
            dress(Target, &Wanted);
        }
    }
}

fn message(Key: &str, Spot: [f64; 3]) -> Vec<u8> {
    format!("{Key}\t{}\t{}\t{}", Spot[0], Spot[1], Spot[2]).into_bytes()
}

pub fn place(Key: &str, Place: Transform) -> Option<Structure> {
    if !net::isServer() {
        crate::warn("interact::place runs on the server");
        return None;
    }
    let Some(Wanted) = kind(Key) else {
        crate::warn(&format!("interact: {Key} is not a defined structure"));
        return None;
    };
    let Made = world::spawnWith(HostClass, Place, |Fresh| {
        Fresh.object().set::<bool>("ShouldSave", false);
        Fresh.object().set::<bool>("HasPointLight", Wanted.Light);
    })?;
    let Spot = Made.location();
    if let Ok(mut List) = Known.lock() {
        List.retain(|(_, Old)| distance(*Old, Spot) >= MatchDistance);
        List.push((Key.to_string(), Spot));
    }
    dress(Made, &Wanted);
    if let Some(Lane_) = Sender.get() {
        Lane_.toEveryone(&message(Key, Spot));
    }
    Some(Structure(Made))
}

pub fn remove(Target: Structure) -> bool {
    let Spot = Target.location();
    if let Ok(mut List) = Known.lock() {
        List.retain(|(_, Old)| distance(*Old, Spot) >= MatchDistance);
    }
    Target.0.destroy()
}

pub fn removeAll(Key: &str) -> usize {
    placed(Key).into_iter().filter(|Found| remove(*Found)).count()
}

pub fn press(Who: Player, Target: Structure) -> bool {
    let Some(Wanted) = Target.key().and_then(|Key| kind(&Key)) else { return false };
    let Address = Target.0.object().0;
    if let Ok(mut List) = Pressed.lock() {
        List.retain(|(_, When)| When.elapsed() < PressGap);
        if List.iter().any(|(Found, _)| *Found == Address) {
            return false;
        }
        List.push((Address, Instant::now()));
    }
    match Wanted.Press {
        Some(Run) => {
            Run(Who, Target);
            true
        }
        None => false,
    }
}

fn watch() {
    if Watching.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(Link) = crate::link() else { return };
    let Owner = crate::Mod { Handle: Link.Handle };
    let _ = Sender.set(Owner.channel(Lane));
    Owner.channel(Lane).onClient(|Data| {
        let Text = String::from_utf8_lossy(Data);
        let Parts: Vec<&str> = Text.split('\t').collect();
        if let [Key, X, Y, Z] = Parts[..]
            && let (Ok(X), Ok(Y), Ok(Z)) = (X.parse::<f64>(), Y.parse::<f64>(), Z.parse::<f64>())
        {
            learn(Key, [X, Y, Z]);
        }
    });
    Owner.onJoin(|Target| {
        let Entries: Vec<(String, [f64; 3])> = Known.lock().map(|List| List.clone()).unwrap_or_default();
        if let Some(Lane_) = Sender.get() {
            for (Key, Spot) in Entries {
                Lane_.toClient(Target, &message(&Key, Spot));
            }
        }
    });
    Owner.extendEvent("Button_Generic_C:ReceiveBeginPlay", |Event| {
        if net::mode() == NetMode::Client
            && let Some(Target) = Event.object().map(Actor)
            && let Some(Wanted) = matchKnown(Target)
        {
            dress(Target, &Wanted);
        }
    });
    Owner.overrideEvent("Button_Generic_C:InteractWith_A", |Event| {
        let Ours = Event.object().map(Actor).filter(|Target| keyOf(*Target).is_some());
        let Some(Target) = Ours else {
            Event.callOriginal();
            return;
        };
        if !net::isServer() {
            return;
        }
        match Event.param::<usize>("InteractingCharacter").filter(|Address| *Address != 0) {
            Some(Character) => {
                press(Player(Object(Character)), Structure(Target));
            }
            None => crate::warn("interact: a structure was used by nobody"),
        }
    });
}
