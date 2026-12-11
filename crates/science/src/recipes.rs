use std::sync::Mutex;
use std::time::Duration;

use crate::player::Player;
use crate::table::{Table, Value};

pub const RecipeTable: &str = "/Game/Blueprints/DataTables/DT_Recipes.DT_Recipes";
const GrantDelays: [u64; 4] = [2, 6, 15, 40];

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Category {
    Uncategorized = 0,
    Resource = 1,
    Health = 2,
    Food = 3,
    Weapon = 4,
    Gear = 5,
    Electricity = 6,
    Construction = 7,
    Farming = 8,
    Travel = 9,
    Defense = 10,
    Tools = 11,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Research {
    None = 0,
    Medium = 1,
    Hard = 2,
}

#[derive(Clone, Debug)]
pub struct Recipe {
    pub Name: String,
    pub Item: String,
    pub Count: i32,
    pub Ingredients: Vec<(String, i32)>,
    pub Benches: Vec<String>,
    pub Seconds: f64,
    pub Category: Category,
    pub Research: Research,
    pub DecoyItems: Vec<String>,
    pub UnlockByPickup: bool,
    pub BenchUpgrades: Vec<(String, String)>,
}

impl Recipe {
    pub fn new(Name: &str, Item: &str) -> Recipe {
        Recipe {
            Name: Name.to_string(),
            Item: Item.to_string(),
            Count: 1,
            Ingredients: Vec::new(),
            Benches: Vec::new(),
            Seconds: 1.0,
            Category: Category::Uncategorized,
            Research: Research::None,
            DecoyItems: Vec::new(),
            UnlockByPickup: true,
            BenchUpgrades: Vec::new(),
        }
    }

    pub fn makes(mut self, Count: i32) -> Self {
        self.Count = Count.max(1);
        self
    }

    pub fn needs(mut self, Item: &str, Count: i32) -> Self {
        self.Ingredients.push((Item.to_string(), Count.max(1)));
        self
    }

    pub fn bench(mut self, Item: &str) -> Self {
        self.Benches.push(Item.to_string());
        self
    }

    pub fn benchUpgrade(mut self, Bench: &str, Upgrade: &str) -> Self {
        self.BenchUpgrades.push((Bench.to_string(), Upgrade.to_string()));
        self
    }

    pub fn seconds(mut self, Value: f64) -> Self {
        self.Seconds = Value.max(0.0);
        self
    }

    pub fn category(mut self, Value: Category) -> Self {
        self.Category = Value;
        self
    }

    pub fn research(mut self, Value: Research, Decoys: &[&str]) -> Self {
        self.Research = Value;
        self.DecoyItems = Decoys.iter().map(|Item| Item.to_string()).collect();
        self
    }

    pub fn idea(mut self, Difficulty: Research) -> Self {
        self.Research = Difficulty;
        self
    }

    pub fn tryItems(mut self, Items: &[&str]) -> Self {
        self.DecoyItems = Items.iter().map(|Item| Item.to_string()).collect();
        self
    }

    pub fn unlockOnPickup(mut self, On: bool) -> Self {
        self.UnlockByPickup = On;
        self
    }

    pub fn manualUnlock(mut self) -> Self {
        self.UnlockByPickup = false;
        self
    }
}

pub fn table() -> Option<Table> {
    Table::find(RecipeTable)
}

pub fn all() -> Vec<String> {
    table().map(|Found| Found.names()).unwrap_or_default()
}

pub fn exists(Name: &str) -> bool {
    table().map(|Found| Found.has(Name)).unwrap_or(false)
}

pub fn row(Name: &str) -> Option<Value> {
    table()?.row(Name)
}

pub fn producing(Item: &str) -> Vec<String> {
    let Some(Found) = table() else { return Vec::new() };
    Found.names().into_iter().filter(|Name| Found.row(Name).and_then(|Row| Row.rowName("ItemToCreate")).is_some_and(|Made| Made.eq_ignore_ascii_case(Item))).collect()
}

pub fn remove(Name: &str) -> bool {
    table().map(|Found| Found.remove(Name)).unwrap_or(false)
}

fn fillHandles(Row: &mut Value, Field: &str, Items: &[String]) -> bool {
    let Some(mut List) = Row.list(Field) else { return false };
    if !List.resize(Items.len()) {
        return false;
    }
    for (Index, Item) in Items.iter().enumerate() {
        if let Some(mut Handle) = List.element(Index) {
            Handle.setName("RowName", Item);
        }
    }
    true
}

pub fn add(Wanted: &Recipe) -> bool {
    let Some(Found) = table() else { return false };
    let Some(mut Row) = Found.newRow() else { return false };
    if !crate::items::exists(&Wanted.Item) {
        crate::warn(&format!("recipe {}: item {} does not exist", Wanted.Name, Wanted.Item));
        return false;
    }
    Row.setRowName("ItemToCreate", &Wanted.Item);
    Row.set::<i32>("CountToCreate", Wanted.Count);
    Row.set::<u8>("Category", Wanted.Category as u8);
    Row.set::<f64>("CraftDuration", Wanted.Seconds);
    Row.setBool("NotUnlockableByPickup", !Wanted.UnlockByPickup);
    if let Some(mut Inputs) = Row.list("RecipeItems") {
        if !Inputs.resize(Wanted.Ingredients.len()) {
            return false;
        }
        for (Index, (Item, Count)) in Wanted.Ingredients.iter().enumerate() {
            let Some(mut Input) = Inputs.element(Index) else { continue };
            if let Some(mut Handle) = Input.field("Item") {
                Handle.setName("RowName", Item);
                Handle.set::<u8>("Table", if crate::items::isSubstitute(Item) { 1 } else { 0 });
            }
            Input.set::<i32>("Count", *Count);
        }
    }
    let mut Benches = Wanted.Benches.clone();
    for (Bench, Upgrade) in &Wanted.BenchUpgrades {
        match crate::benches::gateRow(Bench, Upgrade) {
            Some(Gate) => Benches.push(Gate),
            None => return false,
        }
    }
    fillHandles(&mut Row, "BenchesRequired", &Benches);
    if let Some(mut Study) = Row.field("ResearchData") {
        Study.set::<u8>("MinigameDifficulty", Wanted.Research as u8);
        fillHandles(&mut Study, "FakeItems", &Wanted.DecoyItems);
    }
    Found.add(&Wanted.Name, &Row)
}

static Defaults: Mutex<Vec<String>> = Mutex::new(Vec::new());
static Watching: Mutex<bool> = Mutex::new(false);

pub fn defaults() -> Vec<String> {
    Defaults.lock().map(|List| List.clone()).unwrap_or_default()
}

pub fn grantAll(Target: Player) -> usize {
    defaults().iter().filter(|Name| Target.learnRecipe(Name)).count()
}

fn grantEveryone() {
    if !crate::net::isServer() {
        return;
    }
    for Target in crate::player::all() {
        grantAll(Target);
    }
}

pub fn knownByDefault(Name: &str) -> bool {
    let Ok(mut List) = Defaults.lock() else { return false };
    if !List.iter().any(|Known| Known.eq_ignore_ascii_case(Name)) {
        List.push(Name.to_string());
    }
    drop(List);
    let Ok(mut Started) = Watching.lock() else { return false };
    if !*Started {
        *Started = true;
        let Some(Link) = crate::link() else { return false };
        let Owner = crate::Mod { Handle: Link.Handle };
        Owner.onJoin(|_| {
            for Delay in GrantDelays {
                crate::engine::runLater(Duration::from_secs(Delay), grantEveryone);
            }
        });
        Owner.onLoad(|_| {
            for Delay in GrantDelays {
                crate::engine::runLater(Duration::from_secs(Delay), grantEveryone);
            }
        });
    }
    true
}
