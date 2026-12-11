use crate::engine::Object;
use crate::table::{Table, Value};

pub const StatusTable: &str = "/Game/Blueprints/DataTables/BuffsDebuffs/DT_BuffsDebuffs.DT_BuffsDebuffs";
pub const Passive: &str = "Buff_Passive";
pub const Follower: &str = "Buff_Follower";
pub const Tamed: &str = "Buff_Tamed";
const WholeBody: u8 = 0;

pub fn table() -> Option<Table> {
    Table::find(StatusTable)
}

pub fn all() -> Vec<String> {
    table().map(|Found| Found.names()).unwrap_or_default()
}

pub fn exists(Row: &str) -> bool {
    table().map(|Found| Found.has(Row)).unwrap_or(false)
}

pub fn row(Row: &str) -> Option<Value> {
    table()?.row(Row)
}

pub fn displayName(Row: &str) -> String {
    row(Row).and_then(|Found| Found.getText("DisplayName")).unwrap_or_default()
}

pub struct StatusDefinition {
    pub Name: String,
    Row: Value,
    Holder: Table,
}

pub fn define(Name: &str, From: &str) -> Option<StatusDefinition> {
    let Holder = table()?;
    let Row = Holder.copyRow(From)?;
    Some(StatusDefinition { Name: Name.to_string(), Row, Holder })
}

pub fn edit(Name: &str) -> Option<StatusDefinition> {
    define(Name, Name)
}

impl StatusDefinition {
    pub fn name(mut self, Text: &str) -> Self {
        self.Row.setText("DisplayName", Text);
        self
    }

    pub fn description(mut self, Text: &str) -> Self {
        self.Row.setText("DisplayDescription", Text);
        self
    }

    pub fn edit(mut self, Change: impl FnOnce(&mut Value)) -> Self {
        Change(&mut self.Row);
        self
    }

    pub fn row(&self) -> &Value {
        &self.Row
    }

    pub fn register(self) -> bool {
        self.Holder.add(&self.Name, &self.Row)
    }
}

fn component(Target: Object) -> Option<Object> {
    Target.getObject("BuffDebuffComponent").or_else(|| Target.getObject("BuffComponent"))
}

pub fn apply(Target: Object, Row: &str, Seconds: Option<f32>) -> bool {
    if !crate::net::isServer() {
        crate::warn("status::apply runs on the server");
        return false;
    }
    let Some(Buffs) = component(Target) else { return false };
    Buffs
        .call("Server_ApplyBuff", |Arguments| {
            Arguments.setRowName("BuffRow", Row);
            Arguments.setBool("bOverrideDefaultDuration", Seconds.is_some());
            Arguments.set::<f32>("NewDuration", Seconds.unwrap_or(0.0));
            Arguments.set::<u8>("Limb", WholeBody);
            Arguments.setBool("bSkipDialog", true);
        })
        .and_then(|mut Result| Result.getBool("ReturnValue"))
        .unwrap_or(false)
}

pub fn remove(Target: Object, Row: &str) -> bool {
    if !crate::net::isServer() {
        crate::warn("status::remove runs on the server");
        return false;
    }
    let Some(Buffs) = component(Target) else { return false };
    Buffs
        .call("Server_RemoveBuff", |Arguments| {
            Arguments.setRowName("BuffRow", Row);
            Arguments.setBool("bRemoveEntireStack", true);
            Arguments.set::<u8>("Limb", WholeBody);
            Arguments.setBool("bExpiredByTime", false);
        })
        .and_then(|mut Result| Result.getBool("ReturnValue"))
        .unwrap_or(false)
}

pub fn active(Target: Object) -> Vec<String> {
    let Some(Entries) = component(Target).and_then(|Buffs| Buffs.list("CurrentBuffs")) else { return Vec::new() };
    let mut Found: Vec<String> = (0..Entries.len()).filter_map(|Index| Entries.element(Index)?.rowName("BuffRow")).collect();
    Found.dedup();
    Found
}

pub fn has(Target: Object, Row: &str) -> bool {
    active(Target).iter().any(|Known| Known.eq_ignore_ascii_case(Row))
}
