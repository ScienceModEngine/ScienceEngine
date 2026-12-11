use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};

use science::Key;
use science_log::{debug as writeDebug, info as writeLog, withSource};

use crate::window::isDown;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Chord {
    pub Key: Key,
    pub Ctrl: bool,
    pub Shift: bool,
    pub Alt: bool,
}

impl Chord {
    pub const fn plain(Key: Key) -> Chord {
        Chord { Key, Ctrl: false, Shift: false, Alt: false }
    }

    pub fn parse(Text: &str) -> Option<Chord> {
        let mut Found = Chord::plain(Key::Tilde);
        let mut Main: Option<Key> = None;
        for Part in Text.split('+').map(str::trim).filter(|Part| !Part.is_empty()) {
            match Part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => Found.Ctrl = true,
                "shift" => Found.Shift = true,
                "alt" => Found.Alt = true,
                _ => Main = Some(Key::fromName(Part)?),
            }
        }
        Found.Key = Main?;
        Some(Found)
    }

    pub fn describe(&self) -> String {
        let mut Parts: Vec<&str> = Vec::new();
        if self.Ctrl {
            Parts.push("Ctrl");
        }
        if self.Shift {
            Parts.push("Shift");
        }
        if self.Alt {
            Parts.push("Alt");
        }
        Parts.push(self.Key.name());
        Parts.join("+")
    }

    fn held(&self) -> bool {
        (!self.Ctrl || isDown(Key::LeftControl) || isDown(Key::RightControl))
            && (!self.Shift || isDown(Key::LeftShift) || isDown(Key::RightShift))
            && (!self.Alt || isDown(Key::LeftAlt) || isDown(Key::RightAlt))
    }
}

#[derive(Clone)]
pub struct Keybind {
    pub Source: String,
    pub Name: String,
    pub Section: String,
    pub Default: Chord,
    pub Current: Chord,
    pub Bound: bool,
    Run: Arc<dyn Fn() + Send + Sync>,
}

impl Keybind {
    pub fn fullName(&self) -> String {
        format!("{}.{}", self.Source, self.Name)
    }
}

static Binds: RwLock<Vec<Keybind>> = RwLock::new(Vec::new());
static Saved: RwLock<Vec<(String, String)>> = RwLock::new(Vec::new());
static ConfigPath: OnceLock<PathBuf> = OnceLock::new();

pub fn setConfigFolder(Folder: &Path) {
    let PathFound = Folder.join("Keybinds.ini");
    let Entries: Vec<(String, String)> = fs::read_to_string(&PathFound)
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|Line| !Line.starts_with(';') && !Line.starts_with('['))
        .filter_map(|Line| Line.split_once('=').map(|(Name, Value)| (Name.trim().to_string(), Value.trim().to_string())))
        .collect();
    if let Ok(mut Current) = Saved.write() {
        *Current = Entries;
    }
    let _ = ConfigPath.set(PathFound);
}

fn savedChord(FullName: &str) -> Option<Option<Chord>> {
    let Entries = Saved.read().ok()?;
    let (_, Value) = Entries.iter().find(|(Name, _)| Name == FullName)?;
    if Value.eq_ignore_ascii_case("none") || Value.is_empty() { Some(None) } else { Chord::parse(Value).map(Some) }
}

fn save() {
    let Some(PathFound) = ConfigPath.get() else { return };
    let mut Text = String::from("; SCIENCE! keybinds: <mod>.<name>=<chord>, for example Ctrl+Shift+K. Keys use Unreal key names.\n[Keybinds]\n");
    if let Ok(List) = Binds.read() {
        for Bind in List.iter() {
            Text.push_str(&format!("{}={}\n", Bind.fullName(), if Bind.Bound { Bind.Current.describe() } else { "None".to_string() }));
        }
    }
    let _ = fs::write(PathFound, Text);
}

pub fn addKeybind(Source: &str, Name: &str, Section: &str, Default: Chord, Run: Arc<dyn Fn() + Send + Sync>) -> Chord {
    let FullName = format!("{Source}.{Name}");
    let (Current, Bound) = match savedChord(&FullName) {
        Some(Some(Stored)) => (Stored, true),
        Some(None) => (Default, false),
        None => (Default, true),
    };
    if let Ok(mut List) = Binds.write() {
        List.retain(|Existing| Existing.fullName() != FullName);
        List.push(Keybind { Source: Source.to_string(), Name: Name.to_string(), Section: Section.to_string(), Default, Current, Bound, Run });
    }
    save();
    writeDebug(&format!("keybind {FullName} = {}", if Bound { Current.describe() } else { "unbound".to_string() }));
    crate::gamemenu::keybindsChanged();
    Current
}

pub(crate) fn applyGameBinding(FullName: &str, Chosen: Option<Chord>) {
    let mut Changed = false;
    if let Ok(mut List) = Binds.write() {
        for Bind in List.iter_mut().filter(|Bind| Bind.fullName() == FullName) {
            let Bound = Chosen.is_some();
            let Current = Chosen.unwrap_or(Bind.Current);
            if Bind.Bound != Bound || Bind.Current != Current {
                Bind.Bound = Bound;
                Bind.Current = Current;
                Changed = true;
            }
        }
    }
    if Changed {
        save();
        writeLog(&format!("keybind {FullName} = {} (from the game's keybind menu)", Chosen.map(|Chord| Chord.describe()).unwrap_or_else(|| "unbound".to_string())));
    }
}

pub fn rebind(Name: &str, Wanted: Chord) -> bool {
    let mut Changed = false;
    if let Ok(mut List) = Binds.write() {
        for Bind in List.iter_mut().filter(|Bind| Bind.fullName().eq_ignore_ascii_case(Name) || Bind.Name.eq_ignore_ascii_case(Name)) {
            Bind.Current = Wanted;
            Bind.Bound = true;
            Changed = true;
        }
    }
    if Changed {
        save();
        crate::gamemenu::keybindsChanged();
    }
    Changed
}

pub fn keybindList() -> Vec<Keybind> {
    Binds.read().map(|List| List.clone()).unwrap_or_default()
}

pub(crate) fn fireKeybinds(Pressed: Key, OnlyCore: bool) -> bool {
    let Matches: Vec<(String, Arc<dyn Fn() + Send + Sync>)> = Binds
        .read()
        .map(|List| {
            List.iter()
                .filter(|Bind| Bind.Bound && Bind.Current.Key == Pressed && Bind.Current.held() && (!OnlyCore || Bind.Source == science_log::CoreSource))
                .map(|Bind| (Bind.Source.clone(), Bind.Run.clone()))
                .collect()
        })
        .unwrap_or_default();
    for (Source, Run) in &Matches {
        withSource(Source, || Run());
    }
    !Matches.is_empty()
}
