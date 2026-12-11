use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::engine::{Object, gameplayStatics, world};
use crate::items::Slot;
use crate::net::Client;

pub const CharacterClass: &str = "/Game/Blueprints/Characters/Abiotic_PlayerCharacter.Abiotic_PlayerCharacter_C";
pub const InventoryComponents: [&str; 3] = ["CharacterInventory", "CharacterHotbarInventory", "CharacterEquipSlotInventory"];
const SpeedModifier: &str = "Speed_Multiply";
const SprintModifier: &str = "SprintSpeed_Multiply";
const JumpModifier: &str = "JumpHeight_Multiply";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Limb {
    Head,
    Torso,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

impl Limb {
    pub const All: [Limb; 6] = [Limb::Head, Limb::Torso, Limb::LeftArm, Limb::RightArm, Limb::LeftLeg, Limb::RightLeg];

    pub fn code(self) -> u8 {
        match self {
            Limb::Head => 3,
            Limb::Torso => 4,
            Limb::LeftArm => 5,
            Limb::RightArm => 6,
            Limb::LeftLeg => 7,
            Limb::RightLeg => 8,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Stat {
    Hunger,
    Thirst,
    Fatigue,
    Continence,
    Radiation,
    Sanity,
    Stamina,
}

impl Stat {
    pub const All: [Stat; 7] = [Stat::Hunger, Stat::Thirst, Stat::Fatigue, Stat::Continence, Stat::Radiation, Stat::Sanity, Stat::Stamina];

    fn current(self) -> &'static str {
        match self {
            Stat::Hunger => "CurrentHunger",
            Stat::Thirst => "CurrentThirst",
            Stat::Fatigue => "CurrentFatigue",
            Stat::Continence => "CurrentContinence",
            Stat::Radiation => "CurrentRadiation",
            Stat::Sanity => "CurrentSanity",
            Stat::Stamina => "CurrentStamina",
        }
    }

    fn maximum(self) -> &'static str {
        match self {
            Stat::Hunger => "MaxHunger",
            Stat::Thirst => "MaxThirst",
            Stat::Fatigue => "MaxFatigue",
            Stat::Continence => "MaxContinence",
            Stat::Radiation => "MaxRadiation",
            Stat::Sanity => "MaxSanity",
            Stat::Stamina => "MaxStamina",
        }
    }

    fn setter(self) -> (&'static str, &'static str) {
        match self {
            Stat::Hunger => ("ModifyStat_Hunger", "HungerChange"),
            Stat::Thirst => ("ModifyStat_Thirst", "ThirstChange"),
            Stat::Fatigue => ("ModifyStat_Fatigue", "FatigueChange"),
            Stat::Continence => ("ModifyStat_Continence", "ContinenceChange"),
            Stat::Radiation => ("ModifyStat_Radiation", "RadiationChange"),
            Stat::Sanity => ("ModifyStat_Sanity", "Value"),
            Stat::Stamina => ("ModifyStat_Stamina", "StaminaChange"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Skill {
    Sprinting = 1,
    Accuracy = 2,
    Reloading = 3,
    Sneaking = 4,
    SharpMelee = 5,
    BluntMelee = 6,
    Repair = 7,
    Crafting = 8,
    Construction = 9,
    FirstAid = 10,
    Agriculture = 11,
    Cooking = 12,
    Engineering = 13,
    Fortitude = 14,
    Strength = 15,
    Throwing = 16,
    Resilience = 17,
}

type GearHandler = Arc<dyn Fn(Player, Slot, &str) + Send + Sync>;

static EquipHandlers: Mutex<Vec<GearHandler>> = Mutex::new(Vec::new());
static UnequipHandlers: Mutex<Vec<GearHandler>> = Mutex::new(Vec::new());
static Worn: Mutex<Option<HashMap<usize, Vec<(Slot, String)>>>> = Mutex::new(None);
static WatchingGear: AtomicBool = AtomicBool::new(false);
static GearQueued: AtomicBool = AtomicBool::new(false);
const GearCheckEvery: Duration = Duration::from_millis(400);

fn checkGear() {
    let Players = all();
    let mut Changes: Vec<(Player, Slot, String, bool)> = Vec::new();
    {
        let Ok(mut Guard) = Worn.lock() else { return };
        let Known = Guard.get_or_insert_with(HashMap::new);
        Known.retain(|Address, _| Players.iter().any(|Found| Found.0.0 == *Address));
        for Found in &Players {
            let Now = Found.equipment();
            let Before = Known.insert(Found.0.0, Now.clone()).unwrap_or_default();
            for Piece in Before.iter().filter(|Piece| !Now.contains(Piece)) {
                Changes.push((*Found, Piece.0, Piece.1.clone(), false));
            }
            for Piece in Now.iter().filter(|Piece| !Before.contains(Piece)) {
                Changes.push((*Found, Piece.0, Piece.1.clone(), true));
            }
        }
    }
    for (Who, Where, Row, On) in Changes {
        let Handlers: Vec<GearHandler> = if On { &EquipHandlers } else { &UnequipHandlers }.lock().map(|List| List.clone()).unwrap_or_default();
        for Run in Handlers {
            Run(Who, Where, &Row);
        }
    }
}

fn watchGear() {
    if WatchingGear.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(GearCheckEvery);
            if !GearQueued.swap(true, Ordering::AcqRel) {
                crate::engine::runOnGameThread(|| {
                    checkGear();
                    GearQueued.store(false, Ordering::Release);
                });
            }
        }
    });
}

pub fn onEquip(Run: impl Fn(Player, Slot, &str) + Send + Sync + 'static) {
    if let Ok(mut List) = EquipHandlers.lock() {
        List.push(Arc::new(Run));
    }
    watchGear();
}

pub fn onUnequip(Run: impl Fn(Player, Slot, &str) + Send + Sync + 'static) {
    if let Ok(mut List) = UnequipHandlers.lock() {
        List.push(Arc::new(Run));
    }
    watchGear();
}

pub fn all() -> Vec<Player> {
    crate::engine::actorsOf(CharacterClass).into_iter().map(Player).collect()
}

pub fn local() -> Option<Player> {
    let (Library, Context) = (gameplayStatics()?, world()?);
    let Found = Library
        .call("GetPlayerCharacter", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.set::<i32>("PlayerIndex", 0);
        })?
        .getObject("ReturnValue")?;
    if Found.isAPath(CharacterClass) { Some(Player(Found)) } else { None }
}

pub fn of(Target: Client) -> Option<Player> {
    let Controller = Target.controller()?;
    all().into_iter().find(|Found| Found.controller() == Some(Controller))
}

pub fn named(Name: &str) -> Option<Player> {
    all().into_iter().find(|Found| Found.name().eq_ignore_ascii_case(Name.trim()))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Player(pub Object);

impl Player {
    pub fn object(self) -> Object {
        self.0
    }

    pub fn controller(self) -> Option<Object> {
        self.0.getObject("Controller")
    }

    pub fn state(self) -> Option<Object> {
        self.0.getObject("PlayerState")
    }

    pub fn client(self) -> Option<Client> {
        let Controller = self.controller()?;
        crate::net::clients().into_iter().find(|Found| Found.controller() == Some(Controller))
    }

    pub fn name(self) -> String {
        let Some(State) = self.state() else { return String::new() };
        State.call("GetPlayerName", |_| {}).and_then(|mut Result| Result.getString("ReturnValue")).unwrap_or_default()
    }

    pub fn isLocal(self) -> bool {
        self.0.call("IsLocallyControlled", |_| {}).and_then(|mut Result| Result.getBool("ReturnValue")).unwrap_or(false)
    }

    pub fn inventory(self, Component: &str) -> Option<Object> {
        self.0.getObject(Component)
    }

    pub fn position(self) -> [f64; 3] {
        self.0.call("K2_GetActorLocation", |_| {}).and_then(|mut Result| Result.get::<[f64; 3]>("ReturnValue")).unwrap_or_default()
    }

    pub fn rotation(self) -> [f64; 3] {
        self.0.call("K2_GetActorRotation", |_| {}).and_then(|mut Result| Result.get::<[f64; 3]>("ReturnValue")).unwrap_or_default()
    }

    pub fn teleport(self, Location: [f64; 3], Yaw: f64) -> bool {
        self.0
            .call("TeleportPlayer", |Arguments| {
                Arguments.set::<[f64; 3]>("DestLocation", Location);
                Arguments.set::<[f64; 3]>("DestRotation", [0.0, Yaw, 0.0]);
                Arguments.setBool("Force", true);
                Arguments.setBool("SkipAdjustment", false);
                Arguments.setBool("ExitChairs", true);
            })
            .and_then(|mut Result| Result.getBool("ReturnValue"))
            .unwrap_or(false)
    }

    pub fn give(self, Item: &str, Count: i32) -> i32 {
        let Stack = crate::items::stackSize(Item).max(1);
        let Some(Backpack) = self.inventory("CharacterInventory") else { return Count };
        let mut Left = Count.max(0);
        while Left > 0 {
            let Chunk = Left.min(Stack);
            let Some(mut Made) = Backpack.call("CreateNewItemWithDefaultData", |Arguments| {
                Arguments.setRowName("DataTableRowHandle", Item);
                Arguments.set::<i32>("StackAmount", Chunk);
            }) else {
                return Left;
            };
            let Some(Slot) = Made.value("ItemSlotData") else { return Left };
            let Some(mut Data) = Slot.field("ChangeableData") else { return Left };
            crate::items::fillDurability(Item, &mut Data);
            let Placed = self.0.call("TryPickupItemAndFindBestSlotForIt", |Arguments| {
                Arguments.setRowName("ItemRow", Item);
                Arguments.setValue("ChangeableData", &Data);
            });
            let Leftover = Placed.and_then(|mut Result| Result.get::<i32>("NumberOfItemsLeftOver")).unwrap_or(Chunk);
            Left -= Chunk - Leftover.clamp(0, Chunk);
            if Leftover > 0 {
                break;
            }
        }
        Left
    }

    pub fn count(self, Item: &str) -> i32 {
        let mut Total = 0;
        for Component in InventoryComponents {
            let Some(List) = self.inventory(Component).and_then(|Found| Found.list("CurrentInventory")) else { continue };
            for Index in 0..List.len() {
                let Some(Slot) = List.element(Index) else { continue };
                if Slot.rowName("ItemDataTable").is_some_and(|Name| Name.eq_ignore_ascii_case(Item))
                    && let Some(Data) = Slot.field("ChangeableData")
                {
                    Total += Data.get::<i32>("CurrentStack").unwrap_or(0).max(1);
                }
            }
        }
        Total
    }

    pub fn equipped(self, Wanted: Slot) -> Option<String> {
        let List = self.inventory("CharacterEquipSlotInventory")?.list("CurrentInventory")?;
        List.element(Wanted.index())?.rowName("ItemDataTable").filter(|Row| !Row.is_empty() && Row != "None")
    }

    pub fn equipment(self) -> Vec<(Slot, String)> {
        Slot::All.iter().filter_map(|Wanted| self.equipped(*Wanted).map(|Row| (*Wanted, Row))).collect()
    }

    pub fn isWearing(self, Item: &str) -> bool {
        self.equipment().iter().any(|(_, Row)| Row.eq_ignore_ascii_case(Item))
    }

    pub fn hotbarSlot(self, Item: &str) -> Option<i32> {
        let List = self.inventory("CharacterHotbarInventory")?.list("CurrentInventory")?;
        (0..List.len())
            .find(|Index| List.element(*Index).and_then(|Slot| Slot.rowName("ItemDataTable")).is_some_and(|Name| Name.eq_ignore_ascii_case(Item)))
            .map(|Index| Index as i32)
    }

    pub fn selectSlot(self, Index: i32) -> bool {
        self.0
            .call("Client_ForceHotbarSelection", |Arguments| {
                Arguments.set::<i32>("Index", Index);
            })
            .is_some()
    }

    pub fn hold(self, Item: &str) -> bool {
        self.hotbarSlot(Item).is_some_and(|Index| self.selectSlot(Index))
    }

    pub fn take(self, Item: &str, Count: i32) -> i32 {
        let Before = self.count(Item);
        let mut Wanted = Count.max(0).min(Before);
        for Component in ["CharacterHotbarInventory", "CharacterInventory"] {
            if Wanted <= 0 {
                break;
            }
            let Some(Inventory) = self.inventory(Component) else { continue };
            Inventory.call("Remove Item from Inventory", |Arguments| {
                Arguments.setRowName("Item", Item);
                Arguments.setBool("AllItemsOfType", false);
                Arguments.set::<i32>("Count", Wanted);
            });
            Wanted = Count.max(0).min(Before) - (Before - self.count(Item));
        }
        Before - self.count(Item)
    }

    pub fn items(self) -> Vec<(String, i32)> {
        let mut Found: Vec<(String, i32)> = Vec::new();
        for Component in InventoryComponents {
            let Some(List) = self.inventory(Component).and_then(|Found| Found.list("CurrentInventory")) else { continue };
            for Index in 0..List.len() {
                let Some(Slot) = List.element(Index) else { continue };
                let Some(Name) = Slot.rowName("ItemDataTable").filter(|Name| !Name.is_empty() && Name != "None") else { continue };
                let Stack = Slot.field("ChangeableData").and_then(|Data| Data.get::<i32>("CurrentStack")).unwrap_or(1).max(1);
                match Found.iter_mut().find(|(Known, _)| *Known == Name) {
                    Some(Entry) => Entry.1 += Stack,
                    None => Found.push((Name, Stack)),
                }
            }
        }
        Found
    }

    pub fn stat(self, Chosen: Stat) -> f64 {
        if Chosen == Stat::Stamina {
            return self.0.get::<f32>(Chosen.current()).unwrap_or(0.0) as f64;
        }
        self.0.get::<f64>(Chosen.current()).unwrap_or(0.0)
    }

    pub fn maxStat(self, Chosen: Stat) -> f64 {
        if Chosen == Stat::Stamina {
            return self.0.get::<f32>(Chosen.maximum()).unwrap_or(0.0) as f64;
        }
        self.0.get::<f64>(Chosen.maximum()).unwrap_or(0.0)
    }

    pub fn changeStat(self, Chosen: Stat, Amount: f64) -> bool {
        let (Function, Parameter) = Chosen.setter();
        self.0.call(Function, |Arguments| {
            Arguments.set::<f64>(Parameter, Amount);
        })
        .is_some()
    }

    pub fn setStat(self, Chosen: Stat, Value: f64) -> bool {
        self.changeStat(Chosen, Value - self.stat(Chosen))
    }

    pub fn health(self, Part: Limb) -> f32 {
        self.0
            .call("GetLimbHealth", |Arguments| {
                Arguments.set::<u8>("Limb", Part.code());
            })
            .and_then(|mut Result| Result.get::<f32>("ReturnValue"))
            .unwrap_or(0.0)
    }

    pub fn maxHealth(self, Part: Limb) -> f32 {
        self.0
            .call("GetMaxLimbHealth", |Arguments| {
                Arguments.set::<u8>("Limb", Part.code());
            })
            .and_then(|mut Result| Result.get::<f32>("ReturnValue"))
            .unwrap_or(0.0)
    }

    pub fn setHealth(self, Part: Limb, Value: f32) -> bool {
        self.0
            .call("SetLimbHealth", |Arguments| {
                Arguments.set::<u8>("Limb", Part.code());
                Arguments.set::<f32>("Health", Value);
            })
            .is_some()
    }

    pub fn heal(self) -> bool {
        Limb::All.iter().all(|Part| self.setHealth(*Part, self.maxHealth(*Part)))
    }

    pub fn totalHealth(self) -> f32 {
        self.0.call("GetTotalHealth", |_| {}).and_then(|mut Result| Result.get::<f32>("ReturnValue")).unwrap_or(0.0)
    }

    pub fn isAlive(self) -> bool {
        self.0.call("IsAlive", |_| {}).and_then(|mut Result| Result.getBool("ReturnValue")).unwrap_or(false)
    }

    pub fn money(self) -> i32 {
        self.0.get::<i32>("CurrentMoney").unwrap_or(0)
    }

    pub fn addMoney(self, Amount: i32) -> bool {
        self.0
            .call("Request_ModifyMoney", |Arguments| {
                Arguments.set::<i32>("MoneyToAdd", Amount);
            })
            .is_some()
    }

    pub fn addSkillXp(self, Chosen: Skill, Amount: f64) -> bool {
        let Some(Progress) = self.0.getObject("CharacterProgressionComponent") else { return false };
        Progress
            .call("Server_AddXPToSkill", |Arguments| {
                Arguments.set::<u8>("Skill", Chosen as u8);
                Arguments.set::<f64>("XPToAdd", Amount);
                Arguments.setBool("IgnoreModifiers", true);
            })
            .is_some()
    }

    fn statModifier(self, Row: &str, Value: i32) -> bool {
        self.0
            .call("AddCheatStatModifier", |Arguments| {
                Arguments.setRowName("Modifier", Row);
                Arguments.set::<i32>("Value", Value);
            })
            .is_some()
    }

    pub fn setSpeedMultiplier(self, Multiplier: f32) -> bool {
        let Value = ((Multiplier - 1.0) * 100.0).round() as i32;
        self.statModifier(SpeedModifier, Value) && self.statModifier(SprintModifier, 0)
    }

    pub fn setJumpMultiplier(self, Multiplier: f32) -> bool {
        self.statModifier(JumpModifier, ((Multiplier - 1.0) * 100.0).round() as i32)
    }

    pub fn clearModifiers(self) -> bool {
        self.0.call("ClearCheatStatModifiers", |_| {}).is_some()
    }

    pub fn setBaseSpeeds(self, Walk: f32, Sprint: f32) -> bool {
        self.0.set::<f32>("BaseWalkSpeed", Walk) && self.0.set::<f32>("BaseSprintSpeed", Sprint)
    }

    pub fn baseSpeeds(self) -> (f32, f32) {
        (self.0.get::<f32>("BaseWalkSpeed").unwrap_or(0.0), self.0.get::<f32>("BaseSprintSpeed").unwrap_or(0.0))
    }

    pub fn setHidden(self, Hidden: bool) -> bool {
        self.0
            .call("SetActorHiddenInGame", |Arguments| {
                Arguments.setBool("bNewHidden", Hidden);
            })
            .is_some()
    }

    pub fn setInvincible(self, On: bool) -> bool {
        self.0.setBool("Invincible", On) && self.0.markDirty("Invincible")
    }

    pub fn isInvincible(self) -> bool {
        self.0.getBool("Invincible").unwrap_or(false)
    }

    pub fn progression(self) -> Option<Object> {
        self.0.getObject("CharacterProgressionComponent")
    }

    pub fn knowsRecipe(self, Recipe: &str) -> bool {
        self.progression().and_then(|Found| Found.list("RecipesUnlockedArray")).map(|List| List.names().iter().any(|Name| Name.eq_ignore_ascii_case(Recipe))).unwrap_or(false)
    }

    pub fn needsResearch(self, Recipe: &str) -> bool {
        self.progression().and_then(|Found| Found.list("RecipesRequiringResearch_Array")).map(|List| List.names().iter().any(|Name| Name.eq_ignore_ascii_case(Recipe))).unwrap_or(false)
    }

    pub fn recipes(self) -> Vec<String> {
        self.progression().and_then(|Found| Found.list("RecipesUnlockedArray")).map(|List| List.names()).unwrap_or_default()
    }

    pub fn unlockRecipe(self, Recipe: &str) -> bool {
        let Some(Progress) = self.progression() else { return false };
        Progress.call("Server_TryUnlockRecipe", |Arguments| {
            if let Some(mut Handle) = Arguments.value("RecipeRowName") {
                Handle.setName("RowName", Recipe);
                Handle.set::<u8>("Table", 0);
            }
        });
        self.knowsRecipe(Recipe)
    }

    pub fn finishResearch(self, Recipe: &str) -> bool {
        let Some(Progress) = self.progression() else { return false };
        if self.needsResearch(Recipe) {
            Progress.call("Server_TryCompleteRecipeResearch", |Arguments| {
                Arguments.setName("RecipeRowName", Recipe);
            });
        }
        !self.needsResearch(Recipe)
    }

    pub fn giveIdea(self, Recipe: &str) -> bool {
        self.unlockRecipe(Recipe)
    }

    pub fn hasIdea(self, Recipe: &str) -> bool {
        self.needsResearch(Recipe)
    }

    pub fn learnRecipe(self, Recipe: &str) -> bool {
        self.unlockRecipe(Recipe) && self.finishResearch(Recipe)
    }
}
