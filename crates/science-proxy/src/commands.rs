use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use science::engine::Object;
use science::player::{self, CharacterClass, Player};
use science::table::Table;
use science::{items, npcs, status};

const GameSpace: &str = "abiotic";
const MostListed: usize = 40;
const MostGiven: i32 = 9999;
const MostSummoned: usize = 20;
const SummonAhead: f64 = 250.0;
const SummonSpread: f64 = 120.0;
const GodCheck: Duration = Duration::from_secs(1);
const AutoexecFile: &str = "Autoexec.txt";
const AutoexecDelay: Duration = Duration::from_secs(10);
const FrontEnd: [&str; 2] = ["MainMenu", "ServerEntry"];

static Gods: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static Keeping: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Item,
    Entity,
    Effect,
}

impl Kind {
    fn single(self) -> &'static str {
        match self {
            Kind::Item => "item",
            Kind::Entity => "entity",
            Kind::Effect => "effect",
        }
    }

    fn plural(self) -> &'static str {
        match self {
            Kind::Item => "items",
            Kind::Entity => "entities",
            Kind::Effect => "effects",
        }
    }

    fn table(self) -> Option<Table> {
        match self {
            Kind::Item => items::table(),
            Kind::Entity => npcs::table(),
            Kind::Effect => status::table(),
        }
    }

    fn field(self) -> &'static str {
        match self {
            Kind::Item => "ItemName",
            Kind::Entity | Kind::Effect => "DisplayName",
        }
    }

    fn owns(self, Path: &str) -> bool {
        match self {
            Kind::Item => Path.contains("/blueprints/items/"),
            Kind::Entity => Path.contains("dt_npclist"),
            Kind::Effect => Path.contains("dt_buffsdebuffs"),
        }
    }
}

#[derive(Clone)]
pub struct Entry {
    pub Id: String,
    pub Space: String,
    pub Row: String,
    pub Name: String,
    pub Owner: Option<String>,
}

impl Entry {
    fn label(&self) -> String {
        if self.Name.is_empty() { self.Id.clone() } else { format!("{} ({})", self.Name, self.Id) }
    }

    fn short(&self) -> &str {
        self.Id.split_once(':').map(|(_, Name)| Name).unwrap_or(&self.Id)
    }
}

pub fn slug(Text: &str) -> String {
    let mut Out = String::new();
    let mut Gap = false;
    for Letter in Text.chars() {
        if Letter == '\'' {
            continue;
        }
        if Letter.is_ascii_alphanumeric() {
            if Gap && !Out.is_empty() {
                Out.push('-');
            }
            Gap = false;
            Out.push(Letter.to_ascii_lowercase());
        } else {
            Gap = true;
        }
    }
    Out
}

pub fn spaceOf(Owner: &str) -> String {
    let Short = slug(Owner.split_once('.').map(|(_, Rest)| Rest).unwrap_or(Owner));
    if Short.is_empty() { slug(Owner) } else { Short }
}

pub fn entries(Of: Kind) -> Vec<Entry> {
    let Some(Found) = Of.table() else { return Vec::new() };
    let Owners: HashMap<String, String> = science_engine::addedRows().into_iter().filter(|(_, Path, _)| Of.owns(Path)).map(|(Owner, _, Row)| (Row.to_ascii_lowercase(), Owner)).collect();
    let mut Rows = Found.names();
    Rows.sort_by_key(|Row| Row.to_ascii_lowercase());
    let mut Used = HashSet::new();
    let mut List = Vec::with_capacity(Rows.len());
    for Row in Rows {
        let Name = Found.row(&Row).and_then(|Value| Value.getText(Of.field())).unwrap_or_default();
        let Owner = Owners.get(&Row.to_ascii_lowercase()).cloned();
        let Space = Owner.as_deref().map(spaceOf).unwrap_or_else(|| GameSpace.to_string());
        let Choices = [slug(&Name), slug(&Row), Row.to_ascii_lowercase()];
        let Id = Choices.iter().filter(|Choice| !Choice.is_empty()).map(|Choice| format!("{Space}:{Choice}")).find(|Choice| !Used.contains(Choice)).unwrap_or_else(|| format!("{Space}:{}", Row.to_ascii_lowercase()));
        Used.insert(Id.clone());
        List.push(Entry { Id, Space, Row, Name, Owner });
    }
    List
}

