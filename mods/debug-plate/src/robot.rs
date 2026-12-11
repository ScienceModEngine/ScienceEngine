use std::time::Duration;

use science::engine::Object;
use science::entities::{Entity, Passive};
use science::models::{self, ObjOptions};
use science::npcs::{self, Npc};
use science::player::Player;
use science::{Mod, net};

use crate::{PlateTop, at};

pub const RobotRow: &str = "science_debug_robot";
const BaseRow: &str = "Zombie";
pub const RobotModel: &str = "models/robot.obj";
const WhiteMaterial: &str = "/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial";
const Spot: [f64; 3] = [-700.0, 0.0, PlateTop + 80.0];

pub fn model() -> Option<Object> {
    let White = Object::load("/Script/Engine.MaterialInterface", WhiteMaterial);
    models::load(RobotModel, ObjOptions::default(), White)
}

fn skeletonFile() -> Option<std::path::PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("SCIENCE").join("debug-plate-skeleton.obj"))
}

fn dress(Who: Npc) {
    if net::mode() == net::NetMode::DedicatedServer {
        return;
    }
    let White = Object::load("/Script/Engine.MaterialInterface", WhiteMaterial);
    let Worn = Who.wearModel(RobotModel, White);
    let Bones = Who.body().map(|Body| science::bodies::skeleton(Body).len()).unwrap_or(0);
    science::info(&format!("debug plate: robot wears {Worn} part(s) on a {Bones}-bone body"));
    if let (Some(Body), Some(File)) = (Who.body(), skeletonFile())
        && !File.exists()
    {
        let _ = std::fs::write(&File, science::bodies::skeletonObj(Body));
    }
    science::engine::runLater(Duration::from_secs(2), move || {
        if npcs::ofRow(RobotRow).contains(&Who) {
            science::bodies::hideSkin(Who.object(), true);
        }
    });
}

pub fn toggle(Presser: Player) {
    let Existing = npcs::ofRow(RobotRow);
    if !Existing.is_empty() {
        for Robot in Existing {
            Robot.actor().destroy();
        }
        science::info("debug plate: the robot is gone");
        return;
    }
    match npcs::spawn(RobotRow, at(Spot)) {
        Some(Robot) => science::info(&format!("debug plate: robot spawned for {} at {:?}", Presser.name(), Robot.location())),
        None => science::warn("debug plate: the robot could not be spawned"),
    }
}

pub fn start(_Science: &Mod) {
    let Made = Entity::new(RobotRow, BaseRow)
        .name("Debug Robot")
        .behaviour(Passive)
        .health(400.0)
        .noLoot()
        .onSpawn(|Who| {
            science::engine::runLater(Duration::from_millis(300), move || dress(Who));
        })
        .register();
    if !Made {
        science::warn("debug plate: the robot could not be registered");
    }
}
