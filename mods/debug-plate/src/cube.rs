use std::collections::HashMap;
use std::sync::Mutex;

use science::engine::Object;
use science::net::{self, NetMode};
use science::render::{Material, Texture};
use science::sandbox::{self, Setting};
use science::world::{self, Actor, Transform};
use science::{Mod, effects, sound};

use crate::at;

const CubeClass: &str = "/Game/Blueprints/Environment/Destructibles/Abiotic_GenericDestructible_BP.Abiotic_GenericDestructible_BP_C";
const BluntDamage: &str = "/Game/Blueprints/DamageTypes/DamageType_Blunt.DamageType_Blunt_C";
const CubeOffset: [f64; 3] = [800.0, 0.0, 150.0];
const DefaultHealth: i32 = 300;
const HealthSetting: &str = "DebugPlateCubeHealth";
const CubeRadius: f64 = 2000.0;

static FullHealth: Mutex<Option<HashMap<(usize, usize), f64>>> = Mutex::new(None);

pub fn define() {
    let Made = Setting::number(HealthSetting, "Debug Cube Health", DefaultHealth, 10, 5000)
        .describe("How much damage the breakable cube on the debug plate takes before it breaks.")
        .section("Debug Plate")
        .register();
    if !Made {
        science::warn("debug plate: the cube health setting could not be registered");
    }
}

fn cubeHealth() -> f64 {
    let Wanted = sandbox::getInt(HealthSetting);
    f64::from(if Wanted > 0 { Wanted } else { DefaultHealth })
}

fn cubeKey(Found: Actor) -> (usize, usize) {
    (science::engine::world().map(|Here| Here.address()).unwrap_or(0), Found.object().address())
}

pub fn spot() -> [f64; 3] {
    at(CubeOffset)
}

fn isPlateCube(Found: Actor) -> bool {
    Found.distanceTo(spot()) < CubeRadius
}

pub fn cubes() -> Vec<Actor> {
    science::engine::actorsOf(CubeClass).into_iter().map(Actor).filter(|Found| isPlateCube(*Found)).collect()
}

fn cubeState(Found: Actor) -> String {
    format!("health {:.0}, broken {}", Found.object().get::<f64>("Health").unwrap_or(-1.0), Found.object().getBool("Broken").unwrap_or(false))
}

fn showDamage(Found: Actor) {
    if net::mode() == NetMode::DedicatedServer {
        return;
    }
    let Known = FullHealth.lock().ok().and_then(|Map| Map.as_ref()?.get(&cubeKey(Found)).copied());
    let Most = Known.unwrap_or_else(cubeHealth).max(1.0);
    let Left = Found.object().get::<f64>("Health").unwrap_or(Most);
    Found.setWear((1.0 - Left / Most) as f32);
}

fn shapeCube(Found: Actor) {
    if let Some(Component) = Found.component("StaticMesh") {
        world::setMobility(Component, 2);
        world::setMesh(Component, world::CubeMesh);
        if net::mode() != NetMode::DedicatedServer
            && let Some(Instance) = Material::find(world::CrackedWoodMaterial).and_then(|Found| Found.instance())
        {
            if let Some(Grid) = Object::load("/Script/Engine.Texture2D", world::WhiteGridTexture) {
                Instance.texture("Texture", Texture::Object(Grid));
            }
            Instance.applyTo(Component, 0);
            Instance.release();
        }
    }
    Found.setScale([2.0, 2.0, 2.0]);
    if let Some(Crash) = sound::asset(sound::BreakSound) {
        Found.object().set::<usize>("BreakSFX", Crash.address());
    }
    let Now = Found.object().get::<f64>("Health").filter(|Health| *Health > 0.0).unwrap_or_else(cubeHealth);
    if let Ok(mut Map) = FullHealth.lock() {
        Map.get_or_insert_with(HashMap::new).entry(cubeKey(Found)).or_insert(Now);
    }
    showDamage(Found);
}

pub fn reset() {
    if !net::isServer() {
        return;
    }
    crate::buildPlate();
    for Found in cubes() {
        if let Ok(mut Map) = FullHealth.lock()
            && let Some(Known) = Map.as_mut()
        {
            Known.remove(&cubeKey(Found));
        }
        Found.destroy();
    }
    let Made = world::spawnWith(CubeClass, Transform::at(spot()), |Fresh| {
        Fresh.object().set::<f64>("Health", cubeHealth());
    });
    match Made {
        Some(Found) => {
            shapeCube(Found);
            science::info(&format!("debug plate: breakable cube spawned ({})", cubeState(Found)));
        }
        None => science::warn("debug plate: the breakable cube could not be spawned"),
    }
}

pub fn damageTest() {
    let Some(First) = cubes().first().copied() else {
        science::warn("debug plate test: no cube to hit");
        return;
    };
    science::info(&format!("debug plate test: cube before hits: {}", cubeState(First)));
    for Hit in 1..=3 {
        let Dealt = world::pointDamage(First.object(), 120.0, BluntDamage, None);
        science::info(&format!("debug plate test: hit {Hit} dealt {Dealt}: {}", cubeState(First)));
    }
}

pub fn start(Science: &Mod) {
    Science.extendEvent("Abiotic_GenericDestructible_BP_C:OnRep_Health", |Event| {
        if let Some(Target) = Event.object().map(Actor)
            && isPlateCube(Target)
        {
            showDamage(Target);
        }
    });
    for (Target, Field) in [("Abiotic_GenericDestructible_BP_C:ReceivePointDamage", "Damage"), ("Abiotic_GenericDestructible_BP_C:ReceiveRadialDamage", "DamageReceived")] {
        Science.extendEvent(Target, move |Event| {
            if let Some(Hit) = Event.object().map(Actor)
                && isPlateCube(Hit)
            {
                science::info(&format!("debug plate: cube took {:?} damage; {}", Event.param::<f32>(Field), cubeState(Hit)));
            }
        });
    }
    Science.extendEvent("Abiotic_GenericDestructible_BP_C:OnRep_Broken", |Event| {
        if net::mode() != NetMode::DedicatedServer
            && let Some(Target) = Event.object().map(Actor)
            && isPlateCube(Target)
            && Target.object().getBool("Broken").unwrap_or(false)
            && let Some(Mesh) = Target.component("StaticMesh")
        {
            let Shown = effects::debris(Mesh, effects::GenericDebris).is_some();
            science::info(&format!("debug plate: cube broke, debris effect {Shown}"));
        }
    });
    Science.extendEvent("Abiotic_GenericDestructible_BP_C:ReceiveBeginPlay", |Event| {
        if net::mode() == NetMode::Client
            && let Some(Target) = Event.object().map(Actor)
            && isPlateCube(Target)
        {
            shapeCube(Target);
        }
    });
}
