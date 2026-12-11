use std::fs;
use std::path::{Path, PathBuf};

use crate::release::{self, Release};
use crate::{epic, steam};

#[derive(Debug)]
pub struct Kind {
    pub Label: &'static str,
    pub Subdir: &'static str,
    pub Exe: &'static str,
    pub Proxy: &'static str,
    pub Override: &'static str,
    pub App: &'static str,
    pub IsServer: bool,
}

pub const Game: Kind = Kind {
    Label: "Abiotic Factor",
    Subdir: "steamapps/common/AbioticFactor/AbioticFactor/Binaries/Win64",
    Exe: "AbioticFactor-Win64-Shipping.exe",
    Proxy: "dwmapi.dll",
    Override: "dwmapi",
    App: "427410",
    IsServer: false,
};

pub const Server: Kind = Kind {
    Label: "Abiotic Factor Dedicated Server",
    Subdir: "steamapps/common/Abiotic Factor Dedicated Server/AbioticFactor/Binaries/Win64",
    Exe: "AbioticFactorServer-Win64-Shipping.exe",
    Proxy: "dsound.dll",
    Override: "dsound",
    App: "2857200",
    IsServer: true,
};

const Mark: &[u8] = b"SCIENCE! v";
const Folder: &str = "SCIENCE";
const RecordFile: &str = "Installed.txt";
const Staging: &str = "science-new";

