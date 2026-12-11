use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::engine::{Object, runLater};
use crate::loot::Drop as ItemDrop;
use crate::npcs::{self, Faction, Npc, NpcDefinition};
use crate::{Event, Mod, link, net};

const PlayerClass: &str = "/Game/Blueprints/Characters/Player/Abiotic_PlayerCharacter.Abiotic_PlayerCharacter_C";
const ThinkSeconds: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Attack {
    Melee,
    Ranged,
}

pub struct Hit {
    pub Who: Npc,
    pub Damage: f32,
    pub DamageType: Option<Object>,
    pub Causer: Option<Object>,
    pub Instigator: Option<Object>,
    pub Radial: bool,
    pub Cancel: bool,
}

pub trait Behaviour: Send + Sync {
    fn onSpawn(&self, _Who: Npc) {}
    fn onThink(&self, _Who: Npc) {}
    fn onTarget(&self, _Who: Npc, _Target: &mut Option<Object>) {}
    fn onAlert(&self, _Who: Npc) {}
    fn onHear(&self, _Who: Npc, _Source: Option<Object>) {}
    fn onAttack(&self, _Who: Npc, _Kind: Attack, _Target: Option<Object>) -> bool {
        true
    }
    fn onDamage(&self, _Who: Npc, _Hit: &mut Hit) {}
    fn onDeath(&self, _Who: Npc) {}
    fn onLoot(&self, _Who: Npc) {}
    fn onHarvest(&self, _Who: Npc) {}
}

pub fn isPlayer(Target: Object) -> bool {
    Target.isAPath(PlayerClass)
}

pub struct SetFaction(pub Faction);

impl Behaviour for SetFaction {
    fn onSpawn(&self, Who: Npc) {
        if net::isServer() {
            Who.setFaction(self.0);
        }
    }
}

pub struct Passive;

impl Behaviour for Passive {
    fn onTarget(&self, _Who: Npc, Target: &mut Option<Object>) {
        *Target = None;
    }

    fn onAttack(&self, _Who: Npc, _Kind: Attack, _Target: Option<Object>) -> bool {
        false
    }
}

pub struct IgnorePlayers;

impl Behaviour for IgnorePlayers {
    fn onTarget(&self, _Who: Npc, Target: &mut Option<Object>) {
        if Target.is_some_and(isPlayer) {
            *Target = None;
        }
    }
}

pub struct Invincible;

impl Behaviour for Invincible {
    fn onDamage(&self, _Who: Npc, Hit: &mut Hit) {
        Hit.Cancel = true;
    }
}

pub struct Armor(pub f32);

impl Behaviour for Armor {
    fn onDamage(&self, _Who: Npc, Hit: &mut Hit) {
        Hit.Damage *= self.0;
    }
}

pub struct Regenerate(pub f32);

impl Behaviour for Regenerate {
    fn onThink(&self, Who: Npc) {
        if !Who.isDead() && Who.health() < Who.maxHealth() {
            Who.heal(self.0 * ThinkSeconds);
        }
    }
}

pub struct Frozen;

impl Behaviour for Frozen {
    fn onSpawn(&self, Who: Npc) {
        if net::isServer() {
            Who.freeze(true);
        }
    }
}

pub struct Scale(pub f64);

impl Behaviour for Scale {
    fn onSpawn(&self, Who: Npc) {
        if (self.0 - 1.0).abs() > 0.05 {
            Who.object().setBool("CanRagdoll", false);
        }
        if (Who.actor().scale()[0] - self.0).abs() > 0.01 {
            Who.setScale(self.0);
        }
    }
}

pub struct NoRagdoll;

impl Behaviour for NoRagdoll {
    fn onSpawn(&self, Who: Npc) {
        Who.object().setBool("CanRagdoll", false);
    }
}

