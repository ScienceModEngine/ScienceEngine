use std::fs;
use std::path::Path;

use science_log::{debug as writeDebug, info as writeLog};

const SettingsText: &str = "; SCIENCE! settings. Values are true or false.
[Settings]
; Show the SCIENCE! loader screen while mods register, before the game starts.
LoaderScreen=true
; Skip the startup movies (engine and studio logos). Faster for testing.
SkipIntro=false
; Open the console as soon as the game starts.
ConsoleOnStart=false
; Show the \"mods are disabled\" note at start, to check its layout.
PreviewModsNotice=false
; Servers and hosted worlds: let players without SCIENCE! join (they are refused by default).
AllowPlayersWithoutScience=false
";

pub const LoadOrderHeader: &str = "; SCIENCE! mod load order.
; Mods start from top to bottom. A mod always starts after the mods it depends on.
; Set a mod to off to keep it installed without loading it.
; New mods are added at the end when the game starts.
[LoadOrder]
";

const ReadmeText: &str = "SCIENCE! files

Mods/           SCIENCE! mod DLLs. One file per mod, or Mods/<name>/<name>.dll.
LoadOrder.ini   The order mods start in, and which mods are on or off.
Settings.ini    Loader settings.
Keybinds.ini    SCIENCE! keybinds. Also editable in the game's keybind settings.
SCIENCE.log     The log of the last run.
Crashes/        Crash reports.
Symbols-*.txt   Cached engine addresses for this game build. Safe to delete.
";

pub fn prepare(ScienceDir: &Path) {
    let FirstRun = !ScienceDir.join("Settings.ini").exists();
    let _ = fs::create_dir_all(ScienceDir.join("Mods"));
    let mut Created: Vec<&str> = Vec::new();
    for (Name, Text) in [("Settings.ini", SettingsText), ("LoadOrder.ini", LoadOrderHeader), ("README.txt", ReadmeText)] {
        let Target = ScienceDir.join(Name);
        if !Target.exists() && fs::write(&Target, Text).is_ok() {
            Created.push(Name);
        }
    }
    if FirstRun {
        writeLog(&format!("first run: created the SCIENCE folder ({})", Created.join(", ")));
    } else if !Created.is_empty() {
        writeDebug(&format!("created missing SCIENCE files: {}", Created.join(", ")));
    }
}