#[derive(Clone, Debug)]
pub struct Installed {
    pub Version: Option<String>,
    pub Files: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum State {
    NotInstalled,
    Installed(Installed),
    Foreign(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Store {
    Steam,
    Epic,
    Heroic,
    Folder,
}

#[derive(Clone, Debug)]
pub struct Location {
    pub Kind: &'static Kind,
    pub Folder: PathBuf,
    pub Store: Store,
    pub App: String,
}

impl Store {
    pub fn label(self) -> &'static str {
        match self {
            Store::Steam => "Steam",
            Store::Epic => "Epic Games",
            Store::Heroic => "Epic Games (Heroic)",
            Store::Folder => "folder",
        }
    }
}

pub fn locations() -> Vec<Location> {
    let mut Found: Vec<Location> = Vec::new();
    let mut add = |Made: Location| {
        let Real = fs::canonicalize(&Made.Folder).unwrap_or_else(|_| Made.Folder.clone());
        if !Found.iter().any(|Known| fs::canonicalize(&Known.Folder).unwrap_or_else(|_| Known.Folder.clone()) == Real) {
            Found.push(Made);
        }
    };
    let Libraries = steam::libraries();
    for Chosen in [&Game, &Server] {
        for Library in &Libraries {
            let Dir = Library.join(Chosen.Subdir);
            if Dir.join(Chosen.Exe).is_file() {
                add(Location { Kind: Chosen, Folder: Dir, Store: Store::Steam, App: Chosen.App.to_string() });
            }
        }
    }
    for Item in epic::installs() {
        for Chosen in [&Game, &Server] {
            if let Some(Dir) = resolve(&Item.Folder, Chosen) {
                add(Location { Kind: Chosen, Folder: Dir, Store: if Item.Heroic { Store::Heroic } else { Store::Epic }, App: Item.App.clone() });
            }
        }
    }
    Found
}

pub fn locate(Given: &Path) -> Option<Location> {
    [&Game, &Server].into_iter().find_map(|Chosen| resolve(Given, Chosen).map(|Dir| Location { Kind: Chosen, Folder: Dir, Store: Store::Folder, App: String::new() }))
}

pub fn play(Item: &Location) -> Result<(), String> {
    let Link = match Item.Store {
        Store::Steam => format!("steam://rungameid/{}", Item.App),
        Store::Epic => format!("com.epicgames.launcher://apps/{}?action=launch&silent=true", Item.App),
        Store::Heroic => format!("heroic://launch/legendary/{}", Item.App),
        Store::Folder => return Err("start the game from its launcher".to_string()),
    };
    steam::open(&Link)
}

pub fn overrideValue(Chosen: &Kind) -> String {
    format!("{}=n,b", Chosen.Override)
}

pub fn launchHelp(Item: &Location) -> Option<String> {
    if cfg!(windows) {
        return None;
    }
    let Value = overrideValue(Item.Kind);
    Some(match Item.Store {
        Store::Steam => format!("Steam > {} > Properties > General > Launch Options:", if Item.Kind.IsServer { "Abiotic Factor Dedicated Server" } else { "Abiotic Factor" }),
        Store::Heroic => format!("Heroic > Abiotic Factor > Settings > Advanced > Environment Variables: add WINEDLLOVERRIDES with the value {Value}"),
        Store::Epic | Store::Folder => "Run it under Wine or Proton with this environment variable:".to_string(),
    })
}

pub fn launchText(Item: &Location) -> String {
    match Item.Store {
        Store::Steam => launchLine(Item.Kind),
        _ => format!("WINEDLLOVERRIDES=\"{}\"", overrideValue(Item.Kind)),
    }
}

pub fn resolve(Given: &Path, Chosen: &Kind) -> Option<PathBuf> {
    let Base = if Given.is_file() { Given.parent()?.to_path_buf() } else { Given.to_path_buf() };
    [Base.clone(), Base.join("AbioticFactor").join("Binaries").join("Win64"), Base.join("Binaries").join("Win64")].into_iter().find(|Dir| Dir.join(Chosen.Exe).is_file())
}

pub fn isOurs(File: &Path) -> bool {
    fs::read(File).map(|Bytes| Bytes.windows(Mark.len()).any(|Window| Window == Mark)).unwrap_or(false)
}

fn recordPath(Dir: &Path) -> PathBuf {
    Dir.join(Folder).join(RecordFile)
}

fn readRecord(Dir: &Path) -> Option<Installed> {
    let Text = fs::read_to_string(recordPath(Dir)).ok()?;
    let mut Found = Installed { Version: None, Files: Vec::new() };
    for Line in Text.lines() {
        match Line.split_once('=') {
            Some(("version", Value)) => Found.Version = Some(Value.trim().to_string()),
            Some(("file", Value)) if release::safePath(Value.trim()) => Found.Files.push(Value.trim().to_string()),
            _ => {}
        }
    }
    Some(Found)
}

fn writeRecord(Dir: &Path, Version: &str, Files: &[String]) -> Result<(), String> {
    let mut Text = format!("# written by the SCIENCE! installer\nversion={Version}\n");
    for File in Files {
        Text.push_str(&format!("file={File}\n"));
    }
    fs::create_dir_all(Dir.join(Folder)).map_err(|Problem| Problem.to_string())?;
    fs::write(recordPath(Dir), Text).map_err(|Problem| format!("writing the install record: {Problem}"))
}

pub fn state(Dir: &Path, Chosen: &Kind) -> State {
    let Proxy = Dir.join(Chosen.Proxy);
    let Record = readRecord(Dir);
    if Proxy.exists() {
        if !isOurs(&Proxy) {
            return State::Foreign(Chosen.Proxy.to_string());
        }
        return State::Installed(Record.unwrap_or(Installed { Version: None, Files: vec![Chosen.Proxy.to_string()] }));
    }
    match Record {
        Some(Found) if Found.Files.iter().any(|File| Dir.join(File).exists()) => State::Installed(Found),
        _ => State::NotInstalled,
    }
}

pub fn launchLine(Chosen: &Kind) -> String {
    format!("WINEDLLOVERRIDES=\"{}=n,b\" %command%", Chosen.Override)
}

pub fn launchSet(Item: &Location) -> Option<bool> {
    if cfg!(windows) || Item.Store != Store::Steam {
        return None;
    }
    let Chosen = Item.Kind;
    let Options = steam::launchOptions(Chosen.App);
    if Options.is_empty() {
        return Some(false);
    }
    let Wanted = format!("{}=n", Chosen.Override);
    Some(Options.iter().any(|Line| Line.replace(' ', "").contains(&Wanted)))
}

fn replace(Target: &Path, Bytes: &[u8]) -> Result<(), String> {
    if let Some(Parent) = Target.parent() {
        fs::create_dir_all(Parent).map_err(|Problem| format!("creating {}: {Problem}", Parent.display()))?;
    }
    let Name = Target.file_name().map(|Found| Found.to_string_lossy().to_string()).unwrap_or_default();
    let Temporary = Target.with_file_name(format!("{Name}.{Staging}"));
    fs::write(&Temporary, Bytes).map_err(|Problem| format!("writing {}: {Problem}", Temporary.display()))?;
    fs::rename(&Temporary, Target).map_err(|Problem| {
        let _ = fs::remove_file(&Temporary);
        format!("replacing {} (close the game first): {Problem}", Target.display())
    })
}

pub fn install(Dir: &Path, Chosen: &Kind, Wanted: &Release, report: &dyn Fn(String)) -> Result<String, String> {
    let Placements = Wanted.manifest()?.Files;
    let mut Planned: Vec<(release::Asset, String)> = Vec::new();
    for Placement in Placements {
        let Destination = if Chosen.IsServer { Placement.Server } else { Placement.Game };
        let Some(Destination) = Destination else { continue };
        let Asset = Wanted.asset(&Placement.Asset).ok_or_else(|| format!("release {} is missing {}", Wanted.Tag, Placement.Asset))?;
        Planned.push((Asset.clone(), Destination));
    }
    if Planned.is_empty() {
        return Err(format!("release {} has nothing for the {}", Wanted.Tag, Chosen.Label));
    }
    let Previous = readRecord(Dir).map(|Found| Found.Files).unwrap_or_default();
    for (_, Destination) in &Planned {
        let Target = Dir.join(Destination);
        if Target.exists() && !Previous.contains(Destination) && !isOurs(&Target) {
            return Err(format!("{} belongs to another program; SCIENCE! will not replace it", Target.display()));
        }
    }
    let mut Downloaded = Vec::new();
    for (Asset, Destination) in &Planned {
        report(format!("downloading {} ({:.1} MB)", Asset.Name, Asset.Size as f64 / 1_048_576.0));
        let Bytes = release::download(Asset)?;
        if Destination.to_ascii_lowercase().ends_with(".dll") && !Bytes.starts_with(b"MZ") {
            return Err(format!("{} is not a Windows DLL; nothing was changed", Asset.Name));
        }
        Downloaded.push((Destination.clone(), Bytes));
    }
    for (Destination, Bytes) in &Downloaded {
        replace(&Dir.join(Destination), Bytes)?;
        report(format!("placed {Destination}"));
    }
    let Files: Vec<String> = Downloaded.iter().map(|(Destination, _)| Destination.clone()).collect();
    for Old in Previous.iter().filter(|Old| !Files.contains(Old)) {
        let _ = fs::remove_file(Dir.join(Old));
    }
    fs::create_dir_all(Dir.join(Folder).join("Mods")).map_err(|Problem| Problem.to_string())?;
    writeRecord(Dir, Wanted.version(), &Files)?;
    Ok(format!("SCIENCE! {} is installed for the {}", Wanted.version(), Chosen.Label))
}

pub fn uninstall(Dir: &Path, Chosen: &Kind, Everything: bool) -> Result<String, String> {
    let Files = match state(Dir, Chosen) {
        State::Foreign(File) => return Err(format!("{File} belongs to another program; leaving it alone")),
        State::NotInstalled if !Everything => return Ok(format!("SCIENCE! is not installed for the {}", Chosen.Label)),
        State::NotInstalled => Vec::new(),
        State::Installed(Found) => Found.Files,
    };
    for File in &Files {
        let Target = Dir.join(File);
        if Target.exists() {
            fs::remove_file(&Target).map_err(|Problem| format!("removing {} (close the game first): {Problem}", Target.display()))?;
        }
    }
    let _ = fs::remove_file(recordPath(Dir));
    if Everything && Dir.join(Folder).exists() {
        fs::remove_dir_all(Dir.join(Folder)).map_err(|Problem| format!("removing the SCIENCE folder: {Problem}"))?;
        return Ok(format!("SCIENCE! and its folder (mods, settings, logs) are removed from the {}", Chosen.Label));
    }
    Ok(format!("SCIENCE! is removed from the {}; mods, settings and logs stay in {}", Chosen.Label, Dir.join(Folder).display()))
}