pub fn resolve(Of: Kind, Text: &str) -> Result<Entry, String> {
    let Wanted = Text.trim().to_ascii_lowercase();
    let List = entries(Of);
    if let Some(Found) = List.iter().find(|Item| Item.Id == Wanted) {
        return Ok(Found.clone());
    }
    let (Space, Name) = match Wanted.split_once(':') {
        Some((Space, Name)) => (Some(Space.to_string()), Name.to_string()),
        None => (None, Wanted.clone()),
    };
    let Named = slug(&Name);
    let InSpace = |Item: &Entry| match &Space {
        None => true,
        Some(Space) => *Space == Item.Space || Item.Owner.as_deref().is_some_and(|Owner| Owner.eq_ignore_ascii_case(Space)),
    };
    let Matches: Vec<&Entry> = List.iter().filter(|Item| InSpace(Item) && (Item.Row.eq_ignore_ascii_case(&Name) || Item.short() == Named || slug(&Item.Name) == Named)).collect();
    match Matches.as_slice() {
        [One] => Ok((*One).clone()),
        [] => {
            let Close: Vec<String> = List.iter().filter(|Item| !Named.is_empty() && (Item.Id.contains(&Named) || slug(&Item.Name).contains(&Named))).take(6).map(|Item| Item.Id.clone()).collect();
            if Close.is_empty() {
                Err(format!("no {} called {Text} (ids {} lists them)", Of.single(), Of.plural()))
            } else {
                Err(format!("no {} called {Text}; did you mean {}?", Of.single(), Close.join(", ")))
            }
        }
        Several => {
            let Exact: Vec<&&Entry> = Several.iter().filter(|Item| Item.short() == Named).collect();
            if let [One] = Exact.as_slice() {
                return Ok((**One).clone());
            }
            Err(format!("{Text} could be {}; write the full id", Several.iter().take(6).map(|Item| Item.Id.clone()).collect::<Vec<_>>().join(", ")))
        }
    }
}

fn asker(From: Option<u64>) -> Option<Player> {
    match From {
        Some(Client) => {
            let Controller = science_server::clientController(Client);
            (Controller != 0).then(|| Object(Controller)).and_then(|Brain| Brain.getObject("Pawn")).filter(|Pawn| Pawn.isAPath(CharacterClass)).map(Player)
        }
        None => player::local(),
    }
}

fn randomIndex(Count: usize) -> usize {
    let Seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|Found| Found.subsec_nanos() as usize).unwrap_or(0);
    Seed % Count.max(1)
}

fn targets(From: Option<u64>, Text: &str) -> Result<Vec<Player>, String> {
    let Wanted = Text.trim();
    let All = player::all();
    match Wanted.to_ascii_lowercase().as_str() {
        "@s" => asker(From).map(|Found| vec![Found]).ok_or_else(|| "@s means you, and the server console has no player; name one or use @a".to_string()),
        "@p" => asker(From).or_else(|| All.first().copied()).map(|Found| vec![Found]).ok_or_else(|| "no players".to_string()),
        "@a" => {
            if All.is_empty() {
                Err("no players".to_string())
            } else {
                Ok(All)
            }
        }
        "@r" => {
            if All.is_empty() {
                Err("no players".to_string())
            } else {
                Ok(vec![All[randomIndex(All.len())]])
            }
        }
        _ => {
            let Lower = Wanted.to_ascii_lowercase();
            All.iter()
                .copied()
                .find(|Found| Found.name().eq_ignore_ascii_case(Wanted))
                .or_else(|| All.iter().copied().find(|Found| Found.name().to_ascii_lowercase().starts_with(&Lower)))
                .map(|Found| vec![Found])
                .ok_or_else(|| format!("no player called {Wanted}"))
        }
    }
}

