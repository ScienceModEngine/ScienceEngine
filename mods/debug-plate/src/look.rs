use std::time::Duration;

use science::engine::{Object, runLater};
use science::player;
use science::render::{Material, Texture};
use science::world::{self, Transform};

const DoughMaterial: &str = "/Game/Models/Items/Food/M_AlienDough.M_AlienDough";
const DecalMaster: &str = "/Game/Textures/M_AbioticDecal_Master.M_AbioticDecal_Master";
const GameImage: &str = "/Game/Models/Items/Food/T_Slushie_Purp.T_Slushie_Purp";
const DecalActorClass: &str = "/Script/Engine.DecalActor";
const BodyActorClass: &str = "/Script/Engine.SkeletalMeshActor";
const CameraClass: &str = "/Script/Engine.CameraActor";

fn paintOwnFace(Me: player::Player) {
    let Painted = Me.object().getObject("Mesh").and_then(|Body| {
        let Rest = science::bodies::rest(Body, "head")?;
        let Paint = science::bodies::decalMaterial("icons/facepaint.png")?;
        let Placement = science::bodies::Pose::at([Rest.Translation[0] + 10.0, Rest.Translation[1], Rest.Translation[2] + 12.0]);
        science::bodies::decal(Me.object(), Body, Paint, "head", Placement, [20.0, 12.0, 12.0])
    });
    let Shown = Me.object().getObject("CharacterPane_RenderTarget").map(|Capture| science::render::captureShows(Capture, "Decals", true));
    science::info(&format!("debug plate look: big decal on my own face {:?}, preview decals {Shown:?}", Painted.map(|Found| Found.name())));
    runLater(Duration::from_secs(2), move || crate::armor::savePreview(Me, "debug-plate-face-preview.png"));
}

fn watchFrom(Me: player::Player, Place: [f64; 3], Yaw: f64) {
    let Eye = world::spawn(CameraClass, Transform::at(Place).rotated(-5.0, Yaw, 0.0));
    if let (Some(Eye), Some(Controller)) = (Eye, Me.controller()) {
        Controller.call("SetViewTargetWithBlend", |Arguments| {
            Arguments.setObject("NewViewTarget", Eye.object());
            Arguments.set::<f32>("BlendTime", 0.0);
        });
    }
    science::info(&format!("debug plate look: fixed camera {}", Eye.is_some()));
}

fn listSkins(Character: Object) {
    for Skin in science::bodies::skeletalMeshes(Character) {
        let Asset = Skin.call("GetSkeletalMeshAsset", |_| {}).and_then(|mut Result| Result.getObject("ReturnValue"));
        science::info(&format!(
            "debug plate look: skin {} mesh {:?}, visible {:?}, owner no see {:?}, hidden in game {:?}, decals {:?}",
            Skin.name(),
            Asset.map(|Found| Found.name()),
            Skin.getBool("bVisible"),
            Skin.getBool("bOwnerNoSee"),
            Skin.getBool("bHiddenInGame"),
            Skin.getBool("bReceivesDecals")
        ));
    }
}

fn mannequin(Asset: Object, Place: [f64; 3], Offset: [f64; 3], Size: [f64; 3], Label: &str) {
    let Made = world::spawn(BodyActorClass, Transform::at(Place).rotated(0.0, 180.0, 0.0));
    let Body = Made.and_then(|Found| Found.component("SkeletalMeshComponent"));
    let Painted = Body.and_then(|Body| {
        Body.call("SetSkeletalMeshAsset", |Arguments| {
            Arguments.setObject("NewMesh", Asset);
        });
        let Rest = science::bodies::rest(Body, "head")?;
        let Paint = science::bodies::decalMaterial("icons/facepaint.png")?;
        let Placement = science::bodies::Pose::at([Rest.Translation[0] + Offset[0], Rest.Translation[1] + Offset[1], Rest.Translation[2] + Offset[2]]);
        science::bodies::decal(Made?.object(), Body, Paint, "head", Placement, Size)
    });
    science::info(&format!("debug plate look: {Label} at {Place:?}: body {}, decal {:?}", Body.is_some(), Painted.map(|Found| Found.name())));
}

pub fn wanted() -> bool {
    std::env::current_exe().ok().and_then(|Exe| Some(Exe.parent()?.join("SCIENCE").join("debug-plate-look.txt"))).map(|File| File.exists()).unwrap_or(false)
}

