use std::sync::Mutex;

use science::render::{Material, Texture};
use science::skinned::{self, Animated};
use science::world::{self, Transform};

use crate::{PlateTop, at};

pub const WobbleModel: &str = "models/wobble.gltf";
const Spot: [f64; 3] = [-300.0, 420.0, PlateTop];

static Current: Mutex<Option<Animated>> = Mutex::new(None);

fn gridMaterial() -> Option<science::engine::Object> {
    let Instance = Material::find(world::CrackedWoodMaterial)?.instance()?;
    if let Some(Grid) = science::engine::Object::load("/Script/Engine.Texture2D", world::WhiteGridTexture) {
        Instance.texture("Texture", Texture::Object(Grid));
    }
    Some(Instance.object())
}

pub fn cycle() {
    let Ok(mut Held) = Current.lock() else { return };
    match *Held {
        None => {
            crate::buildPlate();
            match skinned::spawn(WobbleModel, Transform::at(at(Spot)), gridMaterial()) {
                Some(Made) => {
                    let Playing = Made.play("Wobble", true, 1.0);
                    *Held = Some(Made);
                    drop(Held);
                    crate::notice(&format!("animated cube: its own skeleton and clips, playing Wobble ({Playing})"));
                }
                None => {
                    drop(Held);
                    crate::notice("animated cube: the model could not be built");
                }
            }
        }
        Some(Made) if Made.playing().as_deref() == Some("Wobble") => {
            let Playing = Made.play("Spin", true, 1.0);
            drop(Held);
            crate::notice(&format!("animated cube: playing Spin ({Playing})"));
        }
        Some(Made) => {
            Made.destroy();
            *Held = None;
            drop(Held);
            crate::notice("animated cube removed");
        }
    }
}

pub fn ensure() {
    let Missing = Current.lock().map(|Held| Held.is_none()).unwrap_or(false);
    if Missing {
        cycle();
    }
}
