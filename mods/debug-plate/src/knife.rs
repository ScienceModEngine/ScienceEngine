use std::time::Duration;

use science::engine::Object;
use science::player::Player;
use science::{Mod, items, world};

pub const CubeKnife: &str = "science_debug_cube_knife";
pub const Hammer: &str = "science_debug_hammer";
const KnifeModel: &str = "models/cube_knife.obj";
const KnifeIcon: &str = "icons/cube_knife.png";
const WhiteMaterial: &str = "/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial";

pub fn model() -> Option<Object> {
    let White = Object::load("/Script/Engine.MaterialInterface", WhiteMaterial);
    science::models::load(KnifeModel, science::models::ObjOptions::default(), White)
}

pub fn define() {
    let Model = model();
    let Knife = items::define(CubeKnife, "knife")
        .map(|Item| {
            let Item = Item.name("Debug Cube Knife").description("A white block that cuts like a knife, built from an OBJ file in the mod. Harvest bodies with it.").iconImage(KnifeIcon);
            match Model {
                Some(Mesh) => Item.meshObject(Mesh).register(),
                None => Item.mesh(world::CubeMesh).register(),
            }
        })
        .unwrap_or(false);
    let Tool = items::define(Hammer, "weapon_pipe")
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
    if !Knife || !Tool {
        science::warn("debug plate: the cube knife or the debug hammer could not be defined");
    }
}

fn giveAndHold(Presser: Player, Item: &'static str) {
    if Presser.count(Item) == 0 {
        Presser.give(Item, 1);
    }
    science::engine::runLater(Duration::from_millis(300), move || {
        science::info(&format!("debug plate: {} has {} (hotbar slot {:?}, held {})", Presser.name(), Item, Presser.hotbarSlot(Item), Presser.hold(Item)));
    });
}

pub fn giveKnife(Presser: Player) {
    giveAndHold(Presser, CubeKnife);
}

pub fn giveHammer(Presser: Player) {
    giveAndHold(Presser, Hammer);
}

pub fn start(Science: &Mod) {
    items::useModel(CubeKnife, KnifeModel);
    items::useIcon(CubeKnife, KnifeIcon);
    if crate::autoTest() {
        Science.extendEvent("Abiotic_PlayerCharacter_C:RefreshSelectedHotbarSlot", |Event| {
            let Some(Character) = Event.object() else { return };
            science::engine::runLater(Duration::from_millis(400), move || {
                let Shown = Character.getObject("CurrentFPItemMesh").and_then(|Mesh| Mesh.getObject("StaticMesh")).map(|Mesh| Mesh.path());
                science::info(&format!("debug plate test: hand shows {Shown:?} for {:?}", Character.getName("CurrentItemRow")));
            });
        });
    }
}
