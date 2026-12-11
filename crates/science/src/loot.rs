use crate::table::{Table, Value};

pub const SalvageTable: &str = "/Game/Blueprints/DataTables/DT_Salvage.DT_Salvage";

#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub Item: String,
    pub Min: i32,
    pub Max: i32,
    pub Chance: f32,
}

impl Drop {
    pub fn new(Item: &str) -> Drop {
        Drop { Item: Item.to_string(), Min: 1, Max: 1, Chance: 1.0 }
    }

    pub fn count(mut self, Min: i32, Max: i32) -> Drop {
        self.Min = Min.max(0);
        self.Max = Max.max(self.Min);
        self
    }

    pub fn chance(mut self, Chance: f32) -> Drop {
        self.Chance = Chance.clamp(0.0, 1.0);
        self
    }
}

pub fn table() -> Option<Table> {
    Table::find(SalvageTable)
}

pub fn rows() -> Vec<String> {
    table().map(|Found| Found.names()).unwrap_or_default()
}

pub fn exists(Row: &str) -> bool {
    table().map(|Found| Found.has(Row)).unwrap_or(false)
}

fn readDrops(Row: &Value) -> Vec<Drop> {
    let Some(Entries) = Row.list("SalvageDropItems") else { return Vec::new() };
    (0..Entries.len())
        .filter_map(|Index| {
            let Entry = Entries.element(Index)?;
            Some(Drop {
                Item: Entry.rowName("ItemDataTable")?,
                Min: Entry.get::<i32>("QuantityMin").unwrap_or(1),
                Max: Entry.get::<i32>("QuantityMax").unwrap_or(1),
                Chance: Entry.get::<f32>("ChanceToDrop").unwrap_or(1.0),
            })
        })
        .collect()
}

pub fn drops(Row: &str) -> Vec<Drop> {
    table().and_then(|Found| Found.row(Row)).map(|Found| readDrops(&Found)).unwrap_or_default()
}

pub struct LootDefinition {
    pub Name: String,
    Row: Value,
    Holder: Table,
    Drops: Vec<Drop>,
}

pub fn define(Name: &str, From: Option<&str>) -> Option<LootDefinition> {
    let Holder = table()?;
    let Row = match From {
        Some(Source) if Holder.has(Source) => Holder.copyRow(Source)?,
        _ => Holder.newRow()?,
    };
    let Drops = readDrops(&Row);
    Some(LootDefinition { Name: Name.to_string(), Row, Holder, Drops })
}

pub fn edit(Row: &str) -> Option<LootDefinition> {
    define(Row, Some(Row))
}

impl LootDefinition {
    pub fn add(mut self, Added: Drop) -> Self {
        self.Drops.push(Added);
        self
    }

    pub fn addAll(mut self, Added: &[Drop]) -> Self {
        self.Drops.extend(Added.iter().cloned());
        self
    }

    pub fn remove(mut self, Item: &str) -> Self {
        self.Drops.retain(|Known| !Known.Item.eq_ignore_ascii_case(Item));
        self
    }

    pub fn clear(mut self) -> Self {
        self.Drops.clear();
        self
    }

    pub fn drops(&self) -> &[Drop] {
        &self.Drops
    }

    pub fn register(self) -> bool {
        let Some(mut Entries) = self.Row.list("SalvageDropItems") else { return false };
        if !Entries.resize(self.Drops.len()) {
            return false;
        }
        for (Index, Wanted) in self.Drops.iter().enumerate() {
            if let Some(mut Entry) = Entries.element(Index) {
                Entry.setRowName("ItemDataTable", &Wanted.Item);
                Entry.set::<i32>("QuantityMin", Wanted.Min);
                Entry.set::<i32>("QuantityMax", Wanted.Max);
                Entry.set::<f32>("ChanceToDrop", Wanted.Chance);
            }
        }
        self.Holder.add(&self.Name, &self.Row)
    }
}

pub fn addTo(Row: &str, Added: Drop) -> bool {
    edit(Row).map(|Found| Found.add(Added).register()).unwrap_or(false)
}

pub fn removeFrom(Row: &str, Item: &str) -> bool {
    edit(Row).map(|Found| Found.remove(Item).register()).unwrap_or(false)
}
