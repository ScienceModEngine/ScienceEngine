#![allow(non_snake_case, non_upper_case_globals)]

mod animated;
mod armor;
mod bot;
mod buttons;
mod critter;
mod cube;
mod goods;
mod joke;
mod knife;
mod look;
mod network;
mod robot;
mod shaders;
mod tour;

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use science::net::{self, Client, NetMode};
use science::sandbox::{self, Setting};
use science::ui::{self, Align, Anchor, Color, Font};
use science::world::{self, Actor, Transform};
use science::worlds::{self, WorldType};
use science::{Mod, player, scienceMod};

pub const SkyCenter: [f64; 3] = [0.0, 0.0, 300000.0];
pub const GroundCenter: [f64; 3] = [0.0, 0.0, -50.0];
pub const FlatWorld: &str = "science.debug-plate.flat";
pub const EnabledSetting: &str = "DebugPlateEnabled";
pub const PlateTop: f64 = 50.0;
const PlateScale: [f64; 3] = [100.0, 100.0, 1.0];
const GridMaterial: &str = "/Engine/EngineMaterials/WorldGridMaterial.WorldGridMaterial";
const NoticeWidth: f32 = 760.0;

static Built: AtomicUsize = AtomicUsize::new(0);
static Returns: Mutex<Option<HashMap<String, [f64; 3]>>> = Mutex::new(None);
static NoticeSerial: AtomicU64 = AtomicU64::new(0);

scienceMod! {
    Identity: "science.debug-plate",
    Name: "Debug Plate",
    Side: Both,
    Start: start,
}

pub fn enabled() -> bool {
    worlds::isActive(FlatWorld) || sandbox::getBool(EnabledSetting)
}

pub fn center() -> [f64; 3] {
    if worlds::isActive(FlatWorld) { GroundCenter } else { SkyCenter }
}

pub fn at(Offset: [f64; 3]) -> [f64; 3] {
    let Center = center();
    [Center[0] + Offset[0], Center[1] + Offset[1], Center[2] + Offset[2]]
}

pub fn autoTest() -> bool {
    std::env::current_exe().ok().and_then(|Exe| Some(Exe.parent()?.join("SCIENCE").join("debug-plate-auto.txt"))).map(|File| File.exists()).unwrap_or(false)
}

pub fn notice(Text: &str) {
    if net::mode() == NetMode::DedicatedServer {
        return;
    }
    science::info(&format!("debug plate: {Text}"));
    let Card = ui::panel("debug-plate-notice").anchor(Anchor::Top).position(0.0, 110.0).size(NoticeWidth, 60.0).layer(50);
    Card.rect("back").bounds(0.0, 0.0, NoticeWidth, 60.0).color(Color::hex(0x0B0F14).alpha(0.92)).radius(12.0).border(2.0, Color::hex(0x5CF29A).alpha(0.6));
    Card.text("text", Text).bounds(16.0, 0.0, NoticeWidth - 32.0, 60.0).font(Font::Mono).fontSize(20.0).color(Color::White).align(Align::Center, Align::Center);
    Card.show();
    let Mine = NoticeSerial.fetch_add(1, Ordering::AcqRel) + 1;
    science::engine::runLater(Duration::from_secs(5), move || {
        if NoticeSerial.load(Ordering::Acquire) == Mine {
            Card.hide();
        }
    });
}

fn tagNoImpact(Found: Actor) {
    let Tag = science::engine::makeName("noimpact");
    if let Some(mut Tags) = science::table::List::of(Found.object(), "Tags")
        && let Some(Index) = Tags.push()
    {
        Tags.set::<u64>(Index, Tag);
    }
    for Mesh in science::render::meshes(Found.object()) {
        if let Some(mut Tags) = science::table::List::of(Mesh, "ComponentTags")
            && let Some(Index) = Tags.push()
        {
            Tags.set::<u64>(Index, Tag);
        }
    }
}

pub fn buildPlate() {
    let Here = science::engine::world().map(|Found| Found.address()).unwrap_or(0);
    if Here == 0 || Built.swap(Here, Ordering::AcqRel) == Here {
        return;
    }
    let Center = center();
    let Plate = world::floor(world::CubeMesh, Transform::at(Center).scaled(PlateScale));
    if let Some(Plate) = Plate {
        tagNoImpact(Plate);
        if let (Some(Grid), Some(Component)) = (science::engine::Object::load("/Script/Engine.Material", GridMaterial), Plate.component("StaticMeshComponent")) {
            world::setMaterial(Component, 0, Grid);
        }
    }
    let mut Lights = 0;
    if net::mode() != NetMode::DedicatedServer {
        for X in [-3000.0, 0.0, 3000.0] {
            for Y in [-3000.0, 0.0, 3000.0] {
                if world::pointLight(at([X, Y, 1200.0]), 80000.0, 6000.0, [1.0, 0.97, 0.9, 1.0]).is_some() {
                    Lights += 1;
                }
            }
        }
    }
    science::info(&format!("debug plate: plate {} at {Center:?}, {Lights} light(s)", if Plate.is_some() { "built" } else { "missing" }));
}

