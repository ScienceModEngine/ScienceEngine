use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use science::{Side, TitleButton};
use science_datatype::{EventCall, PatchMode, patchEvent};
use science_engine::{address, callFunction, classOf, findFunction, findPropertyDeep, installDetour, structSize};
use science_log::{CoreSource, debug as writeDebug, info as writeLog, warn as writeWarn};

static LoadTrampoline: AtomicUsize = AtomicUsize::new(0);
static PathTrampoline: AtomicUsize = AtomicUsize::new(0);
static Blocked: AtomicU32 = AtomicU32::new(0);

const DisabledColor: [f32; 4] = [0.70, 0.004, 0.004, 1.0];
const DisabledHover: [f32; 4] = [1.0, 0.05, 0.05, 1.0];

pub const NoticeTitle: &str = "Hey, mods are disabled";
pub const NoticeBody: &[&str] = &[
    "SCIENCE! replaces the game's built-in mod support. Official mods change the same game systems that SCIENCE! patches, and running both at once can break saves or crash the game.",
    "To prevent that, official mods are switched off while SCIENCE! is installed. They are not deleted and come back when SCIENCE! is removed.",
    "SCIENCE! mods go in SCIENCE/Mods. Press ~ to see which ones are loaded.",
];

fn noteBlocked(What: &str) {
    if Blocked.fetch_add(1, Ordering::Relaxed) == 0 {
        writeLog(&format!("official mods are off while SCIENCE! is installed: blocked {What}"));
    } else {
        writeDebug(&format!("blocked {What}"));
    }
}

unsafe extern "system" fn blockLoad(_Subsystem: usize, _Plugin: usize, _ModId: usize) -> bool {
    noteBlocked("an official mod from loading");
    false
}

unsafe extern "system" fn blockPath(_Subsystem: usize, _Path: usize) {
    noteBlocked("a sideloaded mod path");
}

fn objectAt(Object: usize, Name: &str) -> usize {
    findPropertyDeep(unsafe { classOf(Object) }, Name).map(|Found| unsafe { *((Object + Found.Offset) as *const usize) }).unwrap_or(0)
}

fn setColor(Object: usize, Name: &str, Value: [f32; 4]) -> bool {
    let Some(Found) = findPropertyDeep(unsafe { classOf(Object) }, Name) else { return false };
    unsafe { *((Object + Found.Offset) as *mut [f32; 4]) = Value };
    true
}

fn callPlain(Object: usize, Name: &str) {
    let Function = findFunction(Object, Name);
    if Function == 0 {
        return;
    }
    let mut Params = vec![0u64; unsafe { structSize(Function) } / 8 + 2];
    unsafe { callFunction(Object, Function, Params.as_mut_ptr() as *mut u8) };
}

fn markModsButton(Menu: usize) {
    let Button = objectAt(Menu, "W_MainMenuButton_Mods");
    if Button == 0 {
        writeWarn("official mods: the title screen Mods button was not found");
        return;
    }
    if setColor(Button, "DefaultTextColor", DisabledColor) && setColor(Button, "HoverColor", DisabledHover) {
        callPlain(Button, "OnUnhover");
    }
}

pub fn start(Running: Side) {
    for (Key, Replacement, Slot) in [
        ("UgcLoad", blockLoad as *const () as usize, &LoadTrampoline),
        ("UgcAddFromPath", blockPath as *const () as usize, &PathTrampoline),
    ] {
        let Target = address(Key);
        if Target == 0 {
            writeWarn(&format!("official mods: {Key} is not in this build; official mods may still load"));
            continue;
        }
        if let Err(Problem) = unsafe { installDetour(Target, Replacement, Slot) } {
            writeWarn(&format!("official mods: {Problem}"));
        }
    }
    writeDebug("official mod loading is blocked");
    if Running != Side::Client {
        return;
    }
    patchEvent(
        CoreSource,
        TitleButton::Mods.target(),
        PatchMode::Override(Arc::new(|_: &mut EventCall| {
            crate::ui::showNotice(NoticeTitle, NoticeBody);
        })),
    );
    patchEvent(
        CoreSource,
        "W_MainMenu_Initial_C:Construct",
        PatchMode::Extend(Arc::new(|Call: &mut EventCall| markModsButton(Call.Object))),
    );
    patchEvent(
        CoreSource,
        "W_MainMenu_Master_C:Construct",
        PatchMode::Extend(Arc::new(|Call: &mut EventCall| {
            crate::edition::label(Call.Object);
            crate::lifecycle::titleScreen();
        })),
    );
}