fn give(From: Option<u64>, Rest: &str) -> Vec<String> {
    let Parts: Vec<&str> = Rest.split_whitespace().collect();
    if Parts.len() < 2 {
        return vec!["give <targets> <item> [count], for example: give @s abiotic:duct-tape 5".to_string()];
    }
    let Count = match Parts.get(2).map(|Text| Text.parse::<i32>()) {
        None => 1,
        Some(Ok(Number)) if Number > 0 => Number.min(MostGiven),
        Some(_) => return vec![format!("give: {} is not a count", Parts[2])],
    };
    let (Who, Item) = match (targets(From, Parts[0]), resolve(Kind::Item, Parts[1])) {
        (Ok(Who), Ok(Item)) => (Who, Item),
        (Err(Problem), _) | (_, Err(Problem)) => return vec![format!("give: {Problem}")],
    };
    Who.into_iter()
        .map(|Found| {
            let Left = Found.give(&Item.Row, Count);
            let Given = Count - Left;
            if Given <= 0 {
                format!("could not give {} to {}: no room", Item.label(), Found.name())
            } else if Left > 0 {
                format!("gave {Given} {} to {} ({Left} did not fit)", Item.label(), Found.name())
            } else {
                format!("gave {Given} {} to {}", Item.label(), Found.name())
            }
        })
        .collect()
}

fn coordinate(Text: &str, Origin: Option<f64>) -> Result<f64, String> {
    match Text.strip_prefix('~') {
        Some(Offset) => {
            let Base = Origin.ok_or_else(|| "~ needs a player to measure from".to_string())?;
            let Extra = if Offset.is_empty() { 0.0 } else { Offset.parse::<f64>().map_err(|_| format!("{Text} is not a position"))? };
            Ok(Base + Extra)
        }
        None => Text.parse::<f64>().map_err(|_| format!("{Text} is not a position")),
    }
}

fn ahead(Who: Player) -> [f64; 3] {
    let Here = Who.position();
    let Yaw = Who
        .controller()
        .and_then(|Brain| Brain.call("GetControlRotation", |_| {}))
        .and_then(|mut Result| Result.get::<[f64; 3]>("ReturnValue"))
        .map(|Rotation| Rotation[1])
        .unwrap_or(0.0)
        .to_radians();
    [Here[0] + Yaw.cos() * SummonAhead, Here[1] + Yaw.sin() * SummonAhead, Here[2]]
}

fn summon(From: Option<u64>, Rest: &str) -> Vec<String> {
    let Parts: Vec<&str> = Rest.split_whitespace().collect();
    if Parts.is_empty() {
        return vec!["summon <entity> [count] [x y z], for example: summon abiotic:peccary 2 ~ ~ ~".to_string()];
    }
    let Entity = match resolve(Kind::Entity, Parts[0]) {
        Ok(Entity) => Entity,
        Err(Problem) => return vec![format!("summon: {Problem}")],
    };
    let Extra = &Parts[1..];
    let (CountText, Position) = match Extra.len() {
        0 => (None, None),
        1 => (Some(Extra[0]), None),
        3 => (None, Some(&Extra[0..3])),
        4 => (Some(Extra[0]), Some(&Extra[1..4])),
        _ => return vec!["summon: give a count, a position (x y z), or both".to_string()],
    };
    let Count = match CountText.map(|Text| Text.parse::<usize>()) {
        None => 1,
        Some(Ok(Number)) if Number > 0 => Number.min(MostSummoned),
        Some(_) => return vec![format!("summon: {} is not a count", CountText.unwrap_or_default())],
    };
    let Me = asker(From);
    let Origin = Me.map(Player::position);
    let Center = match Position {
        Some(Texts) => {
            let Axes: Result<Vec<f64>, String> = Texts.iter().enumerate().map(|(Axis, Text)| coordinate(Text, Origin.map(|Here| Here[Axis]))).collect();
            match Axes {
                Ok(Axes) => [Axes[0], Axes[1], Axes[2]],
                Err(Problem) => return vec![format!("summon: {Problem}")],
            }
        }
        None => match Me {
            Some(Me) => ahead(Me),
            None => return vec!["summon: the server console has no player; give a position (x y z)".to_string()],
        },
    };
    let mut Made = 0;
    for Index in 0..Count {
        let Angle = Index as f64 * std::f64::consts::TAU / Count as f64;
        let Radius = if Count > 1 { SummonSpread } else { 0.0 };
        let Place = [Center[0] + Angle.cos() * Radius, Center[1] + Angle.sin() * Radius, Center[2]];
        if npcs::spawn(&Entity.Row, Place).is_some() {
            Made += 1;
        }
    }
    vec![format!("summoned {Made} of {Count} {} at {:.0} {:.0} {:.0}", Entity.label(), Center[0], Center[1], Center[2])]
}

