use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use science::engine::actorsOf;
use science::items::{self, Slot};
use science::modifiers::{self, Modifier, ModifierId};
use science::player::{self, Player};
use science::{Mod, net};

use crate::{PlateTop, at};

pub const DebugHelmet: &str = "science_debug_helmet";
const HelmetModel: &str = "models/helmet.obj";
const HelmetIcon: &str = "icons/debug_helmet.png";
const WhiteMaterial: &str = "/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial";
const ExtraSlots: i32 = 12;
const Spacing: f64 = 130.0;
const DebugLine: f64 = 300.0;
const GameLine: f64 = 430.0;

struct Piece {
    Row: &'static str,
    Base: &'static str,
    Slot: Slot,
    Name: &'static str,
    Detail: &'static str,
}

const Pieces: [Piece; 10] = [
    Piece { Row: DebugHelmet, Base: "armor_helmet_military", Slot: Slot::Head, Name: "Debug Helmet", Detail: "A plain cube over your head. Press F while wearing it for 12 more inventory slots, and F again to put them back. Taking it off also puts them back." },
    Piece { Row: "science_debug_vest", Base: "armor_chest_security", Slot: Slot::Torso, Name: "Debug Vest", Detail: "A torso piece defined by the debug plate." },
    Piece { Row: "science_debug_sleeves", Base: "armor_arms_labs", Slot: Slot::Arms, Name: "Debug Sleeves", Detail: "An arms piece defined by the debug plate." },
    Piece { Row: "science_debug_pants", Base: "armor_legs_security", Slot: Slot::Legs, Name: "Debug Pants", Detail: "A legs piece defined by the debug plate." },
    Piece { Row: "science_debug_suit", Base: "suit_hazmat", Slot: Slot::Suit, Name: "Debug Suit", Detail: "A suit defined by the debug plate." },
    Piece { Row: "science_debug_backpack", Base: "backpack_small", Slot: Slot::Backpack, Name: "Debug Backpack", Detail: "A backpack with 24 slots, defined by the debug plate." },
    Piece { Row: "science_debug_headlamp", Base: "headlamp_default", Slot: Slot::Headlamp, Name: "Debug Headlamp", Detail: "A headlamp defined by the debug plate." },
    Piece { Row: "science_debug_trinket", Base: "trinket_geigercounter", Slot: Slot::Trinket, Name: "Debug Trinket", Detail: "A trinket defined by the debug plate." },
    Piece { Row: "science_debug_charm", Base: "trinket_geigercounter", Slot: Slot::Trinket2, Name: "Debug Charm", Detail: "A second trinket, to fill both trinket slots." },
    Piece { Row: "science_debug_watch", Base: "watch_hauling", Slot: Slot::Wristwatch, Name: "Debug Watch", Detail: "A wristwatch defined by the debug plate." },
];

static Expanded: Mutex<Option<HashMap<Player, ModifierId>>> = Mutex::new(None);

fn isOurs(Row: &str) -> bool {
    Pieces.iter().any(|Found| Found.Row.eq_ignore_ascii_case(Row) || Found.Base.eq_ignore_ascii_case(Row))
}

pub const CharmIdea: &str = "recipe_science_debug_charm";

pub fn defineIdea() {
    use science::recipes::{self, Category, Recipe, Research};
    let Wanted = Recipe::new(CharmIdea, "science_debug_charm")
        .needs("scrap_metal", 2)
        .needs("ducttape", 1)
        .needs("knife", 1)
        .idea(Research::Medium)
        .tryItems(&["bandage", "weapon_pipe", "headlamp_default"])
        .unlockOnPickup(false)
        .category(Category::Gear);
    if !recipes::add(&Wanted) {
        science::warn("debug plate: the Debug Charm idea could not be added");
    }
}

pub fn giveIdea(Presser: Player) {
    let Given = Presser.giveIdea(CharmIdea);
    science::info(&format!("debug plate: gave {} the Debug Charm idea: unlocked {Given}, needs inventing {}", Presser.name(), Presser.hasIdea(CharmIdea)));
}

