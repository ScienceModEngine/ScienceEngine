use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::engine::{Object, runLater};
use crate::items::{self, Slot};
use crate::net;
use crate::player::{CharacterClass, Player};
use crate::world::{self, Actor, Transform};

const ControllerClass: &str = "/Script/AIModule.AIController";
const SteerEvery: Duration = Duration::from_millis(33);
const Arrived: f64 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Bot(pub Player);

struct Known {
    Name: String,
    Character: usize,
    Path: String,
    Brain: Option<Object>,
    Target: Option<[f64; 3]>,
}

static Bots: Mutex<Vec<Known>> = Mutex::new(Vec::new());
static Steering: AtomicBool = AtomicBool::new(false);
static SteerQueued: AtomicBool = AtomicBool::new(false);

fn steer() {
    let Work: Vec<(usize, [f64; 3])> = Bots.lock().map(|List| List.iter().filter(|Found| alive(Found)).filter_map(|Found| Some((Found.Character, Found.Target?))).collect()).unwrap_or_default();
    if Work.is_empty() {
        Steering.store(false, Ordering::Release);
        return;
    }
    for (Character, Target) in Work {
        let Body = Object(Character);
        let Here = Player(Body).position();
        let (Dx, Dy) = (Target[0] - Here[0], Target[1] - Here[1]);
        let Distance = (Dx * Dx + Dy * Dy).sqrt();
        if Distance < Arrived {
            if let Ok(mut List) = Bots.lock()
                && let Some(Found) = List.iter_mut().find(|Found| Found.Character == Character)
            {
                Found.Target = None;
            }
            continue;
        }
        Body.call("AddMovementInput", |Arguments| {
            Arguments.set::<[f64; 3]>("WorldDirection", [Dx / Distance, Dy / Distance, 0.0]);
            Arguments.set::<f32>("ScaleValue", 1.0);
            Arguments.setBool("bForce", true);
        });
        Body.call("K2_SetActorRotation", |Arguments| {
            Arguments.set::<[f64; 3]>("NewRotation", [0.0, Dy.atan2(Dx).to_degrees(), 0.0]);
            Arguments.setBool("bTeleportPhysics", false);
        });
    }
}

fn startSteering() {
    if Steering.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        while Steering.load(Ordering::Acquire) {
            std::thread::sleep(SteerEvery);
            if !SteerQueued.swap(true, Ordering::AcqRel) {
                crate::engine::runOnGameThread(|| {
                    steer();
                    SteerQueued.store(false, Ordering::Release);
                });
            }
        }
    });
}

fn setTarget(Character: usize, Target: Option<[f64; 3]>) {
    if let Ok(mut List) = Bots.lock()
        && let Some(Found) = List.iter_mut().find(|Found| Found.Character == Character)
    {
        Found.Target = Target;
    }
}

fn alive(Found: &Known) -> bool {
    Object::find(&Found.Path) == Some(Object(Found.Character))
}

pub fn spawn(Name: &str, Location: [f64; 3], Yaw: f64) -> Option<Bot> {
    if !net::isServer() {
        crate::warn("bots::spawn runs on the server");
        return None;
    }
    let Body = world::spawn(CharacterClass, Transform::at(Location).rotated(0.0, Yaw, 0.0))?;
    let Brain = world::spawn(ControllerClass, Transform::at(Location));
    if let Some(Brain) = Brain {
        Brain.object().call("Possess", |Arguments| {
            Arguments.setObject("InPawn", Body.object());
        });
    }
    if let Ok(mut List) = Bots.lock() {
        List.retain(alive);
        List.push(Known { Name: Name.to_string(), Character: Body.object().0, Path: Body.object().path(), Brain: Brain.map(|Found| Found.object()), Target: None });
    }
    crate::info(&format!("bots: {Name} joined at {Location:?}"));
    Some(Bot(Player(Body.object())))
}

pub fn all() -> Vec<Bot> {
    let Ok(mut List) = Bots.lock() else { return Vec::new() };
    List.retain(alive);
    List.iter().map(|Found| Bot(Player(Object(Found.Character)))).collect()
}

pub fn named(Name: &str) -> Option<Bot> {
    let Ok(mut List) = Bots.lock() else { return None };
    List.retain(alive);
    List.iter().find(|Found| Found.Name.eq_ignore_ascii_case(Name)).map(|Found| Bot(Player(Object(Found.Character))))
}

pub fn isBot(Who: Player) -> bool {
    Bots.lock().map(|List| List.iter().any(|Found| Found.Character == Who.object().0 && alive(Found))).unwrap_or(false)
}

impl Bot {
    pub fn player(self) -> Player {
        self.0
    }

    pub fn actor(self) -> Actor {
        Actor(self.0.object())
    }

