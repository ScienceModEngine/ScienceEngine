use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use crate::engine::Object;
use crate::player::Player;
use crate::{Event, link, net};

const SlotsChanged: &str = "Abiotic_InventoryComponent_C:UpdateInventorySlotCount";
const MostSlots: i32 = 42;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modifier {
    InventorySlots(i32),
    Speed(f32),
    Jump(f32),
    Gravity(f32),
}

const GravityLane: &str = "science.modifiers.gravity";
static GravitySender: OnceLock<crate::net::Channel> = OnceLock::new();
static Prepared: AtomicBool = AtomicBool::new(false);

pub fn prepare() {
    if Prepared.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(Link) = link() else { return };
    let Owner = crate::Mod { Handle: Link.Handle };
    let _ = GravitySender.set(Owner.channel(GravityLane));
    Owner.channel(GravityLane).onClient(|Data| {
        let Some(Bytes) = Data.get(..4).and_then(|Found| <[u8; 4]>::try_from(Found).ok()) else { return };
        let Scale = f32::from_le_bytes(Bytes);
        if let Some(Me) = crate::player::local() {
            setGravity(Me.object(), Scale);
        }
    });
}

fn setGravity(Character: Object, Scale: f32) {
    if let Some(Movement) = Character.getObject("CharacterMovement") {
        Movement.set::<f32>("GravityScale", Scale);
    }
}

fn product(Character: usize, pick: impl Fn(&Modifier) -> Option<f32>) -> f32 {
    Entries.lock().map(|List| List.iter().filter(|Item| Item.Character == Character).filter_map(|Item| pick(&Item.Change)).product()).unwrap_or(1.0)
}

fn applyMovement(Who: Player) {
    let Character = Who.object().0;
    let Speed = product(Character, |Change| if let Modifier::Speed(Value) = Change { Some(*Value) } else { None });
    let Jump = product(Character, |Change| if let Modifier::Jump(Value) = Change { Some(*Value) } else { None });
    let Gravity = product(Character, |Change| if let Modifier::Gravity(Value) = Change { Some(*Value) } else { None });
    Who.setSpeedMultiplier(Speed);
    Who.setJumpMultiplier(Jump);
    setGravity(Who.object(), Gravity);
    if let (Some(Lane), Some(Target)) = (GravitySender.get(), Who.client())
        && !Who.isLocal()
    {
        Lane.toClient(Target, &Gravity.to_le_bytes());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ModifierId(pub u64);

struct Entry {
    Id: u64,
    Character: usize,
    Path: String,
    Change: Modifier,
}

static Entries: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static Bases: Mutex<Option<HashMap<usize, i32>>> = Mutex::new(None);
static Serial: AtomicU64 = AtomicU64::new(1);
static Watching: AtomicBool = AtomicBool::new(false);

fn alive(Character: usize, Path: &str) -> bool {
    Object::find(Path) == Some(Object(Character))
}

fn inventoryOf(Character: Object) -> Option<Object> {
    Character.getObject("CharacterInventory")
}

fn extraSlots(Inventory: usize) -> i32 {
    let Ok(mut List) = Entries.lock() else { return 0 };
    List.retain(|Item| alive(Item.Character, &Item.Path));
    List.iter()
        .filter(|Item| inventoryOf(Object(Item.Character)).map(|Found| Found.0) == Some(Inventory))
        .filter_map(|Item| match Item.Change {
            Modifier::InventorySlots(Count) => Some(Count),
            _ => None,
        })
        .sum()
}

fn baseOf(Inventory: Object) -> i32 {
    let Known = Bases.lock().ok().and_then(|Map| Map.as_ref()?.get(&Inventory.0).copied());
    Known.unwrap_or_else(|| Inventory.get::<i32>("MaxSlots").unwrap_or(12))
}

fn watch() {
    if Watching.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(Link) = link() else { return };
    let Owner = crate::Mod { Handle: Link.Handle };
    Owner.overrideEvent(SlotsChanged, |Event: &mut Event| {
        if net::isServer()
            && let Some(Inventory) = Event.object()
            && let Some(Wanted) = Event.param::<i32>("NewMaxSlots")
        {
            if let Ok(mut Map) = Bases.lock() {
                Map.get_or_insert_with(HashMap::new).insert(Inventory.0, Wanted);
            }
            let Extra = extraSlots(Inventory.0);
            if Extra != 0 {
                Event.setParam::<i32>("NewMaxSlots", (Wanted + Extra).clamp(1, MostSlots.max(Wanted)));
            }
        }
        Event.callOriginal();
    });
}

fn apply(Who: Player) -> bool {
    applyMovement(Who);
    applySlots(Who)
}

fn applySlots(Who: Player) -> bool {
    let Some(Inventory) = inventoryOf(Who.object()) else { return false };
    let Base = baseOf(Inventory);
    let Feet = Who.position();
    let Yaw = Who.rotation()[1].to_radians();
    let Location = [Feet[0] + Yaw.cos() * 70.0, Feet[1] + Yaw.sin() * 70.0, Feet[2] - 60.0];
    Inventory
        .call("UpdateInventorySlotCount", |Arguments| {
            Arguments.set::<i32>("NewMaxSlots", Base);
            Arguments.setBool("FallOnSpawn", true);
            Arguments.set::<[f64; 3]>("OverrideLocation", Location);
        })
        .is_some()
}

pub fn add(Who: Player, Change: Modifier) -> Option<ModifierId> {
    if !net::isServer() {
        crate::warn("modifiers::add runs on the server");
        return None;
    }
    prepare();
    let Slots = matches!(Change, Modifier::InventorySlots(_));
    if Slots {
        watch();
        let Inventory = inventoryOf(Who.object())?;
        if let Ok(mut Map) = Bases.lock() {
            let Known = Map.get_or_insert_with(HashMap::new);
            if !Known.contains_key(&Inventory.0) {
                let Current = Inventory.get::<i32>("MaxSlots").unwrap_or(12) - extraSlots(Inventory.0);
                Known.insert(Inventory.0, Current);
            }
        }
    }
    let Id = Serial.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut List) = Entries.lock() {
        List.push(Entry { Id, Character: Who.object().0, Path: Who.object().path(), Change });
    }
    if Slots {
        applySlots(Who);
    } else {
        applyMovement(Who);
    }
    Some(ModifierId(Id))
}

pub fn remove(Who: Player, Id: ModifierId) -> bool {
    let Removed = Entries.lock().ok().and_then(|mut List| {
        let Index = List.iter().position(|Item| Item.Id == Id.0)?;
        Some(List.remove(Index).Change)
    });
    match Removed {
        Some(Modifier::InventorySlots(_)) => {
            applySlots(Who);
            true
        }
        Some(_) => {
            applyMovement(Who);
            true
        }
        None => false,
    }
}

pub fn removeAll(Who: Player) -> usize {
    let Character = Who.object().0;
    let Count = Entries
        .lock()
        .map(|mut List| {
            let Before = List.len();
            List.retain(|Item| Item.Character != Character);
            Before - List.len()
        })
        .unwrap_or(0);
    if Count > 0 {
        apply(Who);
    }
    Count
}

pub fn active(Who: Player) -> Vec<(ModifierId, Modifier)> {
    let Character = Who.object().0;
    Entries.lock().map(|List| List.iter().filter(|Item| Item.Character == Character).map(|Item| (ModifierId(Item.Id), Item.Change)).collect()).unwrap_or_default()
}

pub fn inventorySlots(Who: Player) -> i32 {
    inventoryOf(Who.object()).and_then(|Inventory| Inventory.get::<i32>("MaxSlots")).unwrap_or(0)
}