pub fn define() {
    let mut Missing = Vec::new();
    for Found in &Pieces {
        let Made = items::define(Found.Row, Found.Base)
            .map(|Item| {
                let Item = Item.name(Found.Name).description(Found.Detail).slot(Found.Slot);
                if Found.Row == DebugHelmet {
                    let White = science::engine::Object::load("/Script/Engine.MaterialInterface", WhiteMaterial);
                    let Item = Item.iconImage(HelmetIcon);
                    match science::models::load(HelmetModel, science::models::ObjOptions::default(), White) {
                        Some(Mesh) => Item.meshObject(Mesh).register(),
                        None => Item.register(),
                    }
                } else if Found.Slot == Slot::Backpack {
                    Item.equipment(|Data| {
                        Data.set::<i32>("ContainerCapacity", 24);
                    })
                    .register()
                } else {
                    Item.register()
                }
            })
            .unwrap_or(false);
        if !Made {
            Missing.push(Found.Name);
        }
    }
    if !Missing.is_empty() {
        science::warn(&format!("debug plate: gear not defined: {}", Missing.join(", ")));
    }
}

pub fn layOut(Presser: Player) {
    if !net::isServer() {
        return;
    }
    for Existing in actorsOf(items::ItemActorClass) {
        let Row = Existing.value("ItemDataRow").and_then(|Handle| Handle.getName("RowName"));
        if Row.is_some_and(|Row| isOurs(&Row)) && science::world::Actor(Existing).distanceTo(crate::center()) < 8000.0 {
            science::world::Actor(Existing).destroy();
        }
    }
    let Count = Pieces.len() as f64;
    let mut Placed = 0;
    for (Index, Found) in Pieces.iter().enumerate() {
        let X = (Index as f64 - (Count - 1.0) / 2.0) * Spacing;
        if items::spawn(Found.Row, at([X, DebugLine, PlateTop + 40.0]), 1).is_some() {
            Placed += 1;
        }
        let Repeated = Pieces[..Index].iter().any(|Earlier| Earlier.Base == Found.Base);
        if !Repeated && items::spawn(Found.Base, at([X, GameLine, PlateTop + 40.0]), 1).is_some() {
            Placed += 1;
        }
    }
    science::info(&format!("debug plate: {Placed} gear piece(s) laid out for {}", Presser.name()));
}

fn expandedFor(Who: Player) -> Option<ModifierId> {
    Expanded.lock().ok().and_then(|Map| Map.as_ref()?.get(&Who).copied())
}

fn shrink(Who: Player) -> bool {
    let Taken = Expanded.lock().ok().and_then(|mut Map| Map.as_mut()?.remove(&Who));
    Taken.is_some_and(|Id| modifiers::remove(Who, Id))
}

fn toggleFor(Who: Player) -> String {
    if !Who.isWearing(DebugHelmet) {
        return "put on the Debug Helmet first".to_string();
    }
    if expandedFor(Who).is_some() {
        shrink(Who);
        return format!("inventory back to normal ({} slots)", modifiers::inventorySlots(Who));
    }
    match modifiers::add(Who, Modifier::InventorySlots(ExtraSlots)) {
        Some(Id) => {
            if let Ok(mut Map) = Expanded.lock() {
                Map.get_or_insert_with(HashMap::new).insert(Who, Id);
            }
            format!("inventory +{ExtraSlots} slots ({} slots)", modifiers::inventorySlots(Who))
        }
        None => "the inventory could not be changed".to_string(),
    }
}

pub fn savePreview(Who: Player, File: &str) {
    let Some(Capture) = Who.object().getObject("CharacterPane_RenderTarget") else { return };
    let Some(Target) = Capture.getObject("TextureTarget") else { return };
    Capture.call("CaptureScene", |_| {});
    let Folder = std::env::current_exe().ok().and_then(|Exe| Some(Exe.parent()?.join("SCIENCE"))).map(|Found| Found.to_string_lossy().into_owned()).unwrap_or_default();
    let (Some(Library), Some(World)) = (science::engine::Object::find("/Script/Engine.Default__KismetRenderingLibrary"), science::engine::world()) else { return };
    let Saved = Library.call("ExportRenderTarget", |Arguments| {
        Arguments.setObject("WorldContextObject", World);
        Arguments.setObject("TextureRenderTarget", Target);
        Arguments.setString("FilePath", &Folder);
        Arguments.setString("FileName", File);
    });
    science::info(&format!("debug plate: saved the inventory preview to {Folder} ({}), wearing {:?}", Saved.is_some(), Who.equipped(Slot::Head)));
}

