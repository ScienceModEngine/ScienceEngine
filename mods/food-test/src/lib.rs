#![allow(non_snake_case, non_upper_case_globals)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use science::{Mod, net, player, scienceMod};

static Joining: AtomicBool = AtomicBool::new(false);

scienceMod! {
    Identity: "science.food-test",
    Name: "Food Test",
    Side: Both,
    Start: start,
}

fn joinAddress() -> Option<String> {
    let Folder = std::env::current_exe().ok()?.parent()?.join("SCIENCE");
    let Text = std::fs::read_to_string(Folder.join("game-test-join.txt")).ok()?;
    Some(Text.trim().to_string()).filter(|Address| !Address.is_empty())
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.onMapLoad(|Map| {
        if net::mode() == net::NetMode::Standalone
            && Map == "MainMenu"
            && let Some(Address) = joinAddress()
            && !Joining.swap(true, Ordering::AcqRel)
        {
            science::engine::consoleCommand(&format!("open {Address}"));
        }
    });
    Science.onMapLoad(|Map| {
        if net::mode() == net::NetMode::Client && Map != "MainMenu" {
            clientReport(30);
        }
    });
    Science.extendEvent("Item_Consumable_Offerable_C:ReceiveBeginPlay", |Event| {
        if let Some(Logic) = Event.object() {
            science::info(&format!("food test: food actor {} began on {:?} at {:?}", Logic.name(), net::mode(), locate(Some(Logic))));
        }
    });
    Science.onJoin(|Target| {
        if net::isServer() {
            giveWhenReady(Target, 120);
        }
    });
    Ok(())
}

const ConsumableClass: &str = "/Game/Blueprints/Items/Consumables/Item_Consumable_Offerable.Item_Consumable_Offerable_C";

fn locate(Found: Option<science::engine::Object>) -> Option<[f64; 3]> {
    Found?.call("K2_GetActorLocation", |_| {})?.get::<[f64; 3]>("ReturnValue")
}

fn viewReport(Who: player::Player) {
    let Controller = Who.controller();
    let Target = Controller.and_then(|Found| Found.call("GetViewTarget", |_| {})).and_then(|mut Result| Result.getObject("ReturnValue"));
    let Camera = Controller.and_then(|Found| Found.getObject("PlayerCameraManager"));
    let CameraAt = Camera.and_then(|Found| Found.call("GetCameraLocation", |_| {})).and_then(|mut Result| Result.get::<[f64; 3]>("ReturnValue"));
    let Logic = Who.object().getObject("ItemInHand_BP");
    let Movement = Who.object().getObject("CharacterMovement");
    let Flags = Movement.map(|Found| (Found.getBool("bIgnoreClientMovementErrorChecksAndCorrection"), Found.getBool("bServerAcceptClientAuthoritativePosition")));
    science::info(&format!(
        "food test view: movement ignore/accept {Flags:?}; pawn {:?}; view target {:?} at {:?}; camera {:?} (client updates {:?}); hand actor {:?} at {:?}",
        Who.position(),
        Target.map(|Found| Found.name()),
        locate(Target),
        CameraAt,
        Camera.and_then(|Found| Found.getBool("bUseClientSideCameraUpdates")),
        Logic.map(|Found| Found.name()),
        locate(Logic)
    ));
}

fn clientReport(Left: u32) {
    science::engine::runLater(Duration::from_secs(2), move || {
        let Loaded = science::engine::Object::find(ConsumableClass).is_some();
        let Me = player::local();
        let Row = Me.and_then(|Found| Found.object().getName("CurrentItemRow"));
        let Logic = Me.and_then(|Found| Found.object().getObject("ItemInHand_BP"));
        science::info(&format!(
            "food test client: consumable class loaded {Loaded}; holding {Row:?}; hand actor {:?}; at {:?}",
            Logic.map(|Found| Found.name()),
            Me.map(|Found| Found.position())
        ));
        if Left == 20
            && let Some(Me) = Me
        {
            for Step in 0..30u64 {
                science::engine::runLater(Duration::from_millis(Step * 50), move || {
                    Me.object().call("AddMovementInput", |Arguments| {
                        Arguments.set::<[f64; 3]>("WorldDirection", [1.0, 0.0, 0.0]);
                        Arguments.set::<f32>("ScaleValue", 1.0);
                        Arguments.setBool("bForce", true);
                    });
                });
            }
            science::info("food test client: walking forward for 1.5 s");
        }
        if Left == 12 {
            science::info(&format!("food test client: screenshot asked {}", science::engine::consoleCommand("HighResShot 1")));
        }
        if Left > 0 {
            clientReport(Left - 1);
        }
    });
}

fn giveWhenReady(Target: net::Client, Tries: u32) {
    science::engine::runLater(Duration::from_secs(3), move || match player::of(Target) {
        Some(Who) => {
            science::engine::runLater(Duration::from_secs(5), move || {
                let Left = Who.give("food_bread", 3) + Who.give("food_chips", 2);
                science::info(&format!("food test: gave {} bread and chips ({Left} left over)", Who.name()));
                science::engine::runLater(Duration::from_secs(2), move || {
                    let Held = Who.hold("food_bread");
                    science::info(&format!("food test: server holds bread for {}: {Held}", Who.name()));
                    for Second in (1..=24u64).step_by(2) {
                        science::engine::runLater(Duration::from_secs(Second), move || viewReport(Who));
                    }
                });
            });
        }
        None if Tries > 0 => giveWhenReady(Target, Tries - 1),
        None => {}
    });
}
