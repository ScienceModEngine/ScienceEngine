use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::engine::{Object, gameMode, runLater};
use crate::table::{Table, Value};
use crate::Event;

pub const GlobalTable: &str = "/Game/Blueprints/Items/ItemTable_Global.ItemTable_Global";
pub const SubstituteTable: &str = "/Game/Blueprints/Items/ItemTable_RecipeSubstitutes.ItemTable_RecipeSubstitutes";
const SoftPathSize: usize = 32;

pub fn table() -> Option<Table> {
    Table::find(GlobalTable)
}

pub fn substitutes() -> Option<Table> {
    Table::find(SubstituteTable)
}

pub fn all() -> Vec<String> {
    table().map(|Found| Found.names()).unwrap_or_default()
}

pub fn exists(Item: &str) -> bool {
    table().map(|Found| Found.has(Item)).unwrap_or(false)
}

pub fn isSubstitute(Item: &str) -> bool {
    substitutes().map(|Found| Found.has(Item)).unwrap_or(false)
}

pub fn row(Item: &str) -> Option<Value> {
    table()?.row(Item)
}

pub fn displayName(Item: &str) -> String {
    row(Item).and_then(|Found| Found.getText("ItemName")).unwrap_or_default()
}

pub fn description(Item: &str) -> String {
    row(Item).and_then(|Found| Found.getText("ItemDescription")).unwrap_or_default()
}

pub fn stackSize(Item: &str) -> i32 {
    row(Item).and_then(|Found| Found.get::<i32>("StackSize")).unwrap_or(1)
}

pub fn remove(Item: &str) -> bool {
    table().map(|Found| Found.remove(Item)).unwrap_or(false)
}

pub fn spawn(Item: &str, Location: [f64; 3], Count: i32) -> Option<Object> {
    let Mode = gameMode()?;
    let mut Result = Mode.call("SpawnItem", |Arguments| {
        if let Some(mut Place) = Arguments.value("InTransform") {
            Place.set::<[f64; 4]>("Rotation", [0.0, 0.0, 0.0, 1.0]);
            Place.set::<[f64; 3]>("Translation", Location);
            Place.set::<[f64; 3]>("Scale3D", [1.0, 1.0, 1.0]);
        }
        Arguments.setRowName("ItemRow", Item);
        Arguments.set::<i32>("StackSize", Count.max(1));
        Arguments.set::<f64>("Durability", -1.0);
    })?;
    Result.getObject("ReturnValue")
}

fn fillHandles(Data: &Value, Field: &str, Rows: &[&str]) -> bool {
    let Some(mut Handles) = Data.list(Field) else { return false };
    if !Handles.resize(Rows.len()) {
        return false;
    }
    for (Index, Row) in Rows.iter().enumerate() {
        if let Some(mut Handle) = Handles.element(Index) {
            Handle.setName("RowName", Row);
        }
    }
    true
}

pub fn setSoftPath(Row: &mut Value, Field: &str, Path: &str) -> bool {
    let Some((Pointer, Found)) = Row.slot(Field) else { return false };
    if !Found.TypeName.starts_with("Soft") || Found.Size < SoftPathSize + 8 {
        return false;
    }
    let (Package, Asset) = match Path.rsplit_once('.') {
        Some((Package, Asset)) => (Package.to_string(), Asset.to_string()),
        None => (Path.to_string(), Path.rsplit('/').next().unwrap_or(Path).to_string()),
    };
    let Start = Found.Size - SoftPathSize;
    unsafe {
        std::ptr::write_bytes(Pointer, 0, 8);
        std::ptr::write_unaligned(Pointer.add(Start) as *mut u64, crate::engine::makeName(&Package));
        std::ptr::write_unaligned(Pointer.add(Start + 8) as *mut u64, crate::engine::makeName(&Asset));
    }
    true
}

