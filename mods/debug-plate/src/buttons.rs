use std::sync::OnceLock;

use science::interact::{self, Structure};
use science::net::Channel;
use science::player::Player;
use science::world::Transform;
use science::{Mod, net};

use crate::{PlateTop, animated, armor, at, bot, critter, cube, goods, joke, knife, network, robot, shaders, tour};

const ConsoleModel: &str = "models/console.obj";
const Spacing: f64 = 190.0;
const PerRow: usize = 6;
const FirstRow: f64 = -600.0;
const RowGap: f64 = -200.0;

static ToPresser: OnceLock<Channel> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    Knife,
    Hammer,
    Cube,
    Leyak,
    Camera,
    Armor,
    Robot,
    ShaderUi,
    ShadedModels,
    Network,
    Animated,
    Idea,
    Bot,
    Effects,
    Critter,
}

struct Button {
    Test: Test,
    Row: &'static str,
    Label: &'static str,
    Detail: &'static str,
}

const Buttons: [Button; 15] = [
    Button { Test: Test::Knife, Row: "science_debug_button_knife", Label: "Cube knife", Detail: "Gives you the Debug Cube Knife, a custom OBJ model that harvests like a knife." },
    Button { Test: Test::Hammer, Row: "science_debug_button_hammer", Label: "Debug hammer", Detail: "Gives you the Debug Hammer." },
    Button { Test: Test::Cube, Row: "science_debug_button_cube", Label: "Breakable cube", Detail: "Puts a fresh breakable cube on the plate. It cracks as it takes damage." },
    Button { Test: Test::Leyak, Row: "science_debug_button_leyak", Label: "Leyak joke", Detail: "Calls the zipping Leyak, or sends it away." },
    Button { Test: Test::Camera, Row: "science_debug_button_camera", Label: "Camera tour", Detail: "Flies your camera around the cube and gives it back." },
    Button { Test: Test::Armor, Row: "science_debug_button_armor", Label: "Armor test", Detail: "Lays out debug gear for every slot and the game's own pieces beside it." },
    Button { Test: Test::Robot, Row: "science_debug_button_robot", Label: "Robot entity", Detail: "Calls a custom creature drawn with a custom OBJ model, or sends it away." },
    Button { Test: Test::ShaderUi, Row: "science_debug_button_shader_ui", Label: "Shader UI", Detail: "Cycles the shader test panel, then the CRT screen effect, then off." },
    Button { Test: Test::ShadedModels, Row: "science_debug_button_shaded_models", Label: "Shaded models", Detail: "Puts models painted with live shaders on the plate, or takes them away." },
    Button { Test: Test::Network, Row: "science_debug_button_network", Label: "Network ping", Detail: "Times a round trip to the server and counts presses in the save data." },
    Button { Test: Test::Effects, Row: "science_debug_button_effects", Label: "Item effects", Detail: "Lays out bread, a spring snack, a feather, a lucky rock, a speed pipe, moon boots and face paint, and gives you three loaves." },
    Button { Test: Test::Bot, Row: "science_debug_button_bot", Label: "Fake player", Detail: "A server-run player wearing the debug gear and holding the cube knife, walking on the plate. Press again to remove it." },
    Button { Test: Test::Idea, Row: "science_debug_button_idea", Label: "Idea test", Detail: "Gives you the Debug Charm idea. Open crafting to invent it: scrap metal, duct tape and a knife, with a bandage, a pipe and a headlamp to try." },
    Button { Test: Test::Critter, Row: "science_debug_button_critter", Label: "Critter", Detail: "A small creature with its own model and animations. It runs away when you get close. Press up to four times for more critters, a fifth time to clear them." },
    Button { Test: Test::Animated, Row: "science_debug_button_animated", Label: "Animated cube", Detail: "A cube with its own skeleton and animations from a glTF file. Press again to change clip, again to remove it." },
];

fn keyOf(Found: &Button) -> String {
    format!("science.debug-plate.{}", Found.Row.trim_start_matches("science_debug_button_"))
}

pub fn define() {
    for Found in &Buttons {
        let Which = Found.Test;
        interact::define(&keyOf(Found), Found.Label).model(ConsoleModel).onPress(move |Presser, _| press(Which, Presser)).register();
    }
}

pub fn consoleOf(Which: Test) -> Option<Structure> {
    let Found = Buttons.iter().find(|Found| Found.Test == Which)?;
    interact::placed(&keyOf(Found)).first().copied()
}

