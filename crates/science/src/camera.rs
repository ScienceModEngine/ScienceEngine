use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::engine::{Object, gameplayStatics, runLater, runOnGameThread, world};
use crate::net::{self, NetMode};
use crate::world::{self as place, Transform};

pub const CameraActorClass: &str = "/Script/Engine.CameraActor";
const Collapsed: u8 = 1;
const Step: Duration = Duration::from_millis(8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub Location: [f64; 3],
    pub Rotation: [f64; 3],
    pub Fov: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub At: f64,
    pub Shot: Shot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Hold {
    pub Movement: bool,
    pub Looking: bool,
    pub Hud: bool,
}

impl Hold {
    pub const Nothing: Hold = Hold { Movement: false, Looking: false, Hud: false };
    pub const Cutscene: Hold = Hold { Movement: true, Looking: true, Hud: true };
    pub const LookOnly: Hold = Hold { Movement: false, Looking: true, Hud: false };
}

impl Shot {
    pub fn new(Location: [f64; 3], Rotation: [f64; 3]) -> Shot {
        Shot { Location, Rotation, Fov: 90.0 }
    }

    pub fn fov(mut self, Degrees: f32) -> Shot {
        self.Fov = Degrees;
        self
    }

    pub fn looking(Location: [f64; 3], Target: [f64; 3]) -> Shot {
        Shot::new(Location, aim(Location, Target))
    }
}

struct Taken {
    Camera: usize,
    Path: String,
    Hold: Hold,
    HudWas: Option<u8>,
}

struct Track {
    Keys: Vec<Key>,
    Started: Instant,
    Looping: bool,
    Serial: u64,
    Done: Option<Box<dyn FnOnce() + Send>>,
}

static Control: Mutex<Option<Taken>> = Mutex::new(None);
static Playing: Mutex<Option<Track>> = Mutex::new(None);
static Driving: AtomicBool = AtomicBool::new(false);
static Serials: AtomicU64 = AtomicU64::new(1);

pub fn aim(From: [f64; 3], To: [f64; 3]) -> [f64; 3] {
    let Delta = [To[0] - From[0], To[1] - From[1], To[2] - From[2]];
    let Flat = (Delta[0] * Delta[0] + Delta[1] * Delta[1]).sqrt();
    [Delta[2].atan2(Flat).to_degrees(), Delta[1].atan2(Delta[0]).to_degrees(), 0.0]
}

pub fn controller() -> Option<Object> {
    let (Library, Context) = (gameplayStatics()?, world()?);
    Library
        .call("GetPlayerController", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.set::<i32>("PlayerIndex", 0);
        })?
        .getObject("ReturnValue")
}

pub fn manager() -> Option<Object> {
    controller()?.getObject("PlayerCameraManager")
}

fn vector(Target: Object, Function: &str) -> Option<[f64; 3]> {
    Target.call(Function, |_| {})?.get::<[f64; 3]>("ReturnValue")
}

pub fn current() -> Option<Shot> {
    let Manager = manager()?;
    let Fov = Manager.call("GetFOVAngle", |_| {}).and_then(|mut Result| Result.get::<f32>("ReturnValue")).unwrap_or(90.0);
    Some(Shot { Location: vector(Manager, "GetCameraLocation")?, Rotation: vector(Manager, "GetCameraRotation")?, Fov })
}

pub fn isControlled() -> bool {
    Control.lock().map(|Found| Found.is_some()).unwrap_or(false)
}

fn ignore(Controller: Object, Function: &str, On: bool) {
    Controller.call(Function, |Arguments| {
        Arguments.setBool(if Function == "SetIgnoreMoveInput" { "bNewMoveInput" } else { "bNewLookInput" }, On);
    });
}

fn hud(Controller: Object) -> Option<Object> {
    Controller.getObject("PlayerHUDRef")
}

fn visibility(Widget: Object) -> Option<u8> {
    Widget.call("GetVisibility", |_| {})?.get::<u8>("ReturnValue")
}

fn setVisibility(Widget: Object, Value: u8) {
    Widget.call("SetVisibility", |Arguments| {
        Arguments.set::<u8>("InVisibility", Value);
    });
}

fn applyShot(Camera: Object, Found: Shot) {
    Camera.call("K2_SetActorLocationAndRotation", |Arguments| {
        Arguments.set::<[f64; 3]>("NewLocation", Found.Location);
        Arguments.set::<[f64; 3]>("NewRotation", Found.Rotation);
        Arguments.setBool("bSweep", false);
        Arguments.setBool("bTeleport", true);
    });
    if let Some(Lens) = Camera.getObject("CameraComponent") {
        Lens.call("SetFieldOfView", |Arguments| {
            Arguments.set::<f32>("InFieldOfView", Found.Fov);
        });
    }
}