pub fn softPath(Row: &Value, Field: &str) -> Option<String> {
    let (Pointer, Found) = Row.slot(Field)?;
    if !Found.TypeName.starts_with("Soft") || Found.Size < SoftPathSize + 8 {
        return None;
    }
    let Start = Found.Size - SoftPathSize;
    let (Package, Asset) = unsafe {
        (crate::engine::nameText(std::ptr::read_unaligned(Pointer.add(Start) as *const u64)), crate::engine::nameText(std::ptr::read_unaligned(Pointer.add(Start + 8) as *const u64)))
    };
    if Package.is_empty() || Package == "None" { None } else { Some(format!("{Package}.{Asset}")) }
}

pub struct ItemDefinition {
    Name: String,
    Holder: Table,
    Row: Value,
}

pub fn define(Item: &str, From: &str) -> Option<ItemDefinition> {
    let Global = table()?;
    let Holder = Global.holderOf(From)?;
    let Row = Holder.copyRow(From)?;
    Some(ItemDefinition { Name: Item.to_string(), Holder, Row })
}

impl ItemDefinition {
    pub fn name(mut self, Shown: &str) -> Self {
        self.Row.setText("ItemName", Shown);
        self
    }

    pub fn description(mut self, Text: &str) -> Self {
        self.Row.setText("ItemDescription", Text);
        self
    }

    pub fn flavor(mut self, Text: &str) -> Self {
        self.Row.setText("ItemFlavorText", Text);
        self
    }

    pub fn stack(mut self, Size: i32) -> Self {
        self.Row.set::<i32>("StackSize", Size.max(1));
        self
    }

    pub fn weight(mut self, Value: f64) -> Self {
        self.Row.set::<f64>("Weight", Value);
        self
    }

    pub fn durability(mut self, Maximum: f64) -> Self {
        self.Row.set::<f64>("MaxItemDurability", Maximum);
        self.Row.setBool("CanLoseDurability", Maximum > 0.0);
        self
    }

    pub fn icon(mut self, Path: &str) -> Self {
        setSoftPath(&mut self.Row, "InventoryIcon", Path);
        self
    }

    pub fn mesh(mut self, Path: &str) -> Self {
        setSoftPath(&mut self.Row, "WorldStaticMesh", Path);
        self
    }

    pub fn itemClass(mut self, Path: &str) -> Self {
        setSoftPath(&mut self.Row, "ItemClass", Path);
        self
    }

    pub fn food(self, Hunger: f64, Thirst: f64) -> Self {
        if let Some(mut Data) = self.Row.field("ConsumableData") {
            Data.set::<f64>("HungerFill", Hunger);
            Data.set::<f64>("ThirstFill", Thirst);
        }
        self
    }

    pub fn consumable(self, Edit: impl FnOnce(&mut Value)) -> Self {
        if let Some(mut Data) = self.Row.field("ConsumableData") {
            Edit(&mut Data);
        }
        self
    }

    pub fn iconImage(mut self, Path: &str) -> Self {
        if let Some(Texture) = crate::render::imageTexture(crate::ui::Image::Mod(Path)) {
            crate::render::keep(Texture, true);
            setSoftPath(&mut self.Row, "InventoryIcon", &Texture.path());
        }
        self
    }

    pub fn meshObject(mut self, Mesh: crate::engine::Object) -> Self {
        setSoftPath(&mut self.Row, "WorldStaticMesh", &Mesh.path());
        self
    }

    pub fn givesStatus(self, Rows: &[&str]) -> Self {
        if let Some(Data) = self.Row.field("ConsumableData") {
            fillHandles(&Data, "BuffsToAdd", Rows);
        }
        self
    }

    pub fn curesStatus(self, Rows: &[&str]) -> Self {
        if let Some(Data) = self.Row.field("ConsumableData") {
            fillHandles(&Data, "BuffsToRemove", Rows);
        }
        self
    }

    pub fn equipment(self, Edit: impl FnOnce(&mut Value)) -> Self {
        if let Some(mut Data) = self.Row.field("EquipmentData") {
            Edit(&mut Data);
        }
        self
    }

    pub fn armor(self, Points: i32) -> Self {
        self.equipment(|Data| {
            Data.set::<i32>("ArmorBonus", Points);
        })
    }

