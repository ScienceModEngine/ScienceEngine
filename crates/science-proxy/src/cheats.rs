use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use science::engine::Object;
use science::net::{self, NetMode};
use science::player;
use science_log::{CoreSource, Level, write};

const Channel: &str = "movement";
const Walking: u8 = 0;
const Flying: u8 = 1;
const Ghost: u8 = 2;
const MoveFalling: u8 = 3;
const MoveFlying: u8 = 5;
const FlySpeed: f32 = 1200.0;
const KeySpace: i32 = 0x20;
const KeyControl: i32 = 0x11;
const KeyForward: i32 = 0x57;
const KeyBack: i32 = 0x53;
const Frame: Duration = Duration::from_millis(16);

const Channels: u8 = 32;
const Overlap: u8 = 1;
const Block: u8 = 2;

static Mode: AtomicU8 = AtomicU8::new(Walking);
static Before: AtomicU8 = AtomicU8::new(Walking);
static Saved: Mutex<Vec<(usize, Vec<u8>)>> = Mutex::new(Vec::new());
static Ticking: AtomicBool = AtomicBool::new(false);

#[link(name = "user32")]
unsafe extern "system" {
    fn GetAsyncKeyState(Key: i32) -> i16;
    fn GetForegroundWindow() -> usize;
}

fn say(Text: &str) {
    write(crate::console::ConsoleSource, Level::Info, Text);
}

fn modeName(Value: u8) -> &'static str {
    match Value {
        Flying => "fly",
        Ghost => "noclip",
        _ => "walk",
    }
}

fn apply(Character: Object, Value: u8) -> bool {
    let Some(Movement) = Character.getObject("CharacterMovement") else { return false };
    let Moving = Value != Walking;
    Movement.setBool("bCheatFlying", Moving);
    if Moving {
        Movement.set::<f32>("MaxFlySpeed", FlySpeed);
    }
    Movement.call("SetMovementMode", |Arguments| {
        Arguments.set::<u8>("NewMovementMode", if Moving { MoveFlying } else { MoveFalling });
        Arguments.set::<u8>("NewCustomMode", 0);
    });
    Character.call("SetActorEnableCollision", |Arguments| {
        Arguments.setBool("bNewActorEnableCollision", true);
    });
    passThrough(Character, Value == Ghost);
    true
}

fn passThrough(Character: Object, On: bool) {
    let Some(Capsule) = Character.getObject("CapsuleComponent") else { return };
    let Ok(mut List) = Saved.lock() else { return };
    let Known = List.iter().position(|(Address, _)| *Address == Capsule.0);
    if On {
        if Known.is_none() {
            let Responses: Vec<u8> = (0..Channels)
                .map(|Lane| {
                    Capsule
                        .call("GetCollisionResponseToChannel", |Arguments| {
                            Arguments.set::<u8>("Channel", Lane);
                        })
                        .and_then(|mut Result| Result.get::<u8>("ReturnValue"))
                        .unwrap_or(Block)
                })
                .collect();
            List.push((Capsule.0, Responses));
        }
        Capsule.call("SetCollisionResponseToAllChannels", |Arguments| {
            Arguments.set::<u8>("NewResponse", Overlap);
        });
    } else if let Some(Index) = Known {
        let (_, Responses) = List.remove(Index);
        for (Lane, Response) in Responses.into_iter().enumerate() {
            Capsule.call("SetCollisionResponseToChannel", |Arguments| {
                Arguments.set::<u8>("Channel", Lane as u8);
                Arguments.set::<u8>("NewResponse", Response);
            });
        }
    }
}

fn held(Key: i32) -> bool {
    (unsafe { GetAsyncKeyState(Key) } as u16 & 0x8000) != 0
}

fn focused() -> bool {
    let Window = science_key::findGameWindow();
    Window != 0 && unsafe { GetForegroundWindow() } == Window && !crate::ui::isOpen()
}