fn onPlate(Position: [f64; 3]) -> bool {
    let Center = center();
    Position[2] > Center[2] - 1000.0 && ((Position[0] - Center[0]).powi(2) + (Position[1] - Center[1]).powi(2)).sqrt() < 6000.0
}

pub fn bringToPlate(Target: Client) {
    let Some(Visitor) = player::of(Target).or_else(player::local) else { return };
    if !onPlate(Visitor.position()) {
        if let Ok(mut Map) = Returns.lock() {
            Map.get_or_insert_with(HashMap::new).insert(Target.id(), Visitor.position());
        }
        Visitor.teleport(at([0.0, 0.0, PlateTop + 120.0]), 0.0);
    }
}

fn arrive(Target: Client) {
    buildPlate();
    buttons::place();
    let Some(Visitor) = player::of(Target).or_else(player::local) else {
        science::warn("debug plate: no character for the player");
        return;
    };
    let Back = Returns.lock().ok().and_then(|mut Map| Map.get_or_insert_with(HashMap::new).remove(&Target.id()));
    if let Some(Position) = Back {
        Visitor.teleport(Position, 0.0);
        science::info(&format!("debug plate: {} went back to {Position:?}", Visitor.name()));
        return;
    }
    if let Ok(mut Map) = Returns.lock() {
        Map.get_or_insert_with(HashMap::new).insert(Target.id(), Visitor.position());
    }
    let Moved = Visitor.teleport(at([0.0, 0.0, PlateTop + 120.0]), 0.0);
    science::info(&format!("debug plate: {} teleported {Moved}, now at {:?}", Visitor.name(), Visitor.position()));
}

fn buildFlatWorld() {
    buildPlate();
    if net::isServer() {
        buttons::place();
    }
}

fn setup() {
    let Made = Setting::toggle(EnabledSetting, "Debug Plate", false)
        .describe("Adds the debug plate: a lit platform in the sky with a button for each SCIENCE! test. Players start on it, F8 goes there and back, and character creation is skipped. Off, the world plays as normal.")
        .section("Debug Plate")
        .register();
    if !Made {
        science::warn("debug plate: the Debug Plate setting could not be registered");
    }
    knife::define();
    armor::define();
    armor::defineIdea();
    goods::define();
    cube::define();
}

fn whenCharacter(Target: Client, Tries: u32, Run: impl FnOnce(player::Player) + Send + 'static) {
    match player::of(Target) {
        Some(Visitor) => science::engine::runLater(Duration::from_secs(2), move || Run(Visitor)),
        None if Tries > 0 => science::engine::runLater(Duration::from_secs(1), move || whenCharacter(Target, Tries - 1, Run)),
        None => science::warn(&format!("debug plate: {} never got a character", Target.name())),
    }
}