pub fn place() {
    if !net::isServer() {
        return;
    }
    let mut Placed = 0;
    for (Index, Found) in Buttons.iter().enumerate() {
        interact::removeAll(&keyOf(Found));
        let (Line, Column) = (Index / PerRow, Index % PerRow);
        let InLine = (Buttons.len() - Line * PerRow).min(PerRow) as f64;
        let Spot = at([(Column as f64 - (InLine - 1.0) / 2.0) * Spacing, FirstRow + Line as f64 * RowGap, PlateTop]);
        if interact::place(&keyOf(Found), Transform::at(Spot).rotated(0.0, 90.0, 0.0)).is_some() {
            Placed += 1;
        }
    }
    science::info(&format!("debug plate: {Placed} test console(s) placed"));
}

fn screenName(Which: Test) -> &'static str {
    match Which {
        Test::Camera => "camera",
        Test::ShaderUi => "shader-ui",
        Test::ShadedModels => "shaded-models",
        Test::Animated => "animated",
        _ => "",
    }
}

fn runOnScreen(Name: &str) {
    if let Some(Text) = Name.strip_prefix("notice:") {
        crate::notice(Text);
        return;
    }
    match Name {
        "camera" => tour::cameraTour(),
        "shader-ui" => shaders::cycleUi(),
        "shaded-models" => shaders::toggleModels(),
        "animated" => animated::cycle(),
        Other => science::warn(&format!("debug plate: unknown screen test {Other}")),
    }
}

fn onPresserScreen(Presser: Player, Which: Test) {
    showOn(Presser, screenName(Which));
}

fn showOn(Presser: Player, Name: &str) {
    if Presser.isLocal() || net::mode() == net::NetMode::Standalone {
        runOnScreen(Name);
        return;
    }
    match (Presser.client(), ToPresser.get()) {
        (Some(Target), Some(Lane)) => {
            Lane.toClient(Target, Name.as_bytes());
        }
        _ => science::warn(&format!("debug plate: no way to reach {}'s screen", Presser.name())),
    }
}

fn onEveryScreen(Name: &str) {
    if let Some(Lane) = ToPresser.get() {
        Lane.toEveryone(Name.as_bytes());
    }
    if net::mode() != net::NetMode::DedicatedServer && net::mode() != net::NetMode::Client {
        runOnScreen(Name);
    }
}

pub fn tell(Presser: Player, Text: &str) {
    showOn(Presser, &format!("notice:{Text}"));
}

pub fn press(Which: Test, Presser: Player) {
    science::info(&format!("debug plate: {} pressed {:?}", Presser.name(), Which));
    if let Some(Found) = Buttons.iter().find(|Found| Found.Test == Which) {
        showOn(Presser, &format!("notice:{}: {}", Found.Label, Found.Detail));
    }
    match Which {
        Test::Knife => knife::giveKnife(Presser),
        Test::Hammer => knife::giveHammer(Presser),
        Test::Cube => cube::reset(),
        Test::Leyak => joke::toggle(Presser),
        Test::Armor => armor::layOut(Presser),
        Test::Robot => robot::toggle(Presser),
        Test::Network => network::ping(Presser),
        Test::Camera | Test::ShaderUi | Test::ShadedModels => onPresserScreen(Presser, Which),
        Test::Animated => onEveryScreen("animated"),
        Test::Idea => armor::giveIdea(Presser),
        Test::Bot => bot::toggle(Presser),
        Test::Effects => goods::layOut(Presser),
        Test::Critter => critter::press(Presser),
    }
}

pub fn start(Science: &Mod) {
    define();
    let _ = ToPresser.set(Science.channel("screen"));
    Science.channel("screen").onClient(|Data| runOnScreen(&String::from_utf8_lossy(Data)));
}

pub fn pressKnifeConsole() {
    let (Some(Me), Some(Console)) = (science::player::local(), consoleOf(Test::Knife)) else {
        science::warn("debug plate test: no knife console or no player to press it");
        return;
    };
    let Mesh = Console.actor().object().getObject("ButtonMesh");
    let Sent = Me.object().call("Request_InteractA", |Arguments| {
        Arguments.setObject("Object", Console.actor().object());
        if let Some(Found) = Mesh {
            Arguments.setObject("HitComponent", Found);
        }
        Arguments.setBool("HoldInteraction", false);
    });
    let Looking = Me.object().getObject("BestInteractable_InteractA").map(|Found| Found.name());
    science::info(&format!("debug plate test: pressed the knife console through the game's interaction: sent {}, looking at {Looking:?}", Sent.is_some()));
}
