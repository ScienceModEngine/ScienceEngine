use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::engine::{Object, library, runLater};
use crate::table::{Table, Value};
use crate::{Mod, PatchId};

pub const PhdTable: &str = "/Game/Blueprints/DataTables/Traits/DT_PhDs.DT_PhDs";
pub const TraitTable: &str = "/Game/Blueprints/DataTables/Traits/DT_Traits.DT_Traits";
const TraitScreen: &str = "W_Character_Trait_Selection_C:Construct";
const WaitStep: Duration = Duration::from_millis(100);
const Collapsed: u8 = 1;
const WaitLimit: Duration = Duration::from_secs(30);

static Pending: Mutex<Vec<usize>> = Mutex::new(Vec::new());

pub fn phds() -> Vec<String> {
    Table::find(PhdTable).map(|Found| Found.names()).unwrap_or_default()
}

pub fn traits() -> Vec<String> {
    Table::find(TraitTable).map(|Found| Found.names()).unwrap_or_default()
}

fn rowOf(Row: &str) -> Option<Value> {
    [PhdTable, TraitTable].iter().find_map(|Path| Table::find(Path)?.row(Row))
}

pub fn availableOnStart(Row: &str) -> bool {
    rowOf(Row).and_then(|Found| Found.getBool("AvailableOnStart")).unwrap_or(false)
}

pub fn displayName(Row: &str) -> String {
    rowOf(Row).and_then(|Found| Found.getText("TraitName")).unwrap_or_default()
}

pub fn pointCost(Row: &str) -> i32 {
    rowOf(Row).and_then(|Found| Found.get::<i32>("PointCost")).unwrap_or(0)
}

pub fn defaultPhd() -> Option<String> {
    let All = phds();
    All.iter().find(|Row| !Row.eq_ignore_ascii_case("NoPhD") && availableOnStart(Row)).or_else(|| All.first()).cloned()
}

pub fn spawnIn(Controller: Object) -> bool {
    let State = Controller.getObject("PlayerState");
    Controller
        .call("Request_SpawnMeInWorld", |Arguments| {
            if let Some(State) = State {
                Arguments.setObject("PlayerState", State);
            }
        })
        .is_some()
}

pub fn setTraits(Controller: Object, Phd: &str, Traits: &[&str]) -> bool {
    Controller
        .call("Server_SetupInitialTraits", |Arguments| {
            Arguments.setRowName("PhDTrait", Phd);
            if let Some(mut Chosen) = Arguments.list("TraitRows")
                && Chosen.resize(Traits.len())
            {
                for (Index, Trait) in Traits.iter().enumerate() {
                    if let Some(mut Handle) = Chosen.element(Index) {
                        Handle.setName("RowName", Trait);
                    }
                }
            }
            Arguments.setBool("AmnesiaThreshold", false);
        })
        .is_some()
}

pub fn gameInput(Controller: Object) -> bool {
    library("/Script/UMG.Default__WidgetBlueprintLibrary")
        .and_then(|Helper| {
            Helper.call("SetInputMode_GameOnly", |Arguments| {
                Arguments.setObject("PlayerController", Controller);
                Arguments.setBool("bFlushInput", true);
            })
        })
        .is_some()
}

fn hasCharacter(Controller: Object) -> bool {
    Controller.getObject("Pawn").is_some_and(|Pawn| Pawn.isAPath(crate::player::CharacterClass))
}

fn finish(Controller: Object, Phd: String, Traits: Vec<String>, Started: Instant) {
    if !hasCharacter(Controller) && Started.elapsed() < WaitLimit {
        runLater(WaitStep, move || finish(Controller, Phd, Traits, Started));
        return;
    }
    let Chosen: Vec<&str> = Traits.iter().map(String::as_str).collect();
    let Sent = setTraits(Controller, &Phd, &Chosen);
    gameInput(Controller);
    Controller.setBool("bShowMouseCursor", false);
    if let Ok(mut List) = Pending.lock() {
        List.retain(|Known| *Known != Controller.0);
    }
    crate::info(&format!("character creation skipped: {Phd} with {} trait(s), sent {Sent} after {:.1} s", Chosen.len(), Started.elapsed().as_secs_f32()));
}

pub fn setStartingClass(Controller: Object, Phd: &str, Traits: &[&str]) -> bool {
    if let Ok(mut List) = Pending.lock() {
        if List.contains(&Controller.0) {
            return true;
        }
        List.push(Controller.0);
    }
    let Spawned = spawnIn(Controller);
    let Traits: Vec<String> = Traits.iter().map(|Trait| Trait.to_string()).collect();
    finish(Controller, Phd.to_string(), Traits, Instant::now());
    Spawned
}

