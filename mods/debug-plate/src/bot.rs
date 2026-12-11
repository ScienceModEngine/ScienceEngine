use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use science::bots;
use science::player::Player;

use crate::{PlateTop, armor, at, knife};

const BotName: &str = "Debug Bot";
const Gear: [&str; 5] = [armor::DebugHelmet, "science_debug_vest", "science_debug_pants", "science_debug_backpack", crate::goods::FacePaint];
const PathA: [f64; 3] = [300.0, 250.0, PlateTop + 100.0];
const PathB: [f64; 3] = [-300.0, 250.0, PlateTop + 100.0];

static Walking: AtomicBool = AtomicBool::new(false);
static Leg: AtomicU64 = AtomicU64::new(0);

fn walk() {
    if Walking.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        while Walking.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_secs(4));
            science::engine::runOnGameThread(|| match bots::named(BotName) {
                Some(Found) => {
                    let Target = if Leg.fetch_add(1, Ordering::Relaxed) % 2 == 0 { PathB } else { PathA };
                    Found.moveTo(at(Target));
                }
                None => Walking.store(false, Ordering::Release),
            });
        }
    });
}

pub fn toggle(Presser: Player) {
    if let Some(Found) = bots::named(BotName) {
        Walking.store(false, Ordering::Release);
        Found.remove();
        science::info("debug plate: the fake player left");
        return;
    }
    let Some(Made) = bots::spawn(BotName, at(PathA), 180.0) else {
        science::warn("debug plate: the fake player could not be spawned");
        return;
    };
    science::engine::runLater(Duration::from_secs(1), move || {
        let Worn = Made.wear(&Gear);
        let Holding = Made.hold(knife::CubeKnife);
        science::engine::runLater(Duration::from_secs(2), move || {
            science::info(&format!(
                "debug plate: fake player for {} wears {Worn} piece(s) {:?}, holding {Holding} (hotbar slot {:?})",
                Presser.name(),
                Made.player().equipment(),
                Made.player().hotbarSlot(knife::CubeKnife)
            ));
        });
        walk();
    });
}