fn viewTarget(Controller: Object, Target: Object, Blend: f32) {
    Controller.call("SetViewTargetWithBlend", |Arguments| {
        Arguments.setObject("NewViewTarget", Target);
        Arguments.set::<f32>("BlendTime", Blend.max(0.0));
        Arguments.set::<u8>("BlendFunc", 3);
        Arguments.set::<f32>("BlendExp", 2.0);
        Arguments.setBool("bLockOutgoing", false);
    });
}

fn camera() -> Option<Object> {
    let (Address, Path) = Control.lock().ok()?.as_ref().map(|Found| (Found.Camera, Found.Path.clone()))?;
    if Object::find(&Path) == Some(Object(Address)) {
        return Some(Object(Address));
    }
    if let Ok(mut Found) = Control.lock() {
        *Found = None;
    }
    None
}

pub fn takeControl(Wanted: Hold, Blend: f32) -> bool {
    if net::mode() == NetMode::DedicatedServer {
        crate::warn("camera: the dedicated server has no camera; send the players a message and run this on their side");
        return false;
    }
    let Some(Controller) = controller() else { return false };
    if camera().is_some() {
        hold(Controller, Wanted);
        return true;
    }
    let Start = current().unwrap_or(Shot::new([0.0; 3], [0.0; 3]));
    let Some(Made) = place::spawn(CameraActorClass, Transform { Location: Start.Location, Rotation: Start.Rotation, Scale: [1.0; 3] }) else {
        crate::warn("camera: the camera could not be made");
        return false;
    };
    let Camera = Made.object();
    crate::render::keep(Camera, true);
    if let Some(Lens) = Camera.getObject("CameraComponent") {
        Lens.setBool("bConstrainAspectRatio", false);
    }
    applyShot(Camera, Start);
    if let Ok(mut Found) = Control.lock() {
        *Found = Some(Taken { Camera: Camera.0, Path: Camera.path(), Hold: Hold::Nothing, HudWas: None });
    }
    hold(Controller, Wanted);
    viewTarget(Controller, Camera, Blend);
    true
}

pub fn hold(Controller: Object, Wanted: Hold) {
    let Ok(mut Found) = Control.lock() else { return };
    let Some(State) = Found.as_mut() else { return };
    if Wanted.Movement != State.Hold.Movement {
        ignore(Controller, "SetIgnoreMoveInput", Wanted.Movement);
    }
    if Wanted.Looking != State.Hold.Looking {
        ignore(Controller, "SetIgnoreLookInput", Wanted.Looking);
    }
    if Wanted.Hud != State.Hold.Hud
        && let Some(Widget) = hud(Controller)
    {
        if Wanted.Hud {
            State.HudWas = visibility(Widget);
            setVisibility(Widget, Collapsed);
        } else {
            setVisibility(Widget, State.HudWas.take().unwrap_or(4));
        }
    }
    State.Hold = Wanted;
}

pub fn setHold(Wanted: Hold) {
    if let Some(Controller) = controller() {
        hold(Controller, Wanted);
    }
}

pub fn cut(Found: Shot) -> bool {
    stop();
    match camera() {
        Some(Camera) => {
            applyShot(Camera, Found);
            true
        }
        None => false,
    }
}

pub fn lookAt(Target: [f64; 3]) -> bool {
    let Here = current().unwrap_or(Shot::new([0.0; 3], [0.0; 3]));
    cut(Shot { Rotation: aim(Here.Location, Target), ..Here })
}

pub fn freeze(Wanted: Hold) -> bool {
    takeControl(Wanted, 0.0)
}

pub fn glide(To: Shot, Seconds: f64) -> bool {
    let Here = current().unwrap_or(To);
    play(&[Key { At: 0.0, Shot: Here }, Key { At: Seconds.max(0.01), Shot: To }], false, None::<fn()>)
}

pub fn play(Keys: &[Key], Looping: bool, Done: Option<impl FnOnce() + Send + 'static>) -> bool {
    if camera().is_none() || Keys.is_empty() {
        return false;
    }
    let mut Sorted = Keys.to_vec();
    Sorted.sort_by(|Left, Right| Left.At.total_cmp(&Right.At));
    let Serial = Serials.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut Found) = Playing.lock() {
        *Found = Some(Track { Keys: Sorted, Started: Instant::now(), Looping, Serial, Done: Done.map(|Run| Box::new(Run) as Box<dyn FnOnce() + Send>) });
    }
    if !Driving.swap(true, Ordering::AcqRel) {
        std::thread::spawn(|| {
            while Driving.load(Ordering::Acquire) {
                std::thread::sleep(Step);
                runOnGameThread(advance);
            }
        });
    }
    true
}

pub fn isPlaying() -> bool {
    Playing.lock().map(|Found| Found.is_some()).unwrap_or(false)
}

pub fn stop() {
    if let Ok(mut Found) = Playing.lock() {
        *Found = None;
    }
    Driving.store(false, Ordering::Release);
}

