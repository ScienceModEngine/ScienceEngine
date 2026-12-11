use std::sync::Mutex;

use crate::engine::{Object, actorsOf};
use crate::table::{List, Table};

pub const BenchClass: &str = "/Game/Blueprints/DeployedObjects/Furniture/AbioticDeployed_CraftingBench_ParentBP.AbioticDeployed_CraftingBench_ParentBP_C";
pub const UpgradeTable: &str = "/Game/Blueprints/DataTables/DT_BenchUpgrades.DT_BenchUpgrades";
const ModeRefreshed: &str = "W_PlayerHUD_Main_C:BndEvt__W_PlayerHUD_Main_W_PlayerInventory_Main_K2Node_ComponentBoundEvent_0_InventoryModeRefreshed__DelegateSignature";
const UpgradesRefreshed: &str = "W_Inventory_CraftingArea_C:RefreshBenchUpgrades";
const CraftingMode: u8 = 7;

pub fn upgradeTable() -> Option<Table> {
    Table::find(UpgradeTable)
}

pub fn upgrades() -> Vec<String> {
    upgradeTable().map(|Found| Found.names()).unwrap_or_default()
}

pub fn upgradeTag(Upgrade: &str) -> Option<String> {
    upgradeTable()?.row(Upgrade)?.field("GameplayTag")?.getName("TagName")
}

pub fn upgradeName(Upgrade: &str) -> String {
    upgradeTable().and_then(|Found| Found.row(Upgrade)).and_then(|Row| Row.getText("DisplayName")).unwrap_or_default()
}

pub fn all() -> Vec<Bench> {
    actorsOf(BenchClass).into_iter().map(Bench).collect()
}

pub fn inUse() -> Option<Bench> {
    let Player = crate::player::local()?;
    let Inventory = Player.object().getObject("InventoryReference")?;
    let Area = Inventory.getObject("W_Inventory_CraftingArea")?;
    Area.getObject("BenchRef").map(Bench)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Bench(pub Object);

impl Bench {
    pub fn object(self) -> Object {
        self.0
    }

    pub fn kind(self) -> String {
        self.0.value("BenchDataTableRow").and_then(|Handle| Handle.getName("RowName")).unwrap_or_default()
    }

    pub fn supportsUpgrades(self) -> bool {
        self.0.getBool("SupportsUpgrades").unwrap_or(false)
    }

    pub fn tags(self) -> Vec<String> {
        self.0.value("UpgradeTagContainer").and_then(|Container| Container.list("GameplayTags")).map(|Tags| Tags.names()).unwrap_or_default()
    }

    pub fn has(self, Upgrade: &str) -> bool {
        let Some(Tag) = upgradeTag(Upgrade) else { return false };
        self.tags().iter().any(|Known| Known.eq_ignore_ascii_case(&Tag))
    }

    pub fn upgrades(self) -> Vec<String> {
        let Tags = self.tags();
        upgrades().into_iter().filter(|Upgrade| upgradeTag(Upgrade).is_some_and(|Tag| Tags.iter().any(|Known| Known.eq_ignore_ascii_case(&Tag)))).collect()
    }

    pub fn addUpgrade(self, Upgrade: &str) -> bool {
        self.0.call("AddUpgrade", |Arguments| {
            Arguments.setRowName("Upgrade", Upgrade);
        });
        self.has(Upgrade)
    }
}

struct Gate {
    Bench: String,
    Upgrade: String,
    Row: String,
}

static Gates: Mutex<Vec<Gate>> = Mutex::new(Vec::new());
static Watching: Mutex<bool> = Mutex::new(false);

pub fn gateRow(Kind: &str, Upgrade: &str) -> Option<String> {
    if !crate::items::exists(Kind) {
        crate::warn(&format!("bench {Kind} is not an item"));
        return None;
    }
    if upgradeTag(Upgrade).is_none() {
        crate::warn(&format!("bench upgrade {Upgrade} does not exist"));
        return None;
    }
    let Row = format!("SCI_{Kind}__{Upgrade}");
    if !crate::items::exists(&Row) {
        let Shown = format!("{} + {}", crate::items::displayName(Kind), upgradeName(Upgrade));
        let Made = crate::items::define(&Row, Kind).map(|Item| Item.name(&Shown).register()).unwrap_or(false);
        if !Made {
            return None;
        }
    }
    if let Ok(mut List) = Gates.lock()
        && !List.iter().any(|Known| Known.Row == Row)
    {
        List.push(Gate { Bench: Kind.to_string(), Upgrade: Upgrade.to_string(), Row: Row.clone() });
    }
    watch();
    Some(Row)
}

fn watch() {
    let Ok(mut Started) = Watching.lock() else { return };
    if *Started {
        return;
    }
    *Started = true;
    let Some(Link) = crate::link() else { return };
    let Owner = crate::Mod { Handle: Link.Handle };
    Owner.extendEvent(ModeRefreshed, |Event| {
        if Event.param::<u8>("InventoryMode") == Some(CraftingMode) {
            openGates();
        }
    });
    Owner.extendEvent(UpgradesRefreshed, |_| {
        openGates();
    });
}

fn rowNames(Benches: &List) -> Vec<String> {
    (0..Benches.len()).filter_map(|Index| Benches.element(Index)?.getName("RowName")).collect()
}

pub fn openGates() -> usize {
    let Some(Open) = inUse() else { return 0 };
    let Some(Player) = crate::player::local() else { return 0 };
    let Some(Inventory) = Player.object().getObject("InventoryReference") else { return 0 };
    let Some(mut Benches) = Inventory.list("CurrentCraftingBenchesInRange") else { return 0 };
    let Present = rowNames(&Benches);
    let Kind = Open.kind();
    if !Present.iter().any(|Name| Name.eq_ignore_ascii_case(&Kind)) {
        return 0;
    }
    let Wanted: Vec<String> = Gates
        .lock()
        .map(|List| {
            List.iter()
                .filter(|Item| Item.Bench.eq_ignore_ascii_case(&Kind) && !Present.iter().any(|Name| Name.eq_ignore_ascii_case(&Item.Row)) && Open.has(&Item.Upgrade))
                .map(|Item| Item.Row.clone())
                .collect()
        })
        .unwrap_or_default();
    for Row in &Wanted {
        if let Some(Index) = Benches.push()
            && let Some(mut Handle) = Benches.element(Index)
        {
            Handle.setName("RowName", Row);
        }
    }
    if !Wanted.is_empty()
        && let Some(Area) = Inventory.getObject("W_Inventory_CraftingArea")
    {
        Area.call("RefreshRecipeList", |Arguments| {
            Arguments.setBool("SkipCraftingCancel", true);
        });
    }
    Wanted.len()
}
