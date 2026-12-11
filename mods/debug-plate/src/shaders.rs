use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use science::camera::{self, Hold, Shot};
use science::engine::Object;
use science::render::{Material, Texture};
use science::ui::{self, Align, Anchor, Color, Element, Font, Image, Panel};
use science::world::{self, Actor, Transform};

use crate::{PlateTop, at, knife, robot};

const SphereMesh: &str = "/Engine/BasicShapes/Sphere.Sphere";
const SpriteImage: &str = "/Game/Textures/GUI/T_UI_PixelScientist_Run.T_UI_PixelScientist_Run";
const ModelLine: f64 = 700.0;

static UiStage: AtomicU8 = AtomicU8::new(0);
static Panels: Mutex<Option<(Panel, Panel, Panel)>> = Mutex::new(None);
static Shown: Mutex<Vec<(Actor, Element)>> = Mutex::new(Vec::new());
static WhiteModels: Mutex<Vec<Actor>> = Mutex::new(Vec::new());

fn panels() -> (Panel, Panel, Panel) {
    if let Ok(mut Known) = Panels.lock() {
        if let Some(Found) = *Known {
            return Found;
        }
        let Made = buildPanels();
        *Known = Some(Made);
        return Made;
    }
    buildPanels()
}

fn buildPanels() -> (Panel, Panel, Panel) {
    let Root = ui::panel("debug-plate-shaders").anchor(Anchor::Center).position(0.0, 0.0).size(940.0, 420.0);
    Root.rect("card").bounds(0.0, 0.0, 940.0, 420.0).color(Color::hex(0x0B0F14).alpha(0.94)).radius(16.0).border(2.0, Color::hex(0x5CF29A).alpha(0.6));
    Root.shader("stripes", "shaders/stripes.hlsl").bounds(20.0, 20.0, 900.0, 36.0);
    Root.text("banner", "SHADER TEST").bounds(20.0, 20.0, 900.0, 36.0).font(Font::Roboto).fontSize(26.0).color(Color::White).outline(Color::Black, 1.5).align(Align::Center, Align::Center);
    Root.shader("plasma", "shaders/plasma.hlsl").bounds(20.0, 76.0, 280.0, 280.0).param(0, [1.0, 1.0, 1.0, 1.0]);
    Root.text("plasma-label", "plasma").bounds(20.0, 320.0, 280.0, 36.0).font(Font::Mono).fontSize(22.0).color(Color::White).textShadow(Color::Black, 2.0, 2.0).align(Align::Center, Align::Center);
    Root.shader("ripple", "shaders/ripple.hlsl").bounds(330.0, 76.0, 280.0, 280.0);
    Root.shader("tinted", "shaders/plasma.hlsl").bounds(640.0, 76.0, 280.0, 280.0).param(0, [0.4, 1.0, 0.6, 0.85]).rotation(8.0);
    Root.text("hint", "Press the Shader UI button again for the CRT effect").bounds(20.0, 372.0, 900.0, 30.0).font(Font::Mono).fontSize(18.0).color(Color::hex(0x6F7B88));
    let Sprite = ui::panel("debug-plate-sprite").anchor(Anchor::Left).position(80.0, 0.0).size(256.0, 256.0);
    Sprite.shader("warp", "shaders/warp.hlsl").bounds(0.0, 0.0, 256.0, 256.0).texture(0, Image::Game(SpriteImage));
    let Screen = ui::panel("debug-plate-crt").layer(-10);
    Screen.effect("crt", "shaders/crt.hlsl").param(0, [1.0, 0.0, 0.0, 0.0]);
    Root.hide();
    Sprite.hide();
    Screen.hide();
    (Root, Sprite, Screen)
}

pub fn cycleUi() {
    let (Root, Sprite, Screen) = panels();
    let Stage = (UiStage.load(Ordering::Acquire) + 1) % 3;
    UiStage.store(Stage, Ordering::Release);
    Root.visible(Stage >= 1);
    Sprite.visible(Stage >= 1);
    Screen.visible(Stage == 2);
    crate::notice(match Stage {
        1 => "shader UI on: stripes, plasma, ripple, a tinted plasma and a warped game sprite",
        2 => "CRT screen effect on",
        _ => "shader UI off",
    });
}

fn paint(Target: Actor, Painted: Element) -> bool {
    let Some(Instance) = Material::find(world::CrackedWoodMaterial).and_then(|Base| Base.instance()) else { return false };
    Instance.texture("Texture", Texture::Shader(Painted));
    let Done = science::render::meshes(Target.object()).into_iter().filter(|Mesh| Instance.applyTo(*Mesh, 0)).count() > 0;
    Instance.release();
    Done
}