fn smooth(Value: f64) -> f64 {
    let Clamped = Value.clamp(0.0, 1.0);
    Clamped * Clamped * (3.0 - 2.0 * Clamped)
}

fn angle(From: f64, To: f64, Amount: f64) -> f64 {
    let mut Delta = (To - From) % 360.0;
    if Delta > 180.0 {
        Delta -= 360.0;
    }
    if Delta < -180.0 {
        Delta += 360.0;
    }
    From + Delta * Amount
}

fn spline(P0: f64, P1: f64, P2: f64, P3: f64, T: f64) -> f64 {
    let (T2, T3) = (T * T, T * T * T);
    0.5 * ((2.0 * P1) + (-P0 + P2) * T + (2.0 * P0 - 5.0 * P1 + 4.0 * P2 - P3) * T2 + (-P0 + 3.0 * P1 - 3.0 * P2 + P3) * T3)
}

pub fn sample(Keys: &[Key], Time: f64) -> Option<Shot> {
    let First = Keys.first()?;
    if Keys.len() == 1 || Time <= First.At {
        return Some(First.Shot);
    }
    let Last = Keys.last()?;
    if Time >= Last.At {
        return Some(Last.Shot);
    }
    let Index = Keys.windows(2).position(|Pair| Time >= Pair[0].At && Time <= Pair[1].At)?;
    let (A, B) = (Keys[Index], Keys[Index + 1]);
    let Before = if Index > 0 { Keys[Index - 1].Shot } else { A.Shot };
    let After = Keys.get(Index + 2).map(|Found| Found.Shot).unwrap_or(B.Shot);
    let Linear = (Time - A.At) / (B.At - A.At).max(1e-6);
    let Eased = if Keys.len() == 2 { smooth(Linear) } else { Linear };
    let Location = [0, 1, 2].map(|Axis| spline(Before.Location[Axis], A.Shot.Location[Axis], B.Shot.Location[Axis], After.Location[Axis], Eased));
    let Turn = smooth(Linear);
    let Rotation = [0, 1, 2].map(|Axis| angle(A.Shot.Rotation[Axis], B.Shot.Rotation[Axis], Turn));
    let Fov = A.Shot.Fov + (B.Shot.Fov - A.Shot.Fov) * Turn as f32;
    Some(Shot { Location, Rotation, Fov })
}

fn advance() {
    let Some(Camera) = camera() else {
        stop();
        return;
    };
    let (Pose, Finished) = {
        let Ok(mut Found) = Playing.lock() else { return };
        let Some(Current) = Found.as_mut() else {
            Driving.store(false, Ordering::Release);
            return;
        };
        let Length = Current.Keys.last().map(|Key| Key.At).unwrap_or(0.0);
        let mut Time = Current.Started.elapsed().as_secs_f64();
        if Current.Looping && Length > 0.0 {
            Time %= Length;
        }
        let Pose = sample(&Current.Keys, Time);
        let Finished = !Current.Looping && Time >= Length;
        (Pose, Finished.then(|| (Current.Serial, Current.Done.take())))
    };
    if let Some(Pose) = Pose {
        applyShot(Camera, Pose);
    }
    if let Some((Serial, Done)) = Finished {
        if let Ok(mut Found) = Playing.lock()
            && Found.as_ref().is_some_and(|Current| Current.Serial == Serial)
        {
            *Found = None;
            Driving.store(false, Ordering::Release);
        }
        if let Some(Run) = Done {
            Run();
        }
    }
}

pub fn release(Blend: f32) -> bool {
    stop();
    let (Some(Controller), Some(Camera)) = (controller(), camera()) else { return false };
    hold(Controller, Hold::Nothing);
    if let Ok(mut Found) = Control.lock() {
        *Found = None;
    }
    if let Some(Pawn) = Controller.getObject("Pawn") {
        viewTarget(Controller, Pawn, Blend);
    }
    let Path = Camera.path();
    runLater(Duration::from_secs_f32(Blend.max(0.0) + 0.5), move || {
        if Object::find(&Path) == Some(Camera) {
            crate::render::keep(Camera, false);
            place::Actor(Camera).destroy();
        }
    });
    true
}

pub fn fade(From: f32, To: f32, Seconds: f32, Color: [f32; 4], Hold: bool) -> bool {
    let Some(Manager) = manager() else { return false };
    Manager
        .call("StartCameraFade", |Arguments| {
            Arguments.set::<f32>("FromAlpha", From);
            Arguments.set::<f32>("ToAlpha", To);
            Arguments.set::<f32>("Duration", Seconds);
            Arguments.set::<[f32; 4]>("Color", Color);
            Arguments.setBool("bShouldFadeAudio", false);
            Arguments.setBool("bHoldWhenFinished", Hold);
        })
        .is_some()
}

pub fn clearFade() -> bool {
    manager().and_then(|Manager| Manager.call("StopCameraFade", |_| {})).is_some()
}
