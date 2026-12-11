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

type TickRun = std::sync::Arc<dyn Fn(crate::player::Player) + Send + Sync>;

static Ticks: std::sync::Mutex<Vec<(String, TickRun)>> = std::sync::Mutex::new(Vec::new());
static Ticking: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TickQueued: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn tick() {
    if !crate::net::isServer() {
        return;
    }
    let Runs: Vec<(String, TickRun)> = Ticks.lock().map(|List| List.iter().map(|(Row, Run)| (Row.clone(), Run.clone())).collect()).unwrap_or_default();
    for Who in crate::player::all() {
        let Active = active(Who.object());
        for (Row, Run) in &Runs {
            if Active.iter().any(|Found| Found.eq_ignore_ascii_case(Row)) {
                Run(Who);
            }
        }
    }
}

pub fn onTick(Row: &str, Run: impl Fn(crate::player::Player) + Send + Sync + 'static) {
    use std::sync::atomic::Ordering;
    if let Ok(mut List) = Ticks.lock() {
        List.push((Row.to_string(), std::sync::Arc::new(Run)));
    }
    if Ticking.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if !TickQueued.swap(true, Ordering::AcqRel) {
                crate::engine::runOnGameThread(|| {
                    tick();
                    TickQueued.store(false, Ordering::Release);
                });
            }
        }
    });
}

pub fn regenerate(Row: &str, PerSecond: f32) {
    onTick(Row, move |Who| {
        if !Who.isAlive() {
            return;
        }
        let Wounded = crate::player::Limb::All
            .iter()
            .map(|Part| (*Part, Who.maxHealth(*Part) - Who.health(*Part)))
            .filter(|(_, Missing)| *Missing > 0.0)
            .max_by(|A, B| A.1.total_cmp(&B.1));
        if let Some((Part, Missing)) = Wounded {
            Who.setHealth(Part, Who.health(Part) + PerSecond.min(Missing));
        }
    });
}
