use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::engine::{Object, gameMode, runLater};
use crate::table::{Table, Value};
use crate::Event;

pub const GlobalTable: &str = "/Game/Blueprints/Items/ItemTable_Global.ItemTable_Global";
pub const SubstituteTable: &str = "/Game/Blueprints/Items/ItemTable_RecipeSubstitutes.ItemTable_RecipeSubstitutes";
const SoftPathSize: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Torso,
    Head,
    Legs,
    Backpack,
    Arms,
    Suit,
    Headlamp,
    Trinket,
    Wristwatch,
    Hacker,
    Shield,
    Trinket2,
    Companion,
}

impl Slot {
    pub const All: [Slot; 13] = [Slot::Torso, Slot::Head, Slot::Legs, Slot::Backpack, Slot::Arms, Slot::Suit, Slot::Headlamp, Slot::Trinket, Slot::Wristwatch, Slot::Hacker, Slot::Shield, Slot::Trinket2, Slot::Companion];

    pub fn index(self) -> usize {
        Slot::All.iter().position(|Found| *Found == self).unwrap_or(0)
    }

    pub fn code(self) -> u8 {
        self.index() as u8 + 3
    }

    pub fn fromCode(Code: u8) -> Option<Slot> {
        Slot::All.get((Code as usize).checked_sub(3)?).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Slot::Torso => "torso",
            Slot::Head => "head",
            Slot::Legs => "legs",
            Slot::Backpack => "backpack",
            Slot::Arms => "arms",
            Slot::Suit => "suit",
            Slot::Headlamp => "headlamp",
            Slot::Trinket => "trinket",
            Slot::Wristwatch => "wristwatch",
            Slot::Hacker => "hacker",
            Slot::Shield => "shield",
            Slot::Trinket2 => "second trinket",
            Slot::Companion => "companion",
        }
    }
}

pub fn slotOf(Item: &str) -> Option<Slot> {
    Slot::fromCode(row(Item)?.field("EquipmentData")?.get::<u8>("EquipSlot")?)
}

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

pub fn maxDurability(Item: &str) -> f64 {
    row(Item).and_then(|Found| Found.get::<f64>("MaxItemDurability")).unwrap_or(0.0)
}

