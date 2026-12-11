use science::engine::Object;
use science::items::{self, Effect, Slot, WornDecal};
use science::modifiers::Modifier;
use science::player::Player;
use science::render::{Material, Texture};
use science::status;

use crate::{PlateTop, at};

pub const Bread: &str = "science_bread";
pub const Happy: &str = "science_happy";
pub const FacePaint: &str = "science_debug_facepaint";
const BreadModel: &str = "models/bread.obj";
const BreadIcon: &str = "icons/bread.png";
const BreadTexture: &str = "textures/bread.png";
const FaceImage: &str = "icons/facepaint.png";
const SpringSnack: &str = "science_spring_snack";
const Feather: &str = "science_feather";
const MoonBoots: &str = "science_moon_boots";
const LuckyRock: &str = "science_lucky_rock";
const SpeedPipe: &str = "science_speed_pipe";
const Line: f64 = 820.0;

const GameBreadMesh: &str = "/Game/Models/Items/Food/SM_AlienDough.SM_AlienDough";

fn breadMaterial() -> Option<Object> {
    let Base = Object::load("/Script/Engine.StaticMesh", GameBreadMesh).and_then(science::models::material)?;
    let Instance = Material(Base).instance()?;
    Instance.texture("Texture", Texture::Mod(BreadTexture));
    Some(Instance.object())
}

pub fn loafMesh() -> Option<Object> {
    science::models::load(BreadModel, science::models::ObjOptions::default(), None)
}

fn simple(Row: &str, Base: &str, Name: &str, Detail: &str, Edit: impl FnOnce(items::ItemDefinition) -> items::ItemDefinition) {
    let Made = items::define(Row, Base).map(|Item| Edit(Item.name(Name).description(Detail)).register()).unwrap_or(false);
    if !Made {
        science::warn(&format!("debug plate: {Name} could not be defined"));
    }
}

pub fn define() {
    let Made = status::define(Happy, "Buff_SteamPowered").map(|Found| Found.name("Happy").description("Heals 1 health every second.").register()).unwrap_or(false);
    if !Made {
        science::warn("debug plate: the Happy status could not be defined");
    }
    let Crust = breadMaterial();
    let Loaf = science::models::load(BreadModel, science::models::ObjOptions::default(), Crust);
    simple(Bread, "food_bread", "Debug Bread", "A fresh loaf of debug bread. Eating it makes you Happy for 30 seconds.", |Item| {
        let Item = Item.food(25.0, -2.0).iconImage(BreadIcon);
        match Loaf {
            Some(Mesh) => Item.meshObject(Mesh),
            None => Item,
        }
    });
    simple(SpringSnack, "food_chips", "Spring Snack", "Jump twice as high for 20 seconds.", |Item| Item.food(5.0, 0.0));
    simple(Feather, "scrap_metal", "Feather", "Carry it and you fall like one: half gravity.", |Item| Item.stack(1));
    simple(LuckyRock, "scrap_metal", "Lucky Rock", "Carry it to stay Happy.", |Item| Item.stack(1));
    simple(SpeedPipe, "weapon_pipe", "Speed Pipe", "Hold it to run half again as fast.", |Item| Item);
    simple(MoonBoots, "armor_legs_security", "Moon Boots", "Low gravity and higher jumps while you wear them.", |Item| Item.slot(Slot::Legs));
    simple(FacePaint, "trinket_geigercounter", "Debug Face Paint", "A trinket that paints a SCIENCE! mark on your cheek. It moves with your face.", |Item| Item.slot(Slot::Trinket));
}

pub fn start() {
    items::useModel(Bread, BreadModel);
    items::useIcon(Bread, BreadIcon);
    items::consumeEffect(Bread, Effect::Status(Happy.to_string()), 30.0);
    status::regenerate(Happy, 1.0);
    items::consumeEffect(SpringSnack, Effect::Modifier(Modifier::Jump(2.0)), 20.0);
    items::whileCarried(Feather, Effect::Modifier(Modifier::Gravity(0.5)));
    items::whileCarried(LuckyRock, Effect::Status(Happy.to_string()));
    items::whileHeld(SpeedPipe, Effect::Modifier(Modifier::Speed(1.5)));
    items::whileWorn(MoonBoots, Effect::Modifier(Modifier::Gravity(0.35)));
    items::whileWorn(MoonBoots, Effect::Modifier(Modifier::Jump(1.3)));
    items::useWornDecal(FacePaint, WornDecal { Image: FaceImage.to_string(), Bone: "head".to_string(), Offset: [9.0, 3.5, 6.0], Size: [6.0, 3.0, 3.0], Turn: [0.0, 0.0, 0.0] });
}

pub fn layOut(Presser: Player) {
    if !science::net::isServer() {
        return;
    }
    let Rows = [Bread, "food_bread", SpringSnack, "food_chips", Feather, LuckyRock, SpeedPipe, MoonBoots, FacePaint];
    let Count = Rows.len() as f64;
    let mut Placed = 0;
    for (Index, Row) in Rows.iter().enumerate() {
        let X = (Index as f64 - (Count - 1.0) / 2.0) * 130.0;
        if items::spawn(Row, at([X, Line, PlateTop + 40.0]), 1).is_some() {
            Placed += 1;
        }
    }
    let Left = Presser.give(Bread, 3);
    Presser.give("food_bread", 2);
    science::info(&format!("debug plate: {Placed} effect item(s) laid out; gave {} bread ({Left} left over)", Presser.name()));
}