fn instanceOf(Path: &str, Image: Option<Texture>) -> Option<Object> {
    let Made = Material::find(Path)?.instance()?;
    if let Some(Image) = Image {
        Made.texture("Texture", Image);
    }
    Some(Made.object())
}

fn sample(Mesh: Object, Place: [f64; 3], Look: Option<Object>, Label: &str) {
    let Made = world::meshActorOf(Mesh, Transform::at(Place).scaled([2.0, 2.0, 2.0]));
    if let (Some(Made), Some(Look)) = (Made, Look)
        && let Some(Component) = Made.component("StaticMeshComponent")
    {
        world::setMaterial(Component, 0, Look);
    }
    science::info(&format!("debug plate look: {Label} at {Place:?}: actor {}, material {:?}", Made.is_some(), Look.map(|Found| Found.name())));
}

fn floorDecal(Place: [f64; 3], Look: Option<Object>, Label: &str) {
    let Made = world::spawn(DecalActorClass, Transform::at(Place).rotated(-90.0, 0.0, 0.0));
    let Component = Made.and_then(|Found| Found.component("Decal"));
    if let (Some(Component), Some(Look)) = (Component, Look) {
        Component.set::<[f64; 3]>("DecalSize", [40.0, 40.0, 40.0]);
        Component.set::<f32>("FadeScreenSize", 0.0);
        Component.call("SetDecalMaterial", |Arguments| {
            Arguments.setObject("NewDecalMaterial", Look);
        });
        Component.call("MarkRenderStateDirty", |_| {});
    }
    science::info(&format!("debug plate look: {Label} at {Place:?}: component {}, material {:?}", Component.is_some(), Look.map(|Found| Found.name())));
}

pub fn run() {
    let Some(Me) = player::local() else {
        science::warn("debug plate look: no local player");
        return;
    };
    let Here = Me.position();
    let Floor = Here[2] - 98.0;
    let Mesh = crate::goods::loafMesh();
    let Row = |Side: f64| [Here[0] + 260.0, Here[1] + Side, Floor + 15.0];
    if let Some(Mesh) = Mesh {
        sample(Mesh, Row(-150.0), None, "bread as built");
        sample(Mesh, Row(-50.0), Material::find(DoughMaterial).map(|Found| Found.0), "game dough material");
        sample(Mesh, Row(50.0), instanceOf(DoughMaterial, Some(Texture::Game(GameImage))), "dough copy with a game image");
        sample(Mesh, Row(150.0), instanceOf(DoughMaterial, Some(Texture::Mod("textures/bread.png"))), "dough copy with the mod image");
    }
    floorDecal([Here[0] + 420.0, Here[1] - 90.0, Floor], instanceOf(DecalMaster, Some(Texture::Game(GameImage))), "decal with a game image");
    floorDecal([Here[0] + 420.0, Here[1] + 90.0, Floor], instanceOf(DecalMaster, Some(Texture::Mod("icons/facepaint.png"))), "decal with the mod image");
    listSkins(Me.object());
    if let Some(Asset) = Me.object().getObject("Mesh").and_then(|Found| Found.call("GetSkeletalMeshAsset", |_| {})).and_then(|mut Result| Result.getObject("ReturnValue")) {
        mannequin(Asset, [Here[0] + 160.0, Here[1] - 30.0, Floor], [9.0, 3.5, 6.0], [6.0, 3.0, 3.0], "body with the worn face paint");
        mannequin(Asset, [Here[0] + 160.0, Here[1] + 30.0, Floor], [10.0, 0.0, 12.0], [20.0, 12.0, 12.0], "body with a big face decal");
    }
    paintOwnFace(Me);
    if let Some(Controller) = Me.controller() {
        Controller.call("SetControlRotation", |Arguments| {
            Arguments.set::<[f64; 3]>("NewRotation", [-25.0, 0.0, 0.0]);
        });
    }
    runLater(Duration::from_secs(3), move || {
        let Taken = science::engine::consoleCommand("HighResShot 1");
        science::info(&format!("debug plate look: screenshot asked {Taken}"));
        watchFrom(Me, [Here[0] + 60.0, Here[1], Floor + 170.0], 0.0);
        runLater(Duration::from_secs(3), || {
            let Taken = science::engine::consoleCommand("HighResShot 1");
            science::info(&format!("debug plate look: face screenshot asked {Taken}"));
        });
    });
}