pub fn fillDurability(Item: &str, Data: &mut Value) -> bool {
    let Full = maxDurability(Item);
    if Full <= 0.0 {
        return false;
    }
    let Current = Data.get::<f64>("CurrentItemDurability").unwrap_or(0.0);
    let Most = Data.get::<f64>("MaxItemDurability").unwrap_or(0.0);
    if Current > 0.0 && Most > 0.0 {
        return false;
    }
    Data.set::<f64>("MaxItemDurability", Full);
    Data.set::<f64>("CurrentItemDurability", Full);
    true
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
    let Made = Result.getObject("ReturnValue")?;
    if let Some(mut Data) = Made.value("ChangeableData")
        && fillDurability(Item, &mut Data)
        && let Some((Pointer, _)) = Made.fieldPointer("ChangeableData")
    {
        let mut Live = unsafe { Value::at(Data.structType(), Pointer) };
        Live.copyFrom(&Data);
        Made.markDirty("ChangeableData");
    }
    Some(Made)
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

    pub fn slot(self, Wanted: Slot) -> Self {
        let Code = if Wanted == Slot::Trinket2 { Slot::Trinket.code() } else { Wanted.code() };
        self.equipment(|Data| {
            Data.set::<u8>("EquipSlot", Code);
        })
    }

    pub fn interactText(mut self, Verb: &str) -> Self {
        self.Row.setText("ToInteractWith_Text", Verb);
        self
    }

    pub fn worldScale(mut self, Scale: f64) -> Self {
        self.Row.set::<f64>("Scale_WorldMesh", Scale);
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
const SlotIconParameter: &str = "IconImage";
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

fn useOwnMaterial(Component: Object, Model: Object) {
    let Own = crate::models::material(Model);
    if let Some(Look) = Own
        && Component.call("GetMaterial", |Arguments| {
            Arguments.set::<i32>("ElementIndex", 0);
        })
        .and_then(|mut Result| Result.getObject("ReturnValue"))
            != Some(Look)
    {
        crate::world::setMaterial(Component, 0, Look);
    }
}

fn showModel(Component: Object, Model: Object) -> bool {
    if Component.property("StaticMesh").is_none() {
        return false;
    }
    if Component.getObject("StaticMesh") == Some(Model) {
        useOwnMaterial(Component, Model);
        return false;
    }
    let Shown = Component
        .call("SetStaticMesh", |Arguments| {
            Arguments.setObject("NewMesh", Model);
        })
        .and_then(|mut Result| Result.getBool("ReturnValue"))
        .unwrap_or(false);
    useOwnMaterial(Component, Model);
    Shown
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

pub const DroppedItemClass: &str = "/Game/Blueprints/Items/Abiotic_Item_Dropped.Abiotic_Item_Dropped_C";

fn dressItem(Actor: Object, Path: &str) -> bool {
    if Object::find(Path) != Some(Actor) || !Actor.isAPath(DroppedItemClass) {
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
        let Material = Slot.getObject("Icon").and_then(|Icon| Icon.call("GetDynamicMaterial", |_| {})).and_then(|mut Result| Result.getObject("ReturnValue"));
        if let Some(Found) = Material {
            Found.call("SetTextureParameterValue", |Arguments| {
                Arguments.setName("ParameterName", SlotIconParameter);
                Arguments.setObject("Value", Texture);
            });
        }
    });
}

pub fn useIcon(Item: &str, Image: &str) -> bool {
    remember(&Icons, Item, Image);
    watchIcons();
    true
}

const GearShown: &str = "Abiotic_PlayerCharacter_C:Update Gear Visual Status";
const WornLook: [(Slot, &str, Option<&str>); 12] = [
    (Slot::Torso, "Gear_TorsoBP", Some("Armor_Torso")),
    (Slot::Head, "Gear_HelmetBP", Some("Armor_Helmet")),
    (Slot::Legs, "Gear_LegsBP", Some("Armor_Legs")),
    (Slot::Backpack, "Gear_BackpackBP", Some("BackpackMesh")),
    (Slot::Arms, "Gear_ArmsBP", Some("Armor_Arms")),
    (Slot::Suit, "Gear_SuitBP", Some("Armor_Suit")),
    (Slot::Headlamp, "Gear_HeadlampBP", None),
    (Slot::Trinket, "Gear_TrinketBP", None),
    (Slot::Wristwatch, "Gear_WristwatchBP", None),
    (Slot::Hacker, "Gear_HackingDeviceBP", None),
    (Slot::Shield, "Gear_ShieldBP", None),
    (Slot::Trinket2, "Gear_Trinket2_BP", None),
];

#[derive(Clone, Debug, PartialEq)]
pub struct WornModel {
    pub Model: String,
    pub Bone: String,
    pub Offset: [f64; 3],
    pub Scale: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct WornDecal {
    pub Image: String,
    pub Bone: String,
    pub Offset: [f64; 3],
    pub Size: [f64; 3],
    pub Turn: [f64; 3],
}

static WornDecals: Mutex<Vec<(String, WornDecal)>> = Mutex::new(Vec::new());

fn decalOf(Item: &str) -> Option<WornDecal> {
    WornDecals.lock().ok()?.iter().find(|(Known, _)| Known.eq_ignore_ascii_case(Item)).map(|(_, Look)| Look.clone())
}

pub fn useWornDecal(Item: &str, Look: WornDecal) -> bool {
    if let Ok(mut Known) = WornDecals.lock() {
        Known.retain(|(Row, _)| !Row.eq_ignore_ascii_case(Item));
        Known.push((Item.to_string(), Look));
    }
    watchWorn();
    true
}

struct WornPart {
    Character: usize,
    Path: String,
    Slot: Slot,
    Item: String,
    Part: Object,
    Preview: Option<Object>,
}

static WornModels: Mutex<Vec<(String, WornModel)>> = Mutex::new(Vec::new());
static WornParts: Mutex<Vec<WornPart>> = Mutex::new(Vec::new());
static WornWatched: AtomicBool = AtomicBool::new(false);

fn wornOf(Item: &str) -> Option<WornModel> {
    WornModels.lock().ok()?.iter().find(|(Known, _)| Known.eq_ignore_ascii_case(Item)).map(|(_, Look)| Look.clone())
}

fn wornMesh(Model: &str) -> Option<Object> {
    if Model.starts_with('/') {
        return Object::load("/Script/Engine.StaticMesh", Model);
    }
    crate::models::get(Model).or_else(|| crate::models::load(Model, crate::models::ObjOptions::default(), Object::load("/Script/Engine.MaterialInterface", "/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial")))
}

fn gearRow(Character: Object, Field: &str, Where: Slot) -> Option<String> {
    let Equipped = Character
        .getObject("CharacterEquipSlotInventory")
        .and_then(|Inventory| Inventory.list("CurrentInventory"))
        .and_then(|List| List.element(Where.index()))
        .and_then(|Slot| Slot.rowName("ItemDataTable"))
        .filter(|Row| !Row.is_empty() && Row != "None");
    if Equipped.is_some() {
        return Equipped;
    }
    Character.getObject(Field)?.value("ItemDataRow")?.getName("RowName").filter(|Row| !Row.is_empty() && Row != "None")
}

fn setShown(Character: Object, Field: Option<&str>, Shown: bool) {
    if let Some(Component) = Field.and_then(|Name| Character.getObject(Name)) {
        Component.call("SetHiddenInGame", |Arguments| {
            Arguments.setBool("NewHidden", !Shown);
            Arguments.setBool("bPropagateToChildren", false);
        });
    }
}

fn isShown(Character: Object, Field: Option<&str>) -> bool {
    Field.and_then(|Name| Character.getObject(Name)).is_some_and(|Component| !Component.getBool("bHiddenInGame").unwrap_or(false))
}

fn copySight(Character: Object, Field: Option<&str>, Part: Object) {
    let Source = Field.and_then(|Name| Character.getObject(Name)).or_else(|| Character.getObject("Mesh"));
    let flag = |Name: &str| Source.and_then(|Found| Found.getBool(Name)).unwrap_or(false);
    let (OwnerNoSee, OnlyOwner, CaptureOnly, NotInCapture) = (flag("bOwnerNoSee"), flag("bOnlyOwnerSee"), flag("bVisibleInSceneCaptureOnly"), flag("bHiddenInSceneCapture"));
    Part.call("SetOwnerNoSee", |Arguments| {
        Arguments.setBool("bNewOwnerNoSee", OwnerNoSee);
    });
    Part.call("SetOnlyOwnerSee", |Arguments| {
        Arguments.setBool("bNewOnlyOwnerSee", OnlyOwner);
    });
    Part.call("SetVisibleInSceneCaptureOnly", |Arguments| {
        Arguments.setBool("bValue", CaptureOnly);
    });
    Part.call("SetHiddenInSceneCapture", |Arguments| {
        Arguments.setBool("bValue", NotInCapture);
    });
    crate::debug(&format!("items: worn part copies owner-no-see {OwnerNoSee}, only-owner {OnlyOwner}, capture-only {CaptureOnly}, not-in-capture {NotInCapture}"));
}

fn recapture(Character: Object) {
    let Local = Character.call("IsLocallyControlled", |_| {}).and_then(|mut Result| Result.getBool("ReturnValue")).unwrap_or(false);
    if !Local {
        return;
    }
    let Path = Character.path();
    for Delay in [0u64, 150, 600, 1500] {
        let Path = Path.clone();
        runLater(Duration::from_millis(Delay), move || {
            if Object::find(&Path) == Some(Character)
                && let Some(Capture) = Character.getObject("CharacterPane_RenderTarget")
            {
                Capture.call("CaptureScene", |_| {});
            }
        });
    }
}

fn dressWorn(Character: Object) {
    if crate::net::mode() == crate::net::NetMode::DedicatedServer {
        return;
    }
    let Some(Body) = Character.getObject("Mesh") else { return };
    if let Ok(mut List) = WornParts.lock() {
        List.retain(|Found| Object::find(&Found.Path) == Some(Object(Found.Character)));
    }
    let mut Changed = false;
    for (Slot, GearField, LookField) in WornLook {
        let Item = gearRow(Character, GearField, Slot);
        let Wanted = Item.as_deref().and_then(wornOf);
        let Painted = Item.as_deref().and_then(decalOf);
        let Existing = WornParts.lock().ok().and_then(|mut List| {
            let Index = List.iter().position(|Found| Found.Character == Character.0 && Found.Slot == Slot)?;
            Some(List.remove(Index))
        });
        if let Some(Old) = Existing {
            if (Wanted.is_some() || Painted.is_some()) && Item.as_deref().is_some_and(|Row| Row.eq_ignore_ascii_case(&Old.Item)) {
                if Wanted.is_some() && isShown(Character, LookField) {
                    setShown(Character, LookField, false);
                }
                if let Ok(mut List) = WornParts.lock() {
                    List.push(Old);
                }
                continue;
            }
            crate::bodies::remove(Old.Part);
            if let Some(Extra) = Old.Preview {
                crate::bodies::remove(Extra);
            }
            setShown(Character, LookField, true);
            Changed = true;
        }
        if let (Some(Paint), Some(Row), None) = (&Painted, &Item, &Wanted) {
            let Made = crate::bodies::rest(Body, &Paint.Bone).and_then(|Rest| {
                let Material = crate::bodies::decalMaterial(&Paint.Image)?;
                let Placement = crate::bodies::Pose {
                    Rotation: crate::bodies::turn(Paint.Turn[0], Paint.Turn[1], Paint.Turn[2]),
                    Translation: [Rest.Translation[0] + Paint.Offset[0], Rest.Translation[1] + Paint.Offset[1], Rest.Translation[2] + Paint.Offset[2]],
                    Scale: [1.0; 3],
                };
                crate::bodies::decal(Character, Body, Material, &Paint.Bone, Placement, Paint.Size)
            });
            match Made {
                Some(Part) => {
                    Changed = true;
                    let Local = Character.call("IsLocallyControlled", |_| {}).and_then(|mut Result| Result.getBool("ReturnValue")).unwrap_or(false);
                    let Preview = if Local { Character.getObject("CharacterPane_RenderTarget").map(|Capture| crate::render::captureShows(Capture, "Decals", true)) } else { None };
                    report(Row, &format!("painted on the {} bone (preview shows decals {Preview:?})", Paint.Bone));
                    if let Ok(mut List) = WornParts.lock() {
                        List.push(WornPart { Character: Character.0, Path: Character.path(), Slot, Item: Row.clone(), Part, Preview: None });
                    }
                }
                None => crate::warn(&format!("items: the worn decal of {Row} could not be placed")),
            }
            continue;
        }
        let (Some(Look), Some(Item)) = (Wanted, Item) else { continue };
        let Some(Mesh) = wornMesh(&Look.Model) else {
            crate::warn(&format!("items: the worn model {} of {Item} could not be loaded", Look.Model));
            continue;
        };
        let Some(Rest) = crate::bodies::rest(Body, &Look.Bone) else {
            crate::warn(&format!("items: the body has no bone {} for {Item}", Look.Bone));
            continue;
        };
        let Placement = crate::bodies::Pose::at([Rest.Translation[0] + Look.Offset[0], Rest.Translation[1] + Look.Offset[1], Rest.Translation[2] + Look.Offset[2]]).scaled(Look.Scale);
        let Local = Character.call("IsLocallyControlled", |_| {}).and_then(|mut Result| Result.getBool("ReturnValue")).unwrap_or(false);
        if let Some(Part) = crate::bodies::attach(Character, Body, Mesh, &Look.Bone, Placement, false) {
            copySight(Character, LookField, Part);
            let Capture = Character.getObject("CharacterPane_RenderTarget");
            let Preview = if Local { crate::bodies::attach(Character, Body, Mesh, &Look.Bone, Placement, false) } else { None };
            if let Some(Extra) = Preview {
                Extra.call("SetOwnerNoSee", |Arguments| {
                    Arguments.setBool("bNewOwnerNoSee", false);
                });
                Extra.call("SetVisibleInSceneCaptureOnly", |Arguments| {
                    Arguments.setBool("bValue", true);
                });
            }
            if let Some(Capture) = Capture {
                for Shown in [Some(Part), Preview].into_iter().flatten() {
                    Capture.call("ShowOnlyComponent", |Arguments| {
                        Arguments.setObject("InComponent", Shown);
                    });
                }
            }
            setShown(Character, LookField, false);
            Changed = true;
            report(&Item, &format!("worn on the {} ({}, own player {Local})", Slot.name(), Look.Bone));
            if let Ok(mut List) = WornParts.lock() {
                List.push(WornPart { Character: Character.0, Path: Character.path(), Slot, Item, Part, Preview });
            }
        }
    }
    if Changed {
        recapture(Character);
    }
}

static WornCheckQueued: AtomicBool = AtomicBool::new(false);

fn lookFieldOf(Wanted: Slot) -> Option<&'static str> {
    WornLook.iter().find(|(Found, _, _)| *Found == Wanted).and_then(|(_, _, Field)| *Field)
}

fn syncSight(Character: Object) {
    let Parts: Vec<(Slot, Object)> = WornParts.lock().map(|List| List.iter().filter(|Found| Found.Character == Character.0).map(|Found| (Found.Slot, Found.Part)).collect()).unwrap_or_default();
    for (Where, Part) in Parts {
        let Wanted = Character.getObject(lookFieldOf(Where).unwrap_or("Mesh")).or_else(|| Character.getObject("Mesh")).and_then(|Found| Found.getBool("bOwnerNoSee")).unwrap_or(true);
        if Part.getBool("bOwnerNoSee") != Some(Wanted) {
            Part.call("SetOwnerNoSee", |Arguments| {
                Arguments.setBool("bNewOwnerNoSee", Wanted);
            });
        }
    }
}

fn checkLocalWorn() {
    let Used = WornModels.lock().map(|List| !List.is_empty()).unwrap_or(false) || WornDecals.lock().map(|List| !List.is_empty()).unwrap_or(false);
    if !Used {
        return;
    }
    for Found in crate::player::all() {
        dressWorn(Found.object());
        syncSight(Found.object());
    }
}

fn watchWorn() {
    if WornWatched.swap(true, Ordering::AcqRel) {
        return;
    }
    if crate::net::mode() != crate::net::NetMode::DedicatedServer {
        std::thread::spawn(|| {
            loop {
                std::thread::sleep(Duration::from_millis(500));
                if !WornCheckQueued.swap(true, Ordering::AcqRel) {
                    crate::engine::runOnGameThread(|| {
                        checkLocalWorn();
                        WornCheckQueued.store(false, Ordering::Release);
                    });
                }
            }
        });
    }
    let Some(Owner) = owner() else { return };
    Owner.extendEvent("Abiotic_PlayerCharacter_C:OnMeshComponentReady", |Event| {
        if let Some(Character) = Event.object() {
            dressWorn(Character);
            let Wearing = WornParts.lock().map(|List| List.iter().any(|Found| Found.Character == Character.0)).unwrap_or(false);
            if Wearing {
                recapture(Character);
            }
        }
    });
    Owner.extendEvent("Abiotic_PlayerCharacter_C:Set TP Meshes Owner No See", |Event| {
        if let Some(Character) = Event.object() {
            syncSight(Character);
        }
    });
    Owner.extendEvent(GearShown, |Event| {
        let Some(Character) = Event.object() else { return };
        let Path = Character.path();
        dressWorn(Character);
        runLater(Duration::from_millis(1000), move || {
            if Object::find(&Path) == Some(Character) {
                dressWorn(Character);
            }
        });
    });
}

pub fn useWornModel(Item: &str, Look: WornModel) -> bool {
    if let Ok(mut Known) = WornModels.lock() {
        Known.retain(|(Row, _)| !Row.eq_ignore_ascii_case(Item));
        Known.push((Item.to_string(), Look));
    }
    watchWorn();
    true
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Modifier(crate::modifiers::Modifier),
    Status(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum While {
    Held,
    Carried,
    Worn,
}

type ConsumeRun = std::sync::Arc<dyn Fn(crate::player::Player) + Send + Sync>;

struct Lasting {
    Item: String,
    When: While,
    What: Effect,
}

struct Applied {
    Character: usize,
    Path: String,
    Index: usize,
    Modifier: Option<crate::modifiers::ModifierId>,
}

static Lastings: Mutex<Vec<Lasting>> = Mutex::new(Vec::new());
static AppliedNow: Mutex<Vec<Applied>> = Mutex::new(Vec::new());
static Consumers: Mutex<Vec<(String, ConsumeRun)>> = Mutex::new(Vec::new());
static LastingWatched: AtomicBool = AtomicBool::new(false);
static LastingQueued: AtomicBool = AtomicBool::new(false);
static ConsumeWatched: AtomicBool = AtomicBool::new(false);

fn holds(Who: crate::player::Player, Item: &str) -> bool {
    Who.object().getName("CurrentItemRow").is_some_and(|Row| Row.eq_ignore_ascii_case(Item))
}

fn satisfied(Who: crate::player::Player, Found: &Lasting) -> bool {
    match Found.When {
        While::Held => holds(Who, &Found.Item),
        While::Carried => Who.count(&Found.Item) > 0,
        While::Worn => Who.isWearing(&Found.Item),
    }
}

fn checkLasting() {
    if !crate::net::isServer() {
        return;
    }
    let Wanted: Vec<(String, While, Effect)> = Lastings.lock().map(|List| List.iter().map(|Found| (Found.Item.clone(), Found.When, Found.What.clone())).collect()).unwrap_or_default();
    let Players = crate::player::all();
    if let Ok(mut List) = AppliedNow.lock() {
        List.retain(|Found| Object::find(&Found.Path) == Some(Object(Found.Character)));
    }
    for Who in Players {
        for (Index, (Item, When, What)) in Wanted.iter().enumerate() {
            let Need = satisfied(Who, &Lasting { Item: Item.clone(), When: *When, What: What.clone() });
            let Existing = AppliedNow.lock().ok().and_then(|List| List.iter().position(|Found| Found.Character == Who.object().0 && Found.Index == Index));
            match (Need, Existing) {
                (true, None) => {
                    let Modifier = match What {
                        Effect::Modifier(Change) => crate::modifiers::add(Who, *Change),
                        Effect::Status(Row) => {
                            crate::status::apply(Who.object(), Row, None);
                            None
                        }
                    };
                    if let Ok(mut List) = AppliedNow.lock() {
                        List.push(Applied { Character: Who.object().0, Path: Who.object().path(), Index, Modifier });
                    }
                }
                (true, Some(_)) => {
                    if let Effect::Status(Row) = What
                        && !crate::status::has(Who.object(), Row)
                    {
                        crate::status::apply(Who.object(), Row, None);
                    }
                }
                (false, Some(At)) => {
                    let Gone = AppliedNow.lock().ok().map(|mut List| List.remove(At));
                    if let Some(Gone) = Gone {
                        match (What, Gone.Modifier) {
                            (Effect::Modifier(_), Some(Id)) => {
                                crate::modifiers::remove(Who, Id);
                            }
                            (Effect::Status(Row), _) => {
                                crate::status::remove(Who.object(), Row);
                            }
                            _ => {}
                        }
                    }
                }
                (false, None) => {}
            }
        }
    }
}

fn watchLasting() {
    crate::modifiers::prepare();
    if LastingWatched.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if !LastingQueued.swap(true, Ordering::AcqRel) {
                crate::engine::runOnGameThread(|| {
                    checkLasting();
                    LastingQueued.store(false, Ordering::Release);
                });
            }
        }
    });
}

fn lasting(Item: &str, When: While, What: Effect) {
    if let Ok(mut List) = Lastings.lock() {
        List.push(Lasting { Item: Item.to_string(), When, What });
    }
    watchLasting();
}

pub fn whileHeld(Item: &str, What: Effect) {
    lasting(Item, While::Held, What);
}

pub fn whileCarried(Item: &str, What: Effect) {
    lasting(Item, While::Carried, What);
}

pub fn whileWorn(Item: &str, What: Effect) {
    lasting(Item, While::Worn, What);
}

fn watchConsume() {
    crate::modifiers::prepare();
    if ConsumeWatched.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(Owner) = owner() else { return };
    Owner.extendEvent("*:Server_Consumed_Trigger", |Event| {
        if !crate::net::isServer() {
            return;
        }
        let Some(Row) = Event.object().and_then(|Found| Found.value("ItemDataRow")).and_then(|Handle| Handle.getName("RowName")) else { return };
        let Some(Character) = Event.param::<usize>("AffectedCharacter").filter(|Address| *Address != 0) else { return };
        let Who = crate::player::Player(Object(Character));
        let Runs: Vec<ConsumeRun> = Consumers.lock().map(|List| List.iter().filter(|(Item, _)| Item.eq_ignore_ascii_case(&Row)).map(|(_, Run)| Run.clone()).collect()).unwrap_or_default();
        if !Runs.is_empty() {
            crate::debug(&format!("items: {Row} consumed by {}", Who.name()));
        }
        for Run in Runs {
            Run(Who);
        }
    });
}

pub fn onConsume(Item: &str, Run: impl Fn(crate::player::Player) + Send + Sync + 'static) {
    if let Ok(mut List) = Consumers.lock() {
        List.push((Item.to_string(), std::sync::Arc::new(Run)));
    }
    watchConsume();
}

pub fn consumeEffect(Item: &str, What: Effect, Seconds: f32) {
    onConsume(Item, move |Who| match &What {
        Effect::Status(Row) => {
            crate::status::apply(Who.object(), Row, Some(Seconds));
        }
        Effect::Modifier(Change) => {
            if let Some(Id) = crate::modifiers::add(Who, *Change) {
                let Path = Who.object().path();
                runLater(Duration::from_secs_f32(Seconds.max(0.0)), move || {
                    if Object::find(&Path) == Some(Who.object()) {
                        crate::modifiers::remove(Who, Id);
                    }
                });
            }
        }
    });
}

static AlwaysUsable: Mutex<Vec<String>> = Mutex::new(Vec::new());
static UsableWatched: AtomicBool = AtomicBool::new(false);

pub fn alwaysUsable(Item: &str) {
    if let Ok(mut List) = AlwaysUsable.lock()
        && !List.iter().any(|Known| Known.eq_ignore_ascii_case(Item))
    {
        List.push(Item.to_string());
    }
    if UsableWatched.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(Owner) = owner() else { return };
    Owner.overrideEvent("*:CanUse", |Event| {
        Event.callOriginal();
        let Row = Event.object().and_then(|Found| Found.value("ItemDataRow")).and_then(|Handle| Handle.getName("RowName")).unwrap_or_default();
        let Listed = AlwaysUsable.lock().map(|List| List.iter().any(|Known| Known.eq_ignore_ascii_case(&Row))).unwrap_or(false);
        if Listed {
            Event.setParam::<bool>("CanUse", true);
        }
    });
}