pub fn equipTest() {
    let Rows = ["armor_helmet_military", DebugHelmet];
    for (Step, Row) in Rows.into_iter().enumerate() {
        science::engine::runLater(Duration::from_secs(Step as u64 * 7), move || {
            let Some(Me) = player::local() else { return };
            let (Some(Bag), Some(Gear)) = (Me.inventory("CharacterInventory"), Me.inventory("CharacterEquipSlotInventory")) else { return };
            let Index = Bag.list("CurrentInventory").and_then(|List| (0..List.len()).find(|At| List.element(*At).and_then(|Slot| Slot.rowName("ItemDataTable")).is_some_and(|Name| Name.eq_ignore_ascii_case(Row))));
            let Some(Index) = Index else {
                science::warn(&format!("debug plate test: {Row} is not in the backpack"));
                return;
            };
            let Sent = Me.object().call("Request_TrySwapItems", |Arguments| {
                Arguments.setObject("Inventory1", Bag);
                Arguments.set::<i32>("SlotIndex1", Index as i32);
                Arguments.setObject("Inventory2", Gear);
                Arguments.set::<i32>("SlotIndex2", Slot::Head.index() as i32);
            });
            science::info(&format!("debug plate test: asked to put {Row} (backpack slot {Index}) on the head: sent {}", Sent.is_some()));
            for Wait in [1u64, 3, 5] {
                science::engine::runLater(Duration::from_secs(Wait), move || {
                    science::info(&format!("debug plate test: {Wait} s after asking for {Row}, the head holds {:?}", Me.equipped(Slot::Head)));
                });
            }
        });
    }
}

pub fn wearTest(Who: Player) {
    Who.give("armor_helmet_military", 1);
    let Left = Who.give(DebugHelmet, 1);
    science::engine::runLater(Duration::from_secs(2), move || {
        science::info(&format!("debug plate test: gave the Debug Helmet ({Left} left over); wearing {:?}", Who.equipment()));
    });
}

pub fn selfTest(Who: Player) {
    let Before = modifiers::inventorySlots(Who);
    let Added = modifiers::add(Who, Modifier::InventorySlots(ExtraSlots));
    science::engine::runLater(Duration::from_secs(1), move || {
        let During = modifiers::inventorySlots(Who);
        let Removed = Added.is_some_and(|Id| modifiers::remove(Who, Id));
        science::engine::runLater(Duration::from_secs(1), move || {
            science::info(&format!(
                "debug plate test: inventory slots {Before} -> {During} with +{ExtraSlots}, removed {Removed} -> {}; wearing {:?}",
                modifiers::inventorySlots(Who),
                Who.equipment()
            ));
        });
    });
}

pub fn start(Science: &Mod) {
    items::useModel(DebugHelmet, HelmetModel);
    items::useIcon(DebugHelmet, HelmetIcon);
    items::useWornModel(DebugHelmet, items::WornModel { Model: HelmetModel.to_string(), Bone: "head".to_string(), Offset: [2.0, 0.0, 11.0], Scale: [1.0; 3] });
    let Reply = Science.channel("expand");
    Science.channel("expand").onServer(move |Target, _| {
        let Some(Who) = player::of(Target) else { return };
        let Said = toggleFor(Who);
        science::info(&format!("debug plate: {}: {Said}", Who.name()));
        if Who.isLocal() {
            crate::notice(&Said);
        } else {
            Reply.toClient(Target, Said.as_bytes());
        }
    });
    Science.channel("expand").onClient(|Data| crate::notice(&String::from_utf8_lossy(Data)));
    let Asker = Science.channel("expand");
    Science.keybind("Expand inventory (Debug Helmet)", "F", move || {
        if crate::enabled() && player::local().is_some_and(|Me| Me.isWearing(DebugHelmet)) {
            Asker.toServer(b"toggle");
        }
    });
    player::onEquip(|Who, Where, Row| {
        if crate::autoTest() && Row.contains("helmet") && !net::isServer() && Who.isLocal() {
            science::engine::runLater(Duration::from_secs(2), move || savePreview(Who, "debug-plate-preview.png"));
        }
        if isOurs(Row) {
            science::info(&format!("debug plate: {} put on {Row} ({})", Who.name(), Where.name()));
        }
    });
    player::onUnequip(|Who, Where, Row| {
        if isOurs(Row) {
            science::info(&format!("debug plate: {} took off {Row} ({})", Who.name(), Where.name()));
        }
        if net::isServer() && Row.eq_ignore_ascii_case(DebugHelmet) && shrink(Who) {
            science::info(&format!("debug plate: {}'s extra slots went with the helmet", Who.name()));
        }
    });
}