fn effect(From: Option<u64>, Rest: &str) -> Vec<String> {
    let Parts: Vec<&str> = Rest.split_whitespace().collect();
    let (Action, Parts) = match Parts.first().map(|Word| Word.to_ascii_lowercase()) {
        Some(Word) if Word == "give" || Word == "clear" => (Word, &Parts[1..]),
        _ => ("give".to_string(), &Parts[..]),
    };
    if Parts.is_empty() || (Action == "give" && Parts.len() < 2) {
        return vec!["effect give <targets> <effect> [seconds] | effect clear <targets> [effect]".to_string()];
    }
    let Who = match targets(From, Parts[0]) {
        Ok(Who) => Who,
        Err(Problem) => return vec![format!("effect: {Problem}")],
    };
    let Chosen = match Parts.get(1).map(|Text| resolve(Kind::Effect, Text)) {
        None => None,
        Some(Ok(Found)) => Some(Found),
        Some(Err(Problem)) => return vec![format!("effect: {Problem}")],
    };
    if Action == "clear" {
        return Who
            .into_iter()
            .map(|Found| {
                let Rows = match &Chosen {
                    Some(One) => vec![One.Row.clone()],
                    None => status::active(Found.object()),
                };
                let Removed = Rows.iter().filter(|Row| status::remove(Found.object(), Row)).count();
                format!("cleared {Removed} effect(s) from {}", Found.name())
            })
            .collect();
    }
    let Some(Chosen) = Chosen else { return vec!["effect give <targets> <effect> [seconds]".to_string()] };
    let Seconds = match Parts.get(2).map(|Text| Text.parse::<f32>()) {
        None => None,
        Some(Ok(Number)) if Number > 0.0 => Some(Number),
        Some(_) => return vec![format!("effect: {} is not a number of seconds", Parts[2])],
    };
    Who.into_iter()
        .map(|Found| {
            let Done = status::apply(Found.object(), &Chosen.Row, Seconds);
            let Length = Seconds.map(|Number| format!(" for {Number} s")).unwrap_or_default();
            if Done { format!("gave {}{Length} to {}", Chosen.label(), Found.name()) } else { format!("could not give {} to {}", Chosen.label(), Found.name()) }
        })
        .collect()
}

fn setGod(Who: Player, On: bool) -> bool {
    if let Ok(mut Known) = Gods.lock() {
        let List = Known.get_or_insert_with(HashSet::new);
        if On {
            List.insert(Who.name());
        } else {
            List.remove(&Who.name());
        }
    }
    if On {
        keepGods();
    }
    Who.object().setBool("Invincible", On)
}

fn keepGods() {
    if Keeping.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(GodCheck);
            let Names: HashSet<String> = Gods.lock().ok().and_then(|Known| Known.clone()).unwrap_or_default();
            if Names.is_empty() {
                Keeping.store(false, Ordering::Release);
                return;
            }
            science_engine::runOnGameThread(move || {
                for Found in player::all() {
                    if Names.contains(&Found.name()) && Found.object().getBool("Invincible") == Some(false) {
                        Found.object().setBool("Invincible", true);
                    }
                }
            });
        }
    });
}