fn steer() {
    if Mode.load(Ordering::Acquire) == Walking || !focused() {
        return;
    }
    let Some(Me) = player::local() else { return };
    let Pawn = Me.object();
    let Pitch = Pawn
        .getObject("Controller")
        .and_then(|Brain| Brain.get::<[f64; 3]>("ControlRotation"))
        .map(|Rotation| {
            let Raw = Rotation[0];
            if Raw > 180.0 { Raw - 360.0 } else { Raw }
        })
        .unwrap_or(0.0);
    let Forward = (held(KeyForward) as i32 - held(KeyBack) as i32) as f64;
    let Lift = (held(KeySpace) as i32 - held(KeyControl) as i32) as f64 + Forward * Pitch.to_radians().sin();
    if Lift.abs() > 0.01 {
        Pawn.call("AddMovementInput", |Arguments| {
            Arguments.set::<[f64; 3]>("WorldDirection", [0.0, 0.0, 1.0]);
            Arguments.set::<f32>("ScaleValue", Lift.clamp(-1.0, 1.0) as f32);
            Arguments.setBool("bForce", true);
        });
    }
}

fn startSteering() {
    if Ticking.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        while Mode.load(Ordering::Acquire) != Walking {
            std::thread::sleep(Frame);
            science_engine::runOnGameThread(steer);
        }
        Ticking.store(false, Ordering::Release);
    });
}

fn setLocal(Value: u8) -> bool {
    let Some(Me) = player::local() else {
        say("fly and noclip need a character in a world");
        return false;
    };
    if !apply(Me.object(), Value) {
        return false;
    }
    let Previous = Mode.swap(Value, Ordering::AcqRel);
    if Value != Walking {
        startSteering();
    }
    let Line = match (Previous, Value) {
        (_, Walking) => "back to walking".to_string(),
        (Ghost, Flying) => "noclip off, still flying (fly to land)".to_string(),
        _ => format!("{} on (Space up, Ctrl down; run it again to stop)", modeName(Value)),
    };
    say(&Line);
    true
}

pub fn command(Wanted: &str) {
    let Current = Mode.load(Ordering::Acquire);
    let Next = if Wanted == "noclip" {
        if Current == Ghost {
            Before.load(Ordering::Acquire)
        } else {
            Before.store(Current, Ordering::Release);
            Ghost
        }
    } else if Current == Walking {
        Flying
    } else {
        Walking
    };
    if net::mode() == NetMode::Client {
        science_server::send(CoreSource, Channel, science_server::ToServer, &[Next]);
    }
    setLocal(Next);
}

fn allowed(Client: u64) -> bool {
    crate::admin::isOp(Client) || crate::settings::enabled("DebugCommands")
}

pub fn start() {
    science_server::listen(
        CoreSource,
        Channel,
        science_server::SideServer,
        Arc::new(|Client, Data| {
            let Value = Data.first().copied().unwrap_or(Walking).min(Ghost);
            if !allowed(Client) {
                science_server::send(CoreSource, Channel, Client, &[255]);
                write(CoreSource, Level::Warn, &format!("{} asked for {} but is not an operator", science_server::clientName(Client), modeName(Value)));
                return;
            }
            let Controller = science_server::clientController(Client);
            let Character = (Controller != 0).then(|| Object(Controller)).and_then(|Brain| Brain.getObject("Pawn"));
            let Done = Character.map(|Pawn| apply(Pawn, Value)).unwrap_or(false);
            write(CoreSource, Level::Info, &format!("{} switched to {} ({Done})", science_server::clientName(Client), modeName(Value)));
        }),
    );
    science_server::listen(
        CoreSource,
        Channel,
        science_server::SideClient,
        Arc::new(|_, Data| {
            if Data.first() == Some(&255) {
                science_engine::runOnGameThread(|| {
                    setLocal(Walking);
                    say("only operators can fly or noclip on this server");
                });
            }
        }),
    );
}
