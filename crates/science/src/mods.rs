use crate::engine::readText;
use crate::link;
use crate::net::Client;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModState {
    Loaded,
    Starting,
    Skipped(String),
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModEntry {
    pub Identity: String,
    pub Name: String,
    pub Version: String,
    pub Side: String,
    pub State: ModState,
}

impl ModEntry {
    pub fn isLoaded(&self) -> bool {
        self.State == ModState::Loaded
    }
}

fn entryOf(Line: &str) -> Option<ModEntry> {
    let mut Parts = Line.split('\t');
    let Identity = Parts.next()?.to_string();
    let Name = Parts.next().unwrap_or_default().to_string();
    let Version = Parts.next().unwrap_or_default().to_string();
    let Side = Parts.next().unwrap_or_default().to_string();
    let State = Parts.next().unwrap_or_default();
    let Detail = Parts.next().unwrap_or_default().to_string();
    let State = match State {
        "loaded" => ModState::Loaded,
        "starting" => ModState::Starting,
        "skipped" => ModState::Skipped(Detail),
        _ => ModState::Failed(Detail),
    };
    (!Identity.is_empty()).then_some(ModEntry { Identity, Name, Version, Side, State })
}

pub fn installed() -> Vec<ModEntry> {
    let Some(Link) = link() else { return Vec::new() };
    let Text = readText(|Out, Capacity| unsafe { (Link.Table.modList)(Out, Capacity) });
    Text.lines().filter_map(entryOf).collect()
}

pub fn loaded() -> Vec<ModEntry> {
    installed().into_iter().filter(ModEntry::isLoaded).collect()
}

pub fn find(Identity: &str) -> Option<ModEntry> {
    installed().into_iter().find(|Entry| Entry.Identity.eq_ignore_ascii_case(Identity))
}

pub fn isLoaded(Identity: &str) -> bool {
    find(Identity).is_some_and(|Entry| Entry.isLoaded())
}

pub fn version(Identity: &str) -> Option<String> {
    find(Identity).filter(ModEntry::isLoaded).map(|Entry| Entry.Version)
}

pub fn onServer() -> Option<Vec<(String, String)>> {
    crate::net::serverMods()
}

pub fn serverHas(Identity: &str) -> bool {
    onServer().is_some_and(|List| List.iter().any(|(Found, _)| Found.eq_ignore_ascii_case(Identity)))
}

pub fn ofPlayer(Who: Client) -> Vec<(String, String)> {
    Who.mods()
}

pub fn playerHas(Who: Client, Identity: &str) -> bool {
    ofPlayer(Who).iter().any(|(Found, _)| Found.eq_ignore_ascii_case(Identity))
}
