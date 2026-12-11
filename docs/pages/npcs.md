# NPCs and creatures

Every enemy and creature in the game is a row of the `DT_NPCList` table: its body (a blueprint class), its AI, health per limb, damage, speed, faction and loot. SCIENCE! builds on that in two layers:

- `science::entities`: a base entity you describe with a builder and give behaviours. Start here.
- `science::npcs`: the rows, spawning and each NPC's state, for when you need more control.

Both run in a `Both` mod: the server spawns and runs NPCs, and every player's game needs the same rows to show them.

## A new creature

```
use science::entities::{BreakApart, Entity, Regenerate};

fn start(Science: &Mod) -> Result<(), String> {
    Entity::new("mymod_giant_pest", "Pest")
        .name("Giant Pest")
        .health(500.0)
        .scale(2.0)
        .behaviour(Regenerate(5.0))
        .behaviour(BreakApart)
        .onTarget(|Who, Target| science::info(&format!("{} spotted {:?}", Who.name(), Target.map(|Found| Found.name()))))
        .spawnsIn("Pest", 0.5)
        .register();
    Ok(())
}
```

`Entity::new(Id, Base)` makes a new NPC type from an existing one: it copies the base row (body, animations, AI, sounds) and applies your changes. The new type is spawned with `entities::spawn(Id, Location)` or `npcs::spawn`, and with `spawnsIn(SpawnRow, Weight)` it also appears where the game spawns that group (rows of `DT_NPCSpawns`, for example `Pest`, `Aliens`, `Exor`).

Changes to the type: `name`, `health(Total)`, `healthScale`, `melee(Damage)`, `ranged(Damage)`, `speed(Walk, Sprint)`, `faction(Faction)`, `doors(CanOpen)`, `xp(Multiplier)`, `noLoot()`, and `edit(|Row| ...)` for any other field of the row.

## Changing the game's creatures

`Entity::of(Row)` takes one of the game's own types. Its changes rewrite that row, so every NPC of that type changes, and its behaviours run for each of them:

```
Entity::of("Pest").healthScale(2.0).behaviour(Armor(0.5)).register();
```

## Removing a creature

```
Entity::of("Pest_Volatile").blocked().register();
```

A blocked type is taken out of every natural spawn group, and any NPC of that type that still appears (from a story event or a spawner) is despawned. `npcs::removeFromSpawns(Row)` only does the first part.

## Drops and harvesting