    pub fn resist(self, Heat: i32, Cold: i32) -> Self {
        self.equipment(|Data| {
            Data.set::<i32>("HeatResist", Heat);
            Data.set::<i32>("ColdResist", Cold);
        })
    }

    pub fn statusWhileWorn(self, Rows: &[&str]) -> Self {
        if let Some(Data) = self.Row.field("EquipmentData") {
            fillHandles(&Data, "BuffsWhileEquipped", Rows);
        }
        self
    }

    pub fn wornMesh(mut self, Path: &str) -> Self {
        setSoftPath(&mut self.Row, "WorldSkeletalMesh", Path);
        self
    }

    pub fn weapon(self, Edit: impl FnOnce(&mut Value)) -> Self {
        if let Some(mut Data) = self.Row.field("WeaponData") {
            Edit(&mut Data);
        }
        self
    }

    pub fn edit(mut self, Edit: impl FnOnce(&mut Value)) -> Self {
        Edit(&mut self.Row);
        self
    }

    pub fn row(&mut self) -> &mut Value {
        &mut self.Row
    }

    pub fn register(self) -> bool {
        let Added = self.Holder.add(&self.Name, &self.Row);
        if !Added {
            crate::warn(&format!("item {} could not be added", self.Name));
        } else if !exists(&self.Name) {
            crate::warn(&format!("item {} was added to {} but the global item table does not list it yet", self.Name, self.Holder.object().name()));
        }
        Added && exists(&self.Name)
    }
}

pub const ItemActorClass: &str = "/Game/Blueprints/Items/Abiotic_Item_ParentBP.Abiotic_Item_ParentBP_C";
const SlotChanged: &str = "Abiotic_PlayerCharacter_C:RefreshSelectedHotbarSlot";
const ThirdPersonChanged: &str = "Abiotic_PlayerCharacter_C:UpdateTPItemMesh";
const FirstPersonMesh: &str = "CurrentFPItemMesh";
const ThirdPersonMesh: &str = "TP_ItemInHand";
const WorldMesh: &str = "World_StaticMesh";
const SlotShown: &str = "W_InventoryItemSlot_C:UpdateSlot_UI";
const RetryDelays: [u64; 4] = [0, 300, 1000, 2500];

static Models: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static Icons: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static Reported: Mutex<Vec<String>> = Mutex::new(Vec::new());
static ModelsWatched: AtomicBool = AtomicBool::new(false);
static IconsWatched: AtomicBool = AtomicBool::new(false);

fn lookup(List: &Mutex<Vec<(String, String)>>, Item: &str) -> Option<String> {
    List.lock().ok()?.iter().find(|(Known, _)| Known.eq_ignore_ascii_case(Item)).map(|(_, Value)| Value.clone())
}

fn remember(List: &Mutex<Vec<(String, String)>>, Item: &str, Value: &str) {
    if let Ok(mut Known) = List.lock() {
        Known.retain(|(Row, _)| !Row.eq_ignore_ascii_case(Item));
        Known.push((Item.to_string(), Value.to_string()));
    }
}

fn owner() -> Option<crate::Mod> {
    crate::link().map(|Link| crate::Mod { Handle: Link.Handle })
}

fn modelOf(Item: &str) -> Option<Object> {
    crate::models::get(&lookup(&Models, Item)?)
}

fn showModel(Component: Object, Model: Object) -> bool {
    if Component.property("StaticMesh").is_none() || Component.getObject("StaticMesh") == Some(Model) {
        return false;
    }
    Component
        .call("SetStaticMesh", |Arguments| {
            Arguments.setObject("NewMesh", Model);
        })
        .and_then(|mut Result| Result.getBool("ReturnValue"))
        .unwrap_or(false)
}

fn report(Item: &str, Where: &str) {
    let Key = format!("{Item}:{Where}");
    if let Ok(mut Known) = Reported.lock()
        && !Known.contains(&Key)
    {
        Known.push(Key);
        crate::info(&format!("items: {Item} shows its model {Where}"));
    }
}