fn autoRun(Target: Client) {
    let later = |Seconds: u64, Run: Box<dyn FnOnce() + Send>| science::engine::runLater(Duration::from_secs(Seconds), Run);
    let press = move |Which: buttons::Test| {
        move || {
            if let Some(Visitor) = player::of(Target) {
                buttons::press(Which, Visitor);
            }
        }
    };
    later(4, Box::new(press(buttons::Test::Knife)));
    later(6, Box::new(press(buttons::Test::Cube)));
    later(8, Box::new(cube::damageTest));
    later(10, Box::new(press(buttons::Test::Armor)));
    later(11, Box::new(move || {
        if let Some(Visitor) = player::of(Target) {
            armor::wearTest(Visitor);
        }
    }));
    later(12, Box::new(press(buttons::Test::Robot)));
    later(13, Box::new(press(buttons::Test::Network)));
    later(14, Box::new(press(buttons::Test::Leyak)));
    later(16, Box::new(move || {
        if let Some(Visitor) = player::of(Target) {
            armor::selfTest(Visitor);
        }
    }));
    later(26, Box::new(press(buttons::Test::Leyak)));
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.onTables(setup);
    Science.onTitleScreen(rawProbe);
    Science.onMapLoad(|Map| {
        if net::mode() == NetMode::Standalone && Map == "MainMenu" {
            joinOnce();
        }
    });
    knife::start(Science);
    cube::start(Science);
    joke::start(Science);
    armor::start(Science);
    goods::start();
    robot::start(Science);
    critter::start(Science);
    network::start(Science);
    buttons::start(Science);
    science::character::skipCreationWhen(Science, enabled);
    let Registered = WorldType::new(FlatWorld, "Debug Flat World")
        .describe("A flat, lit grid with test buttons.")
        .spawnAt([0.0, 0.0, 200.0])
        .onBuild(buildFlatWorld)
        .register();
    if !Registered {
        science::warn("debug plate: the flat world type could not be registered");
    }
    Science.extendEvent("AbioticWorldSettings:OnRep_SandboxValues", |_| {
        science::engine::runLater(Duration::from_millis(200), || {
            if net::mode() == NetMode::Client && enabled() {
                buildPlate();
            }
        });
    });
    Science.channel("plate").onClient(|_| buildPlate());
    let Go = Science.channel("go");
    Go.onServer(|Target, Data| {
        if !enabled() {
            return;
        }
        if Data == b"stand" {
            if let (Some(Visitor), Some(Console)) = (player::of(Target), buttons::consoleOf(buttons::Test::Knife)) {
                let Spot = Console.location();
                Visitor.teleport([Spot[0], Spot[1] + 130.0, Spot[2] + 100.0], -90.0);
            }
        } else if Data == b"auto" {
            buildPlate();
            buttons::place();
            bringToPlate(Target);
            autoRun(Target);
        } else {
            arrive(Target);
        }
    });
    Science.onMapLoad(|Map| {
        if net::isServer() && Map != "MainMenu" {
            science::engine::runLater(Duration::from_secs(3), || {
                if enabled() {
                    buildPlate();
                    buttons::place();
                }
            });
        }
    });
    let Builder = Science.channel("plate");
    Science.onJoin(move |Target| {
        let Builder = Builder.clone();
        science::engine::runLater(Duration::from_secs(2), move || {
            if !enabled() || worlds::isActive(FlatWorld) {
                return;
            }
            whenCharacter(Target, 60, move |Visitor| {
                buildPlate();
                buttons::place();
                if !Visitor.isLocal() {
                    Builder.toClient(Target, b"plate");
                }
                science::engine::runLater(Duration::from_millis(600), move || bringToPlate(Target));
            });
        });
    });
    let Requester = Science.channel("go");
    Science.keybind("Debug plate", "F8", move || {
        if !enabled() {
            return;
        }
        if net::mode() == NetMode::Client {
            buildPlate();
        }
        Requester.toServer(b"go");
    });
    Science.onMapLoad(|Map| {
        if net::mode() == NetMode::Client && Map != "MainMenu" && look::wanted() {
            science::engine::runLater(Duration::from_secs(25), look::run);
        }
    });
    let Announce = Science.channel("go");
    Science.onMapLoad(move |Map| {
        let Joined = net::mode() == NetMode::Client || (net::mode() == NetMode::Standalone && Map != "MainMenu");
        if Joined && autoTest() {
            let Asker = Announce.clone();
            science::engine::runLater(Duration::from_secs(30), move || {
                science::info("debug plate test: going to the plate");
                if net::mode() == NetMode::Client {
                    buildPlate();
                }
                Asker.toServer(b"auto");
            });
            let Stander = Announce.clone();
            science::engine::runLater(Duration::from_secs(40), move || {
                Stander.toServer(b"stand");
            });
            science::engine::runLater(Duration::from_secs(42), || {
                if let Some(Me) = player::local()
                    && let Some(Controller) = Me.controller()
                {
                    Controller.call("SetControlRotation", |Arguments| {
                        Arguments.set::<[f64; 3]>("NewRotation", [-28.0, -90.0, 0.0]);
                    });
                }
            });
            science::engine::runLater(Duration::from_secs(44), || {
                let Taken = science::engine::consoleCommand("HighResShot 1");
                science::info(&format!("debug plate test: screenshot of the knife console prompt asked {Taken}"));
            });
            science::engine::runLater(Duration::from_secs(46), buttons::pressKnifeConsole);
            science::engine::runLater(Duration::from_secs(47), armor::equipTest);
            science::engine::runLater(Duration::from_secs(50), shaders::showcase);
        }
    });
    Ok(())
}

fn rawProbe() {
    let Some(ActorClass) = science::engine::Object::find("/Script/Engine.Actor") else {
        science::warn("debug plate raw probe: no Actor class");
        return;
    };
    let Own = science::raw::fields(ActorClass);
    let All = science::raw::allFields(ActorClass);
    let Functions = science::raw::allFunctions(ActorClass);
    let Parent = science::raw::superOf(ActorClass).map(|Found| Found.name());
    let Table = unsafe { science::raw::vtable(ActorClass) };
    let Engine = unsafe { science::raw::global("GEngine") };
    let Sample: Vec<String> = Own.iter().take(4).map(|Found| format!("{} {} @{:#x}", Found.Type, Found.Name, Found.Offset)).collect();
    science::info(&format!(
        "debug plate raw probe: Actor has {} own field(s) ({} with parents), {} function(s), parent {Parent:?}, alive {}, vtable {}, GEngine {}; {Sample:?}",
        Own.len(),
        All.len(),
        Functions.len(),
        science::raw::isAlive(ActorClass),
        Table != 0,
        Engine.is_some()
    ));
}

static JoinTried: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn joinOnce() {
    let Some(File) = std::env::current_exe().ok().and_then(|Exe| Some(Exe.parent()?.join("SCIENCE").join("game-test-join.txt"))) else { return };
    let Ok(Text) = std::fs::read_to_string(&File) else { return };
    let _ = std::fs::remove_file(&File);
    let Address = Text.trim().to_string();
    if Address.is_empty() || JoinTried.swap(true, std::sync::atomic::Ordering::AcqRel) {
        return;
    }
    science::info(&format!("debug plate: joining {Address} (from game-test-join.txt, now removed)"));
    science::engine::runLater(Duration::from_secs(2), move || {
        science::engine::consoleCommand(&format!("open {Address}"));
    });
}