fn shaded(Name: &str, Shader: &str, Mesh: Option<Object>, Place: Transform) -> Option<(Actor, Element)> {
    let Made = world::meshActorOf(Mesh?, Place)?;
    Made.setCollision(false);
    let Painted = ui::shaderTexture(Name, Shader, 256, 256).param(0, [1.0, 1.0, 1.0, 1.0]);
    let Done = paint(Made, Painted);
    science::info(&format!("debug plate: shaded model {Name} painted {Done}"));
    Some((Made, Painted))
}

pub fn toggleModels() {
    let Ok(mut List) = Shown.lock() else { return };
    if !List.is_empty() {
        for (Made, Painted) in List.drain(..) {
            Made.destroy();
            Painted.destroy();
        }
        if let Ok(mut Kept) = WhiteModels.lock() {
            for Made in Kept.drain(..) {
                Made.destroy();
            }
        }
        drop(List);
        crate::notice("shaded models removed");
        return;
    }
    crate::buildPlate();
    let mesh = |Path: &str| Object::load("/Script/Engine.StaticMesh", Path);
    let Wanted = [
        ("debug-plate-cube", "shaders/plasma.hlsl", mesh(world::CubeMesh), Transform::at(at([-450.0, ModelLine, PlateTop + 80.0])).scaled([1.5; 3])),
        ("debug-plate-sphere", "shaders/ripple.hlsl", mesh(SphereMesh), Transform::at(at([-150.0, ModelLine, PlateTop + 80.0])).scaled([1.5; 3])),
        ("debug-plate-knife", "shaders/plasma.hlsl", knife::model(), Transform::at(at([150.0, ModelLine, PlateTop])).scaled([8.0; 3])),
        ("debug-plate-robot", "shaders/stripes.hlsl", robot::model(), Transform::at(at([450.0, ModelLine, PlateTop])).rotated(0.0, -90.0, 0.0)),
    ];
    for (Name, Shader, Mesh, Place) in Wanted {
        if let Some(Made) = shaded(Name, Shader, Mesh, Place) {
            List.push(Made);
        }
    }
    let White = Object::load("/Script/Engine.MaterialInterface", "/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial");
    let Triangles = science::assetBytes(robot::RobotModel).map(|Bytes| science::models::parseObj(&String::from_utf8_lossy(&Bytes), science::models::ObjOptions::default())).unwrap_or_default();
    for (Name, Faces, X) in [("debug-plate-robot-white", &Triangles, 0.0)] {
        let Mesh = science::models::build(Name, Faces, White);
        if let Some(Made) = Mesh.and_then(|Mesh| world::meshActorOf(Mesh, Transform::at(at([X, ModelLine + 300.0, PlateTop])).rotated(0.0, -90.0, 0.0))) {
            Made.setCollision(false);
            WhiteModels.lock().map(|mut Kept| Kept.push(Made)).ok();
        }
    }
    science::info("debug plate: white robot placed");
    let Count = List.len();
    drop(List);
    crate::notice(&format!("{Count} shaded model(s) on the plate: cube, sphere, cube knife and robot"));
}

pub fn showcase() {
    if Shown.lock().map(|List| List.is_empty()).unwrap_or(false) {
        toggleModels();
    }
    crate::animated::ensure();
    let Focus = at([0.0, ModelLine, PlateTop + 80.0]);
    let Taken = camera::takeControl(Hold::Cutscene, 0.3);
    let Cut = camera::cut(Shot::looking([Focus[0], Focus[1] - 700.0, Focus[2] + 150.0], Focus).fov(80.0));
    science::info(&format!("debug plate test: looking at the shaded models: control {Taken}, cut {Cut}"));
    science::engine::runLater(Duration::from_secs(2), || {
        let Shot = science::engine::consoleCommand("HighResShot 1");
        science::info(&format!("debug plate test: screenshot of the shaded models asked {Shot}"));
        science::engine::runLater(Duration::from_secs(2), || {
            let Robot = science::npcs::ofRow(robot::RobotRow).first().map(|Found| Found.location());
            if let Some(Here) = Robot {
                camera::cut(Shot::looking([Here[0] + 260.0, Here[1] + 140.0, Here[2] + 60.0], [Here[0], Here[1], Here[2] + 10.0]).fov(70.0));
            }
            science::engine::runLater(Duration::from_secs(2), move || {
                let Taken = science::engine::consoleCommand("HighResShot 1");
                science::info(&format!("debug plate test: screenshot of the robot at {Robot:?} asked {Taken}"));
                science::engine::runLater(Duration::from_secs(3), || {
                    camera::release(0.3);
                });
            });
        });
    });
}