fn slotRow(Event: &Event) -> Option<String> {
    let Inventory = Object(Event.param::<usize>("Inventory").filter(|Address| *Address != 0)?);
    let Index = usize::try_from(Event.param::<i32>("Index")?).ok()?;
    Inventory.list("CurrentInventory")?.element(Index)?.rowName("ItemDataTable").filter(|Row| !Row.is_empty() && Row != "None")
}

fn rowMesh(Item: &str) -> Option<String> {
    softPath(&row(Item)?, "WorldStaticMesh").filter(|Path| !Path.is_empty() && Path != "None.None")
}

fn stillPlaceholder(Component: Object, Item: &str) -> bool {
    match Component.getObject("StaticMesh") {
        None => true,
        Some(Current) => rowMesh(Item).is_some_and(|Wanted| Current.path().eq_ignore_ascii_case(&Wanted)),
    }
}

fn dressHeld(Character: Object, Item: &str, Fields: &[&str], Careful: bool) -> usize {
    let Some(Model) = modelOf(Item) else { return 0 };
    let Shown = Fields
        .iter()
        .filter(|Field| Character.getObject(Field).is_some_and(|Component| (!Careful || stillPlaceholder(Component, Item)) && showModel(Component, Model)))
        .count();
    if Shown > 0 {
        report(Item, "in hand");
    }
    Shown
}

fn dressItem(Actor: Object, Path: &str) -> bool {
    if Object::find(Path) != Some(Actor) {
        return false;
    }
    let Some(Row) = Actor.value("ItemDataRow").and_then(|Handle| Handle.getName("RowName")) else { return false };
    let Some(Model) = modelOf(&Row) else { return false };
    let Shown = Actor.getObject(WorldMesh).is_some_and(|Component| showModel(Component, Model));
    if Shown {
        report(&Row, "on its item actor");
    }
    Shown
}

fn watchModels() {
    if ModelsWatched.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(Owner) = owner() else { return };
    Owner.extendEvent(SlotChanged, |Event| {
        if let (Some(Character), Some(Item)) = (Event.object(), slotRow(Event)) {
            dressHeld(Character, &Item, &[FirstPersonMesh, ThirdPersonMesh], false);
        }
    });
    Owner.extendEvent(ThirdPersonChanged, |Event| {
        let Some(Character) = Event.object() else { return };
        let Item = Character.getObject("ItemInHand_BP").and_then(|Held| Held.value("ItemDataRow")).and_then(|Handle| Handle.getName("RowName"));
        if let Some(Item) = Item.filter(|Row| !Row.is_empty() && Row != "None") {
            dressHeld(Character, &Item, &[ThirdPersonMesh], true);
        }
    });
    Owner.extendEvent("*:ReceiveBeginPlay", |Event| {
        let Some(Actor) = Event.object().filter(|Found| Found.isAPath(ItemActorClass)) else { return };
        let Path = Actor.path();
        for Delay in RetryDelays {
            let Path = Path.clone();
            runLater(Duration::from_millis(Delay), move || {
                dressItem(Actor, &Path);
            });
        }
    });
}

pub fn useModel(Item: &str, Model: &str) -> bool {
    remember(&Models, Item, Model);
    watchModels();
    crate::models::get(Model).is_some()
}

fn watchIcons() {
    if IconsWatched.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(Owner) = owner() else { return };
    Owner.extendEvent(SlotShown, |Event| {
        let Some(Image) = Event.paramValue("ItemInSlot").and_then(|Slot| Slot.rowName("ItemDataTable")).and_then(|Row| lookup(&Icons, &Row)) else { return };
        let (Some(Slot), Some(Texture)) = (Event.object(), crate::render::imageTexture(crate::ui::Image::Mod(&Image))) else { return };
        if let Some(Icon) = Slot.getObject("Icon") {
            Icon.call("SetBrushFromTexture", |Arguments| {
                Arguments.setObject("Texture", Texture);
                Arguments.setBool("bMatchSize", false);
            });
        }
    });
}

pub fn useIcon(Item: &str, Image: &str) -> bool {
    remember(&Icons, Item, Image);
    watchIcons();
    true
}
