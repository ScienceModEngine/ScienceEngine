use std::env;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

#[derive(Clone, Debug)]
pub struct Found {
    pub Title: String,
    pub Folder: PathBuf,
    pub App: String,
    pub Heroic: bool,
}

fn text(Item: &Value, Keys: &[&str]) -> String {
    Keys.iter().find_map(|Key| Item.get(*Key).and_then(Value::as_str)).unwrap_or_default().to_string()
}

fn launcherManifests() -> Vec<Found> {
    let Base = env::var_os("ProgramData").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\ProgramData"));
    let Folder = Base.join("Epic").join("EpicGamesLauncher").join("Data").join("Manifests");
    let Ok(Entries) = fs::read_dir(Folder) else { return Vec::new() };
    Entries
        .flatten()
        .filter(|Entry| Entry.path().extension().is_some_and(|Extension| Extension.eq_ignore_ascii_case("item")))
        .filter_map(|Entry| serde_json::from_str::<Value>(&fs::read_to_string(Entry.path()).ok()?).ok())
        .map(|Item| Found { Title: text(&Item, &["DisplayName"]), Folder: PathBuf::from(text(&Item, &["InstallLocation"])), App: text(&Item, &["AppName", "MainGameAppName"]), Heroic: false })
        .collect()
}

fn legendaryLists() -> Vec<Found> {
    let Some(Home) = env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
    let Files = [
        Home.join(".config/heroic/legendaryConfig/legendary/installed.json"),
        Home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/legendaryConfig/legendary/installed.json"),
        Home.join(".config/legendary/installed.json"),
    ];
    let mut Result = Vec::new();
    for File in Files {
        let Some(Parsed) = fs::read_to_string(&File).ok().and_then(|Text| serde_json::from_str::<Value>(&Text).ok()) else { continue };
        let Heroic = File.to_string_lossy().contains("heroic");
        for Item in Parsed.as_object().map(|Map| Map.values().cloned().collect::<Vec<_>>()).unwrap_or_default() {
            Result.push(Found { Title: text(&Item, &["title"]), Folder: PathBuf::from(text(&Item, &["install_path"])), App: text(&Item, &["app_name"]), Heroic });
        }
    }
    Result
}

pub fn installs() -> Vec<Found> {
    let mut All = if cfg!(windows) { launcherManifests() } else { legendaryLists() };
    All.retain(|Item| Item.Title.to_ascii_lowercase().contains("abiotic factor") && Item.Folder.is_dir());
    All
}