fn god(From: Option<u64>, Rest: &str) -> Vec<String> {
    let Parts: Vec<&str> = Rest.split_whitespace().collect();
    let Mode = |Word: &str| match Word.to_ascii_lowercase().as_str() {
        "on" | "true" | "1" => Some(true),
        "off" | "false" | "0" => Some(false),
        _ => None,
    };
    let (Selector, Wanted) = match Parts.as_slice() {
        [] => ("@s", None),
        [Only] if Mode(Only).is_some() => ("@s", Mode(Only)),
        [Who] => (*Who, None),
        [Who, Choice, ..] => (*Who, Mode(Choice)),
    };
    let Who = match targets(From, Selector) {
        Ok(Who) => Who,
        Err(Problem) => return vec![format!("god: {Problem}")],
    };
    Who.into_iter()
        .map(|Found| {
            let On = Wanted.unwrap_or_else(|| Found.object().getBool("Invincible") != Some(true));
            let Done = setGod(Found, On);
            format!("god mode {} for {}{}", if On { "on" } else { "off" }, Found.name(), if Done { "" } else { " (failed)" })
        })
        .collect()
}

fn ids(Rest: &str) -> Vec<String> {
    let (KindText, Filter) = Rest.split_once(' ').map(|(Kind, Filter)| (Kind, Filter.trim())).unwrap_or((Rest, ""));
    let Of = match KindText.to_ascii_lowercase().as_str() {
        "items" | "item" => Kind::Item,
        "entities" | "entity" | "npcs" | "mobs" => Kind::Entity,
        "effects" | "effect" | "statuses" | "status" => Kind::Effect,
        _ => return vec!["ids <items|entities|effects> [filter], for example: ids items tape".to_string()],
    };
    let Lower = Filter.to_ascii_lowercase();
    let Found: Vec<Entry> = entries(Of).into_iter().filter(|Item| Lower.is_empty() || Item.Id.contains(&Lower) || Item.Name.to_ascii_lowercase().contains(&Lower) || Item.Row.to_ascii_lowercase().contains(&Lower)).collect();
    let mut Lines = vec![format!("{} {}{}", Found.len(), Of.plural(), if Lower.is_empty() { String::new() } else { format!(" matching {Filter}") })];
    Lines.extend(Found.iter().take(MostListed).map(|Item| if Item.Name.is_empty() { Item.Id.clone() } else { format!("{}  {}", Item.Id, Item.Name) }));
    if Found.len() > MostListed {
        Lines.push(format!("... and {} more; add a filter", Found.len() - MostListed));
    }
    Lines
}

pub fn isGameCommand(Command: &str) -> bool {
    matches!(Command, "give" | "summon" | "effect" | "god" | "ids")
}

pub fn handle(From: Option<u64>, Command: &str, Rest: &str) -> Vec<String> {
    match Command {
        "give" => give(From, Rest),
        "summon" => summon(From, Rest),
        "effect" => effect(From, Rest),
        "god" => god(From, Rest),
        "ids" => ids(Rest),
        _ => vec![format!("unknown command {Command}")],
    }
}

fn autoexecLines(File: &Path) -> Vec<String> {
    std::fs::read_to_string(File)
        .map(|Text| Text.lines().map(str::trim).filter(|Line| !Line.is_empty() && !Line.starts_with('#') && !Line.starts_with("//")).map(str::to_string).collect())
        .unwrap_or_default()
}

pub fn start(ScienceDir: &Path) {
    let File: PathBuf = ScienceDir.join(AutoexecFile);
    science_server::watchEvents(
        science_log::CoreSource,
        Arc::new(move |Kind, _, Map| {
            if Kind != science_server::MapLoaded || science_server::netMode() == science_server::ModeDedicated || FrontEnd.iter().any(|Front| Map.eq_ignore_ascii_case(Front)) {
                return;
            }
            let Lines = autoexecLines(&File);
            if Lines.is_empty() {
                return;
            }
            std::thread::spawn(move || {
                std::thread::sleep(AutoexecDelay);
                science_engine::runOnGameThread(move || {
                    for Line in Lines {
                        crate::console::run(&Line);
                    }
                });
            });
        }),
    );
}