const CompleteAfter: Duration = Duration::from_millis(500);

fn takeOver(Screen: Object, Phd: String) {
    if Screen.getBool("EnteredAmnesiaThreshold").unwrap_or(false) {
        return;
    }
    Screen.call("SetVisibility", |Arguments| {
        Arguments.set::<u8>("InVisibility", Collapsed);
    });
    runLater(CompleteAfter, move || {
        Screen.call("CloseInitialPopup", |_| {});
        if let Some(mut Job) = Screen.value("Selected_Job") {
            Job.setName("RowName", &Phd);
        }
        Screen.call("CompleteTraitSelection", |_| {});
        crate::info(&format!("character creation skipped: {Phd}"));
    });
}

fn forceClass(Science: &Mod, Phd: String, Traits: Vec<String>) {
    Science.overrideEvent("Abiotic_PlayerController_C:Server_SetupInitialTraits", move |Event| {
        if crate::net::isServer() && !Event.param::<bool>("AmnesiaThreshold").unwrap_or(false) {
            if let Some(mut Job) = Event.paramValue("PhDTrait") {
                Job.setName("RowName", &Phd);
            }
            if let Some(mut Chosen) = Event.paramList("TraitRows")
                && Chosen.resize(Traits.len())
            {
                for (Index, Trait) in Traits.iter().enumerate() {
                    if let Some(mut Handle) = Chosen.element(Index) {
                        Handle.setName("RowName", Trait);
                    }
                }
            }
        }
        Event.callOriginal();
    });
}

pub fn startAs(Science: &Mod, Phd: &str, Traits: &[&str]) -> PatchId {
    let Phd = Phd.to_string();
    let Traits: Vec<String> = Traits.iter().map(|Trait| Trait.to_string()).collect();
    forceClass(Science, Phd.clone(), Traits);
    Science.extendEvent(TraitScreen, move |Event| {
        if let Some(Screen) = Event.object() {
            takeOver(Screen, Phd.clone());
        }
    })
}

pub fn skipCreation(Science: &Mod) -> PatchId {
    skipCreationWhen(Science, || true)
}

pub fn skipCreationWhen(Science: &Mod, Condition: impl Fn() -> bool + Send + Sync + 'static) -> PatchId {
    Science.extendEvent(TraitScreen, move |Event| {
        if Condition()
            && let Some(Screen) = Event.object()
        {
            takeOver(Screen, defaultPhd().unwrap_or_else(|| "NoPhD".to_string()));
        }
    })
}

pub struct TraitDefinition {
    pub Name: String,
    Row: Value,
    Holder: Table,
}

fn defineIn(Path: &str, Name: &str, From: &str) -> Option<TraitDefinition> {
    let Holder = Table::find(Path)?;
    let Row = Holder.copyRow(From)?;
    Some(TraitDefinition { Name: Name.to_string(), Row, Holder })
}

pub fn defineTrait(Name: &str, From: &str) -> Option<TraitDefinition> {
    defineIn(TraitTable, Name, From)
}

pub fn definePhd(Name: &str, From: &str) -> Option<TraitDefinition> {
    defineIn(PhdTable, Name, From)
}

pub fn editTrait(Row: &str) -> Option<TraitDefinition> {
    defineIn(TraitTable, Row, Row)
}

pub fn editPhd(Row: &str) -> Option<TraitDefinition> {
    defineIn(PhdTable, Row, Row)
}

impl TraitDefinition {
    pub fn name(mut self, Text: &str) -> Self {
        self.Row.setText("TraitName", Text);
        self
    }

    pub fn description(mut self, Text: &str) -> Self {
        self.Row.setText("TraitDescription", Text);
        self
    }

    pub fn cost(mut self, Points: i32) -> Self {
        self.Row.setNumber("PointCost", f64::from(Points));
        self
    }

    pub fn effect(mut self, StatusRow: &str) -> Self {
        self.Row.setRowName("TraitBuff", StatusRow);
        self
    }

    pub fn available(mut self, OnStart: bool) -> Self {
        self.Row.setBool("AvailableOnStart", OnStart);
        self
    }

    pub fn excludes(mut self, Rows: &[&str]) -> Self {
        self.Row.setHandles("MutuallyExclusiveTraits", Rows);
        self
    }

    pub fn forces(mut self, Rows: &[&str]) -> Self {
        self.Row.setHandles("TraitsForcedByThisTrait", Rows);
        self
    }

    pub fn icon(mut self, Path: &str) -> Self {
        self.Row.setAsset("TraitIcon", Path);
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