Creatures give their items when the body is harvested: hitting a body after death (enough damage, set by the row's `PostDeathDamageToGib`) breaks it into gibs and drops its harvest row (`GibSalvage`), a row of the game's `DT_Salvage` table (a list of items with a count range and a chance). Some of the game's creatures also have loot rolled when they die (`PotentialLootWhenKilled`); `noLoot()` turns that off.

```
use science::loot::Drop;

Entity::new("mymod_giant_pest", "Pest")
    .harvestDrops(&[Drop::new("scrap_metal").count(2, 4), Drop::new("mymod_gland").chance(0.25)])
    .noLoot()
    .register();

Entity::of("Grunt").addHarvestDrop(Drop::new("mymod_badge").chance(0.1)).register();
```

| Call | Does |
| --- | --- |
| `harvestDrops(List)` | replaces what its body gives when harvested, and makes the body harvestable |
| `addHarvestDrop(Drop)` | adds to what its body already gives |
| `noLoot()` | turns off loot rolled when it dies, so items only come from harvesting |
| `onLoot(Run)`, `onHarvest(Run)` | code that runs on the server when it rolls its death loot or its body is harvested, for drops decided in code (`items::spawn`) |

`Drop::new(Item)` drops one, always; `.count(Min, Max)` and `.chance(0..1)` change that. Changes to the game's creatures go into new rows named after the creature, so other creatures that share a loot row keep theirs.

`science::loot` works on the salvage rows directly: `loot::drops(Row)`, `loot::define(Name, From)` / `loot::edit(Row)` with `add`, `addAll`, `remove`, `clear` and `register`, and `loot::addTo(Row, Drop)` / `loot::removeFrom(Row, Item)`. The same rows fill containers, resource nodes and item scrapping, so `loot::addTo("container_toolbox", ...)` changes what toolboxes hold.

## Behaviours

A behaviour reacts to what happens to an NPC. Add as many as you like; they run in the order added, once per event even when the game's own blueprints call the event again for a parent class.

| Behaviour | Does |
| --- | --- |
| `SetFaction(Faction)` | puts each NPC in a faction when it spawns |
| `Passive` | never picks a target and never attacks |
| `IgnorePlayers` | never targets players, still fights other NPCs |
| `Invincible` | ignores all damage |
| `Armor(Multiplier)` | multiplies the damage it takes (0.5 halves it) |
| `Regenerate(PerSecond)` | heals over time |
| `Frozen` | stops its AI |
| `Scale(Size)` | changes its size on every machine (also `.scale(Size)`); a resized creature plays its death animation instead of going limp, because the game's ragdolls fly apart at other sizes |
| `NoRagdoll` | plays its death animation instead of going limp (also `.noRagdoll()`) |
| `Status(Row)` | gives it a status effect when it spawns |
| `Drops(vec![(Item, Count)])` | drops items where it dies |
| `BreakApart` | the game's break effect where it dies |
| `Lifetime(Seconds)` | despawns it after a while |

For one-off reactions use closures: `onSpawn`, `onThink`, `onTarget`, `onDamage`, `onDeath`.

### Writing a behaviour

Implement `Behaviour`. Every method has a default, so only write the ones you need:

```
use science::entities::{Attack, Behaviour, Hit};
use science::npcs::Npc;

struct Coward;

impl Behaviour for Coward {
    fn onDamage(&self, Who: Npc, Hit: &mut Hit) {
        if Who.health() - Hit.Damage < 50.0 {
            Who.setTarget(None);
            Who.addStatus("Debuff_Flask_Panic", Some(10.0));
        }
    }
}
```

| Method | When | Where |
| --- | --- | --- |
| `onSpawn(Npc)` | the NPC starts | every machine |
| `onThink(Npc)` | every AI decision, twice a second | server |
| `onTarget(Npc, &mut Option<Object>)` | it picks a new target (a player spotted) or loses one (`None`); change or clear the target | server |
| `onAlert(Npc)` | it is startled into combat | server |
| `onHear(Npc, Source)` | it hears a sound | server |
| `onAttack(Npc, Attack, Target) -> bool` | it starts a melee or ranged attack; return `false` to cancel | server |
| `onDamage(Npc, &mut Hit)` | it is hit; change `Hit.Damage` or set `Hit.Cancel` | server |
| `onDeath(Npc)` | it dies | every machine |

A `Hit` has `Damage`, `DamageType`, `Causer` (the weapon or projectile), `Instigator` (who attacked) and `Radial` (an explosion). `entities::isPlayer(Object)` tells players apart.

## Controlling one NPC

`npcs::spawn(Row, Location)` and `spawnWith(Row, Transform, Prepare)` spawn on the server. `npcs::all()`, `near(Location, Radius)` and `ofRow(Row)` find NPCs.

An `Npc` has:
- `row`, `name`, `location`, `teleport`;
- `health`, `maxHealth`, `limbHealth`, `setLimbHealth`, `heal`, `damage`, `kill`, `isDead`;
- `faction`, `setFaction`;
- `target`, `setTarget`, `forget`;
- `freeze`, `invincible`, `setScale`;
- `addStatus`, `removeStatus`, `hasStatus`;
- `controller`, `despawn`.

Changes on the server replicate to players.

Factions: `HostileToAllExceptSameType`, `HostileToAll`, `Scientists` (the players' side), `Military`, `EvilScientists`, `PlanetX`, `Keystone`, `WeirdScientists`, `MadScientists`, `Undead`, `Puppeteer`, `Pillager`, `Maggots`, `FleshFauna`, `Mother`, `HostileVogoth`, `Sangur`.

## Driving an NPC from code

On the server an `Npc` can be moved and made to act:

| Call | Does |
| --- | --- |
| `moveTo(Location, Acceptance)`, `moveStraight(...)` | walks there along the navigation mesh, or in a straight line |
| `follow(Target, Acceptance)` | keeps walking to a moving target |
| `stop()`, `isMoving()` | stops, and tells whether it is still walking |
| `lookAt(Target)`, `lookAtPoint(Location)`, `clearLook()` | turns to face something |
| `setSpeed(Walk)` | walking speed, sent to every player |
| `setBrain(Brain::Puppet)` | stops its own AI so only your code drives it; `Brain::Game` gives it back, `Brain::Tree(Path)` runs another behaviour tree |
| `attack(Melee::ForwardSwing, At)` | one of its melee attacks (`ForwardSwing`, `PowerAttack`, `SpinAttack`, `ForwardStomp`, `BehindCounterAttack`, `Grab`, `High`) |
| `playMontage(Path, Rate, Lock)` | plays an animation montage on every machine; `Lock` keeps it in place while it plays |

`Entity::...puppet()` makes a type that always starts without its own AI (the game's "braindead" controller), ready to be driven.

On every machine:

| Call | Does |
| --- | --- |
| `setBody(Mesh, AnimClass)` | another skeletal mesh and animation blueprint; they must share a skeleton (humans, robots, pests and the big beasts each share one) |
| `hideBody(Hidden)` | hides the body, which keeps animating |
| `attachPart(Mesh, Bone, Offset, Scale)` | a static mesh fixed to a bone, for armour, heads or a whole body made of parts on a hidden skeleton |
| `attachModel(Mesh, Bone, Offset, Scale)` | the same with a mesh object, such as a [model built from a file](models.md), as a component that goes away with the creature |
| `wearModel(Path, Material)` | a model file in parts named after bones, each following its bone through every animation, in place of the body; see [bodies that animate](models.md#bodies-that-animate) |

`science::nav` asks the navigation mesh: `nav::randomPoint(Origin, Radius)`, `nav::project(Point, Extent)`, `nav::path(From, To)`, `nav::pathLength`, `nav::available(Near)`.

Interactions (a prompt on the creature and code that runs when a player uses it) are being built next.

## Rows directly

`npcs::define(Name, From)` and `npcs::edit(Row)` give an `NpcDefinition` with the same changes as the entity builder; call `register()` inside an `onTables` setup ([data tables](tables.md)). `npcs::rows()`, `row(Row)`, `exists`, `displayName` and `classOf` read the table.

## Bodies and animations

A new type reuses the body, animations and sounds of its base. `wearModel` gives it a body from a model file that moves with those animations ([bodies that animate](models.md#bodies-that-animate)). A skinned body that bends, or new animations, need cooked content in a mod's content pack ([asset overrides](assets.md)).