    pub fn name(self) -> String {
        Bots.lock().ok().and_then(|List| List.iter().find(|Found| Found.Character == self.0.object().0).map(|Found| Found.Name.clone())).unwrap_or_default()
    }

    fn brain(self) -> Option<Object> {
        Bots.lock().ok().and_then(|List| List.iter().find(|Found| Found.Character == self.0.object().0).and_then(|Found| Found.Brain))
    }

    pub fn equip(self, Item: &str) -> bool {
        let Some(Wanted) = items::slotOf(Item) else {
            crate::warn(&format!("bots: {Item} is not something to wear"));
            return false;
        };
        let Wanted = if Wanted == Slot::Trinket && self.0.equipped(Slot::Trinket).is_some() { Slot::Trinket2 } else { Wanted };
        if self.0.equipped(Wanted).is_some_and(|Row| Row.eq_ignore_ascii_case(Item)) {
            return true;
        }
        if self.0.give(Item, 1) > 0 {
            return false;
        }
        if self.0.equipped(Wanted).is_some_and(|Row| Row.eq_ignore_ascii_case(Item)) {
            return true;
        }
        let (Some(Bag), Some(Gear)) = (self.0.inventory("CharacterInventory"), self.0.inventory("CharacterEquipSlotInventory")) else { return false };
        let Index = Bag.list("CurrentInventory").and_then(|List| (0..List.len()).find(|At| List.element(*At).and_then(|Slot| Slot.rowName("ItemDataTable")).is_some_and(|Row| Row.eq_ignore_ascii_case(Item))));
        let Some(Index) = Index else { return false };
        self.0
            .object()
            .call("Request_TrySwapItems", |Arguments| {
                Arguments.setObject("Inventory1", Bag);
                Arguments.set::<i32>("SlotIndex1", Index as i32);
                Arguments.setObject("Inventory2", Gear);
                Arguments.set::<i32>("SlotIndex2", Wanted.index() as i32);
            })
            .is_some()
    }

    pub fn wear(self, Items: &[&str]) -> usize {
        Items.iter().filter(|Item| self.equip(Item)).count()
    }

    pub fn hold(self, Item: &str) -> bool {
        if self.0.count(Item) == 0 && self.0.give(Item, 1) > 0 {
            return false;
        }
        let Holder = self.0;
        let Item = Item.to_string();
        runLater(Duration::from_millis(200), move || {
            Holder.hold(&Item);
        });
        true
    }

    pub fn moveTo(self, Location: [f64; 3]) -> bool {
        let Here = self.0.position();
        if crate::nav::available(Here) && crate::nav::available(Location)
            && let Some(Brain) = self.brain()
        {
            setTarget(self.0.object().0, None);
            return Brain
                .call("MoveToLocation", |Arguments| {
                    Arguments.set::<[f64; 3]>("Dest", Location);
                    Arguments.set::<f32>("AcceptanceRadius", 30.0);
                    Arguments.setBool("bStopOnOverlap", true);
                    Arguments.setBool("bUsePathfinding", true);
                    Arguments.setBool("bProjectDestinationToNavigation", true);
                    Arguments.setBool("bCanStrafe", true);
                    Arguments.setBool("bAllowPartialPath", true);
                })
                .is_some();
        }
        setTarget(self.0.object().0, Some(Location));
        startSteering();
        true
    }

    pub fn walking(self) -> bool {
        Bots.lock().map(|List| List.iter().any(|Found| Found.Character == self.0.object().0 && Found.Target.is_some())).unwrap_or(false)
    }

    pub fn stop(self) -> bool {
        setTarget(self.0.object().0, None);
        if crate::nav::available(self.0.position())
            && let Some(Brain) = self.brain()
        {
            Brain.call("StopMovement", |_| {});
        }
        true
    }

    pub fn lookAt(self, Location: [f64; 3]) -> bool {
        let Here = self.0.position();
        let Yaw = (Location[1] - Here[1]).atan2(Location[0] - Here[0]).to_degrees();
        let Turned = self
            .0
            .object()
            .call("K2_SetActorRotation", |Arguments| {
                Arguments.set::<[f64; 3]>("NewRotation", [0.0, Yaw, 0.0]);
                Arguments.setBool("bTeleportPhysics", true);
            })
            .is_some();
        if let Some(Brain) = self.brain() {
            Brain.call("SetControlRotation", |Arguments| {
                Arguments.set::<[f64; 3]>("NewRotation", [0.0, Yaw, 0.0]);
            });
        }
        Turned
    }

    pub fn remove(self) -> bool {
        let Brain = self.brain();
        if let Ok(mut List) = Bots.lock() {
            List.retain(|Found| Found.Character != self.0.object().0 && alive(Found));
        }
        if let Some(Brain) = Brain {
            Actor(Brain).destroy();
        }
        Actor(self.0.object()).destroy()
    }
}