pub struct Status(pub &'static str);

impl Behaviour for Status {
    fn onSpawn(&self, Who: Npc) {
        if net::isServer() {
            Who.addStatus(self.0, None);
        }
    }
}

pub struct Drops(pub Vec<(&'static str, i32)>);

impl Behaviour for Drops {
    fn onDeath(&self, Who: Npc) {
        if !net::isServer() {
            return;
        }
        let Here = Who.location();
        for (Item, Count) in &self.0 {
            crate::items::spawn(Item, [Here[0], Here[1], Here[2] + 50.0], *Count);
        }
    }
}

pub struct BreakApart;

impl Behaviour for BreakApart {
    fn onDeath(&self, Who: Npc) {
        if net::mode() != net::NetMode::DedicatedServer {
            crate::effects::breakEffect(Who.object());
        }
    }
}

pub struct Lifetime(pub f32);

impl Behaviour for Lifetime {
    fn onSpawn(&self, Who: Npc) {
        if net::isServer() {
            runLater(Duration::from_secs_f32(self.0.max(0.0)), move || {
                if Who.object().isAPath(npcs::NpcClass) && !Who.isDead() {
                    Who.despawn();
                }
            });
        }
    }
}

type Handler<T> = Box<dyn Fn(Npc, &mut T) + Send + Sync>;

struct Closures {
    Spawn: Option<Box<dyn Fn(Npc) + Send + Sync>>,
    Think: Option<Box<dyn Fn(Npc) + Send + Sync>>,
    Target: Option<Handler<Option<Object>>>,
    Damage: Option<Handler<Hit>>,
    Death: Option<Box<dyn Fn(Npc) + Send + Sync>>,
    Loot: Option<Box<dyn Fn(Npc) + Send + Sync>>,
    Harvest: Option<Box<dyn Fn(Npc) + Send + Sync>>,
}

impl Behaviour for Closures {
    fn onSpawn(&self, Who: Npc) {
        if let Some(Run) = &self.Spawn {
            Run(Who);
        }
    }

    fn onThink(&self, Who: Npc) {
        if let Some(Run) = &self.Think {
            Run(Who);
        }
    }

    fn onTarget(&self, Who: Npc, Target: &mut Option<Object>) {
        if let Some(Run) = &self.Target {
            Run(Who, Target);
        }
    }

    fn onDamage(&self, Who: Npc, Hit: &mut Hit) {
        if let Some(Run) = &self.Damage {
            Run(Who, Hit);
        }
    }

    fn onDeath(&self, Who: Npc) {
        if let Some(Run) = &self.Death {
            Run(Who);
        }
    }

    fn onLoot(&self, Who: Npc) {
        if let Some(Run) = &self.Loot {
            Run(Who);
        }
    }

    fn onHarvest(&self, Who: Npc) {
        if let Some(Run) = &self.Harvest {
            Run(Who);
        }
    }
}

type Edit = Box<dyn Fn(NpcDefinition) -> NpcDefinition + Send + Sync>;

pub struct Entity {
    Id: String,
    Base: Option<String>,
    Edits: Vec<Edit>,
    Behaviours: Vec<Arc<dyn Behaviour>>,
    Hooks: Closures,
    Spawns: Vec<(String, f32)>,
    Blocked: bool,
    Loot: LootChanges,
    SpawnScale: Option<f64>,
}

#[derive(Clone, Default)]
struct LootChanges {
    Harvest: Option<Vec<ItemDrop>>,
    ExtraHarvest: Vec<ItemDrop>,
}

impl LootChanges {
    fn any(&self) -> bool {
        self.Harvest.is_some() || !self.ExtraHarvest.is_empty()
    }
}

fn applyLoot(Id: &str, Changes: &LootChanges, Row: NpcDefinition) -> NpcDefinition {
    let Harvest = format!("{Id}_harvest");
    let HarvestWanted = Changes.Harvest.is_some() || !Changes.ExtraHarvest.is_empty();
    Row.edit(|Value| {
        if HarvestWanted && let Some(mut Gib) = Value.field("GibInfo") {
            let Current = Gib.rowName("GibSalvage").filter(|Name| Name != "None");
            let Start = if Changes.Harvest.is_some() { None } else { Current.as_deref() };
            let Made = crate::loot::define(&Harvest, Start)
                .map(|Pool| {
                    let Pool = if Changes.Harvest.is_some() { Pool.clear() } else { Pool };
                    Pool.addAll(Changes.Harvest.as_deref().unwrap_or(&[])).addAll(&Changes.ExtraHarvest).register()
                })
                .unwrap_or(false);
            if Made {
                Gib.setRowName("GibSalvage", &Harvest);
                Gib.setBool("CanBeGibbed", true);
            }
        }
    })
}

struct Kind {
    Id: String,
    Behaviours: Vec<Arc<dyn Behaviour>>,
    Blocked: bool,
    SpawnScale: Option<f64>,
}

static Kinds: Mutex<Vec<Arc<Kind>>> = Mutex::new(Vec::new());
static Hooked: Mutex<bool> = Mutex::new(false);

impl Entity {
    fn start(Id: &str, Base: Option<&str>) -> Entity {
        Entity {
            Id: Id.to_string(),
            Base: Base.map(str::to_string),
            Edits: Vec::new(),
            Behaviours: Vec::new(),
            Hooks: Closures { Spawn: None, Think: None, Target: None, Damage: None, Death: None, Loot: None, Harvest: None },
            Spawns: Vec::new(),
            Blocked: false,
            Loot: LootChanges::default(),
            SpawnScale: None,
        }
    }

    pub fn new(Id: &str, Base: &str) -> Entity {
        Entity::start(Id, Some(Base))
    }

    pub fn of(Row: &str) -> Entity {
        Entity::start(Row, None)
    }

    pub fn id(&self) -> &str {
        &self.Id
    }

    fn change(mut self, Run: impl Fn(NpcDefinition) -> NpcDefinition + Send + Sync + 'static) -> Self {
        self.Edits.push(Box::new(Run));
        self
    }

    pub fn name(self, Text: &str) -> Self {
        let Text = Text.to_string();
        self.change(move |Row| Row.name(&Text))
    }

    pub fn health(self, Total: f64) -> Self {
        self.change(move |Row| Row.health(Total))
    }

    pub fn healthScale(self, Factor: f64) -> Self {
        self.change(move |Row| Row.healthScale(Factor))
    }

    pub fn melee(self, Damage: f64) -> Self {
        self.change(move |Row| Row.melee(Damage))
    }

    pub fn ranged(self, Damage: f64) -> Self {
        self.change(move |Row| Row.ranged(Damage))
    }

    pub fn speed(self, Walk: f64, Sprint: f64) -> Self {
        self.change(move |Row| Row.speed(Walk, Sprint))
    }

    pub fn faction(self, Chosen: Faction) -> Self {
        self.change(move |Row| Row.faction(Chosen))
    }

    pub fn doors(self, CanOpen: bool) -> Self {
        self.change(move |Row| Row.doors(CanOpen))
    }

    pub fn xp(self, Multiplier: f64) -> Self {
        self.change(move |Row| Row.xp(Multiplier))
    }

    pub fn noLoot(self) -> Self {
        self.change(|Row| Row.noLoot())
    }

    pub fn edit(self, Run: impl Fn(&mut crate::table::Value) + Send + Sync + 'static) -> Self {
        self.change(move |Row| Row.edit(|Value| Run(Value)))
    }

    pub fn scale(mut self, Size: f64) -> Self {
        self.SpawnScale = Some(Size);
        self.behaviour(Scale(Size))
    }

    pub fn noRagdoll(self) -> Self {
        self.behaviour(NoRagdoll)
    }

    pub fn behaviour(mut self, Added: impl Behaviour + 'static) -> Self {
        self.Behaviours.push(Arc::new(Added));
        self
    }

    pub fn onSpawn(mut self, Run: impl Fn(Npc) + Send + Sync + 'static) -> Self {
        self.Hooks.Spawn = Some(Box::new(Run));
        self
    }

    pub fn onThink(mut self, Run: impl Fn(Npc) + Send + Sync + 'static) -> Self {
        self.Hooks.Think = Some(Box::new(Run));
        self
    }

    pub fn onTarget(mut self, Run: impl Fn(Npc, &mut Option<Object>) + Send + Sync + 'static) -> Self {
        self.Hooks.Target = Some(Box::new(Run));
        self
    }

    pub fn onDamage(mut self, Run: impl Fn(Npc, &mut Hit) + Send + Sync + 'static) -> Self {
        self.Hooks.Damage = Some(Box::new(Run));
        self
    }

    pub fn onDeath(mut self, Run: impl Fn(Npc) + Send + Sync + 'static) -> Self {
        self.Hooks.Death = Some(Box::new(Run));
        self
    }

    pub fn harvestDrops(mut self, List: &[ItemDrop]) -> Self {
        self.Loot.Harvest = Some(List.to_vec());
        self
    }

    pub fn addHarvestDrop(mut self, Added: ItemDrop) -> Self {
        self.Loot.ExtraHarvest.push(Added);
        self
    }

    pub fn onLoot(mut self, Run: impl Fn(Npc) + Send + Sync + 'static) -> Self {
        self.Hooks.Loot = Some(Box::new(Run));
        self
    }

    pub fn onHarvest(mut self, Run: impl Fn(Npc) + Send + Sync + 'static) -> Self {
        self.Hooks.Harvest = Some(Box::new(Run));
        self
    }

    pub fn spawnsIn(mut self, SpawnRow: &str, Weight: f32) -> Self {
        self.Spawns.push((SpawnRow.to_string(), Weight));
        self
    }

    pub fn blocked(mut self) -> Self {
        self.Blocked = true;
        self
    }

    pub fn register(self) -> bool {
        let Some(Link) = link() else { return false };
        let Owner = Mod { Handle: Link.Handle };
        let Entity { Id, Base, Edits, mut Behaviours, Hooks, Spawns, Blocked, Loot, SpawnScale } = self;
        Behaviours.push(Arc::new(Hooks));
        let SetupId = Id.clone();
        let Made = Owner.onTables(move || {
            if Blocked {
                let Removed = npcs::removeFromSpawns(&SetupId);
                crate::info(&format!("entities: {SetupId} removed from {Removed} spawn table row(s)"));
                return;
            }
            let Start = match &Base {
                Some(From) => npcs::define(&SetupId, From),
                None => npcs::edit(&SetupId),
            };
            let Some(mut Row) = Start else {
                crate::warn(&format!("entities: {SetupId} could not be set up (no row {})", Base.as_deref().unwrap_or(&SetupId)));
                return;
            };
            if Base.is_some() || !Edits.is_empty() || Loot.any() {
                for Change in &Edits {
                    Row = Change(Row);
                }
                if Loot.any() {
                    Row = applyLoot(&SetupId, &Loot, Row);
                }
                if !Row.register() {
                    crate::warn(&format!("entities: {SetupId} was not added to the NPC table"));
                }
            }
            for (SpawnRow, Weight) in &Spawns {
                if !npcs::addToSpawns(SpawnRow, &SetupId, *Weight) {
                    crate::warn(&format!("entities: {SetupId} could not be added to spawn table row {SpawnRow}"));
                }
            }
        });
        if let Ok(mut List) = Kinds.lock() {
            List.retain(|Known| !Known.Id.eq_ignore_ascii_case(&Id));
            List.push(Arc::new(Kind { Id, Behaviours, Blocked, SpawnScale }));
        }
        hook(&Owner);
        Made
    }
}

pub fn spawn(Id: &str, Location: [f64; 3]) -> Option<Npc> {
    let Size = Kinds.lock().ok().and_then(|List| List.iter().find(|Known| Known.Id.eq_ignore_ascii_case(Id)).and_then(|Known| Known.SpawnScale));
    let Place = crate::world::Transform::at(Location).scaled([Size.unwrap_or(1.0); 3]);
    npcs::spawnWith(Id, Place, |_| {})
}

fn kindOf(Target: Npc) -> Option<Arc<Kind>> {
    let Row = Target.row();
    if Row.is_empty() {
        return None;
    }
    Kinds.lock().ok()?.iter().find(|Known| Known.Id.eq_ignore_ascii_case(&Row)).cloned()
}

fn npcOf(Event: &Event) -> Option<(Npc, Arc<Kind>)> {
    let Found = Event.object()?;
    let Pawn = if npcs::isNpc(Found) { Found } else { Found.getObject("MyPawn").or_else(|| Found.getObject("Pawn")).filter(|Pawn| npcs::isNpc(*Pawn))? };
    let Target = Npc(Pawn);
    kindOf(Target).map(|Kind| (Target, Kind))
}

fn objectParam(Event: &Event, Names: &[&str]) -> Option<Object> {
    Names.iter().find_map(|Name| Event.param::<usize>(Name)).filter(|Address| *Address != 0).map(Object)
}

thread_local! {
    static Running: RefCell<Vec<(usize, u8)>> = const { RefCell::new(Vec::new()) };
}

struct Entered((usize, u8));

impl Drop for Entered {
    fn drop(&mut self) {
        Running.with(|List| {
            let mut List = List.borrow_mut();
            if let Some(Index) = List.iter().rposition(|Known| *Known == self.0) {
                List.remove(Index);
            }
        });
    }
}

pub(crate) fn once(Event: &mut Event, Hook: u8, Run: impl FnOnce(&mut Event)) {
    let Key = (Event.object().map(|Found| Found.0).unwrap_or(0), Hook);
    if Running.with(|List| List.borrow().contains(&Key)) {
        Event.callOriginal();
        return;
    }
    Running.with(|List| List.borrow_mut().push(Key));
    let _Leave = Entered(Key);
    Run(Event);
}

fn onSpawned(Event: &mut Event) {
    once(Event, 1, |Event| {
        Event.callOriginal();
        let Some((Target, Kind)) = npcOf(Event) else { return };
        if Kind.Blocked {
            if net::isServer() {
                Target.despawn();
            }
            return;
        }
        for Each in &Kind.Behaviours {
            Each.onSpawn(Target);
        }
    });
}

fn onThink(Event: &mut Event) {
    once(Event, 2, |Event| {
        Event.callOriginal();
        if !net::isServer() {
            return;
        }
        let Some((Target, Kind)) = npcOf(Event) else { return };
        for Each in &Kind.Behaviours {
            Each.onThink(Target);
        }
    });
}

fn onTarget(Event: &mut Event) {
    once(Event, 3, |Event| {
        if let Some((Target, Kind)) = npcOf(Event) {
            let Before = objectParam(Event, &["CombatTarget"]);
            let mut Chosen = Before;
            for Each in &Kind.Behaviours {
                Each.onTarget(Target, &mut Chosen);
            }
            if Chosen != Before {
                Event.setParam::<usize>("CombatTarget", Chosen.map(|Found| Found.0).unwrap_or(0));
            }
        }
        Event.callOriginal();
    });
}

fn onAlert(Event: &mut Event) {
    once(Event, 4, |Event| {
        Event.callOriginal();
        let Some((Target, Kind)) = npcOf(Event) else { return };
        for Each in &Kind.Behaviours {
            Each.onAlert(Target);
        }
    });
}

fn onHear(Event: &mut Event) {
    once(Event, 5, |Event| {
        Event.callOriginal();
        let Some((Target, Kind)) = npcOf(Event) else { return };
        let Source = objectParam(Event, &["Actor", "SourceActor", "Source"]);
        for Each in &Kind.Behaviours {
            Each.onHear(Target, Source);
        }
    });
}

fn onAttack(Event: &mut Event, Chosen: Attack) {
    once(Event, 6, |Event| {
        if let Some((Target, Kind)) = npcOf(Event) {
            let Victim = objectParam(Event, &["SwingAtActor", "ShootAtTarget"]);
            if !Kind.Behaviours.iter().all(|Each| Each.onAttack(Target, Chosen, Victim)) {
                return;
            }
        }
        Event.callOriginal();
    });
}

fn onDamaged(Event: &mut Event, Radial: bool) {
    once(Event, 7, |Event| {
        let Field = if Radial { "DamageReceived" } else { "Damage" };
        if let Some((Target, Kind)) = npcOf(Event) {
            let Before = Event.param::<f32>(Field).unwrap_or(0.0);
            let mut Taken = Hit {
                Who: Target,
                Damage: Before,
                DamageType: objectParam(Event, &["DamageType"]),
                Causer: objectParam(Event, &["DamageCauser"]),
                Instigator: objectParam(Event, &["InstigatedBy"]),
                Radial,
                Cancel: false,
            };
            for Each in &Kind.Behaviours {
                Each.onDamage(Target, &mut Taken);
            }
            if Taken.Cancel {
                return;
            }
            if Taken.Damage != Before {
                Event.setParam::<f32>(Field, Taken.Damage.max(0.0));
            }
        }
        Event.callOriginal();
    });
}

fn onDied(Event: &mut Event) {
    once(Event, 8, |Event| {
        Event.callOriginal();
        let Some((Target, Kind)) = npcOf(Event) else { return };
        if !Target.isDead() {
            return;
        }
        for Each in &Kind.Behaviours {
            Each.onDeath(Target);
        }
    });
}

fn onLooted(Event: &mut Event) {
    once(Event, 9, |Event| {
        Event.callOriginal();
        if !net::isServer() {
            return;
        }
        let Some((Target, Kind)) = npcOf(Event) else { return };
        for Each in &Kind.Behaviours {
            Each.onLoot(Target);
        }
    });
}

fn onHarvested(Event: &mut Event) {
    once(Event, 10, |Event| {
        let Found = npcOf(Event);
        let Before = Found.as_ref().map(|(Target, _)| Target.object().getBool("IsGibbed").unwrap_or(false)).unwrap_or(true);
        Event.callOriginal();
        let Some((Target, Kind)) = Found else { return };
        if Before || !Target.object().getBool("IsGibbed").unwrap_or(false) {
            return;
        }
        for Each in &Kind.Behaviours {
            Each.onHarvest(Target);
        }
    });
}

fn hook(Owner: &Mod) {
    let Ok(mut Done) = Hooked.lock() else { return };
    if *Done {
        return;
    }
    *Done = true;
    Owner.overrideEvent("*:ReceiveBeginPlay", onSpawned);
    Owner.overrideEvent("*:DecisionTick", onThink);
    Owner.overrideEvent("*:SetCurrentCombatTarget", onTarget);
    Owner.overrideEvent("*:PerformAggroAnimation", onAlert);
    Owner.overrideEvent("*:HeardNewSound", onHear);
    Owner.overrideEvent("*:Server_DoMeleeAttack", |Event| onAttack(Event, Attack::Melee));
    Owner.overrideEvent("*:Server_DoRangedAttack", |Event| onAttack(Event, Attack::Ranged));
    Owner.overrideEvent("*:ReceivePointDamage", |Event| onDamaged(Event, false));
    Owner.overrideEvent("*:ReceiveRadialDamage", |Event| onDamaged(Event, true));
    Owner.overrideEvent("*:OnRep_IsDead", onDied);
    Owner.overrideEvent("*:DropLoot", onLooted);
    Owner.overrideEvent("*:TryGibbingNPC", onHarvested);
}
