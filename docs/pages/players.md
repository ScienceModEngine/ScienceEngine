# Players

`science::player` reaches the players in the world: their inventory, stats, health, speed and recipes. Most calls change the game and run on the server; reading works everywhere.

```
use science::player::{self, Stat};

Science.onJoin(|Client| {
    science::engine::runLater(std::time::Duration::from_secs(10), move || {
        if let Some(Player) = player::of(Client) {
            Player.give("scrap_metal", 10);
            Player.setStat(Stat::Hunger, 100.0);
        }
    });
});
```

## Finding players

| Call | Returns |
| --- | --- |
| `player::all()` | every player character in the world |
| `player::local()` | the player on this machine (none on a dedicated server) |
| `player::of(Client)` | the character of a connected player |
| `player::named(Name)` | a player by display name |

A `Player` also gives `name()`, `isLocal()`, `client()`, `controller()`, `state()` and `object()` for the engine API.

## Inventory

- `give(Item, Count)` puts items in the player's hotbar and backpack the way picking them up does, filling stacks first. It returns how many did not fit.
- `take(Item, Count)` removes items and returns how many were removed.
- `count(Item)` counts an item across the backpack, hotbar and equipment.
- `items()` lists everything the player carries as `(item, count)`.
- `hotbarSlot(Item)` is the hotbar slot (from 0) that holds an item; `selectSlot(Index)` makes the player hold that slot, and `hold(Item)` does both. Called on the server, the player's own game switches to it.

Items are named by their row in the item table, for example `scrap_metal`, `ducttape`, `bandage`. See [items and recipes](items.md).

## Equipment

Worn gear sits in the player's equipment slots: head, torso, arms, legs, suit, backpack, headlamp, two trinkets, wristwatch, hacking device, shield and companion (`items::Slot`).

- `equipped(Slot)` is the item in one slot, `equipment()` lists every worn piece as `(Slot, item)`, and `isWearing(Item)` checks one item in any slot.
- `player::onEquip(|Player, Slot, Item| ...)` and `player::onUnequip(...)` run when a piece goes on or comes off, on whichever machine calls them. They check a few times a second, and a player who joins already wearing gear counts as putting it on.

```
player::onUnequip(|Who, _, Item| {
    if Item == "my_helmet" {
        modifiers::removeAll(Who);
    }
});
```

## Modifiers

`science::modifiers` changes a player's numbers in a way that can be taken back later, without knowing what else changed them. Each `add` returns an id; `remove` with that id undoes only that change.

```
use science::modifiers::{self, Modifier};

let Id = modifiers::add(Player, Modifier::InventorySlots(12));
modifiers::remove(Player, Id.unwrap());
```

| Call | Does |
| --- | --- |
| `modifiers::add(Player, Modifier)` | applies a change and returns its `ModifierId` (server) |
| `modifiers::remove(Player, Id)`, `removeAll(Player)` | takes one change, or all of them, back |
| `modifiers::active(Player)` | the changes in place |
| `modifiers::inventorySlots(Player)` | the backpack's slot count now |

`Modifier::Speed(Multiplier)`, `Modifier::Jump(Multiplier)` and `Modifier::Gravity(Scale)` change movement; several of the same kind multiply. Speed and jump go through the game's stat modifiers (as `setSpeedMultiplier` and `setJumpMultiplier` do, so do not mix them with those); gravity is set on the server and on the player's own machine, which predicts its movement. A mod that uses `Gravity` from the server only also calls `modifiers::prepare()` in `start` on clients.

`Modifier::InventorySlots(Count)` adds backpack slots on top of what the player's backpack and the world's settings give, up to the game's limit of 42. When the player changes backpack, the game's new size is kept and the extra slots stay on top of it. A modifier ends with the character it was added to.

## Fake players

`science::bots` puts server-run players in the world: the game's own player character, driven by an AI controller instead of a person. Other players see them like any player, with their gear and the item in their hand, so they are useful for testing what others see and as a base for human-looking NPCs.

```
use science::bots;

let Bot = bots::spawn("Test Dummy", [0.0, 0.0, 200.0], 90.0)?;
Bot.wear(&["armor_helmet_military", "armor_chest_security"]);
Bot.hold("weapon_pipe");
Bot.moveTo([500.0, 0.0, 200.0]);
```

| Call | Does |
| --- | --- |
| `bots::spawn(Name, Location, Yaw)` | a fake player (server) |
| `bots::all()`, `named(Name)`, `isBot(Player)` | the fake players in the world |
| `equip(Item)`, `wear(Items)` | puts gear on, each piece in its own slot (both trinket slots are used) |
| `hold(Item)` | gives the item and holds it in the main hand |
| `moveTo(Location)`, `stop()`, `walking()`, `lookAt(Location)` | walks there (along the navigation mesh where the map has one, straight otherwise), stops, tells whether it is still walking, turns to face a point |
| `player()`, `actor()`, `name()`, `remove()` | the `Player` (for every player call above), the actor, its name, taking it away |

A fake player has no player state: it is not saved with the world, has no name tag and does not count as a connected player. The debug plate's "Fake player" console spawns one wearing the debug gear.

## Stats and health

- `stat(Stat)`, `maxStat(Stat)`, `setStat(Stat, Value)`, `changeStat(Stat, Amount)` for hunger, thirst, fatigue, continence, radiation, sanity and stamina. They use the game's own setters, so limits, debuffs and the HUD update as usual.
- `health(Limb)`, `maxHealth(Limb)`, `setHealth(Limb, Value)`, `heal()`, `totalHealth()`, `isAlive()`. Health is per limb: head, torso, arms and legs.
- `money()`, `addMoney(Amount)`, `addSkillXp(Skill, Amount)`.
- `setInvincible(On)`.

## Movement and visibility

- `setSpeedMultiplier(Multiplier)` and `setJumpMultiplier(Multiplier)` change speed through the game's stat modifiers, which the player's own machine follows too. `clearModifiers()` resets them.
- `setBaseSpeeds(Walk, Sprint)` sets the base speeds (500 and 685 by default). Movement is predicted on the player's machine, so set them on the server and on that player's machine.
- `teleport(Location, Yaw)` moves the player; `position()` and `rotation()` read where they are.
- `setHidden(true)` hides a player on this machine only. Use it on a client to hide other players from yourself.

## Recipes

- `knowsRecipe(Name)`, `recipes()` and `needsResearch(Name)` read what the player has unlocked.
- `unlockRecipe(Name)` unlocks a recipe. Medium and hard recipes then still need research.
- `finishResearch(Name)` completes the research; `learnRecipe(Name)` does both.

## Character creation

A player new to a world picks a PhD (the job) and traits before playing. `science::character` can skip that screen and give a starting class instead:

```
science::character::skipCreation(Science);
science::character::startAs(Science, "PhD_MechEng", &["Trait_Strong"]);
```

| Call | Does |
| --- | --- |
| `character::skipCreation(&Mod)` | new players go straight into the game with the first PhD open at start |
| `character::skipCreationWhen(&Mod, Condition)` | the same, only while `Condition()` is true, for example a world setting |
| `character::startAs(&Mod, PhD, Traits)` | new players start with this PhD and these traits, as if they had picked them |
| `character::setStartingClass(Controller, PhD, Traits)` | sends a choice for one player and places them in the world, as the screen's Finish button does (from that player's machine) |
| `character::setTraits`, `character::spawnIn(Controller)` | the two halves of that: the choice, and placing the new character in the world |
| `character::phds()`, `traits()`, `availableOnStart(Row)`, `displayName(Row)`, `defaultPhd()` | the PhD and trait tables |

Use it in a `Both` mod: the screen opens on the player's machine, which then sends the choice to the server, so it works on a dedicated server, when hosting and in singleplayer. The server gives the PhD's skills and the starting weapon as usual. Changing traits later in the game (the amnesia respec) still shows the screen.

### New traits and professions

Traits and professions (PhDs) are rows of `DT_Traits` and `DT_PhDs`. A trait's effect is a [status effect](status.md) row, its point cost is what it takes from (or, when negative, gives to) the player's budget; a PhD's point cost is the budget it starts with.

```
fn setup() {
    status::define("mymod_focus", "Buff_Trait_Strong").map(|Effect| Effect.name("Focused").register());
    character::defineTrait("mymod_trait_focus", "Trait_Strong")
        .map(|Trait| Trait.name("Focused").description("Thinks clearly.").cost(3).effect("mymod_focus").register());
    character::definePhd("mymod_phd_alchemy", "PhD_MechEng")
        .map(|Phd| Phd.name("Alchemy").description("Turns scrap into gold.").cost(12).register());
}
```

`character::defineTrait(Name, From)` and `definePhd(Name, From)` copy a row; `editTrait(Row)` and `editPhd(Row)` change one of the game's. Each gives a `TraitDefinition` with `name`, `description`, `cost(Points)`, `effect(StatusRow)`, `available(OnStart)`, `excludes(Rows)` (traits it cannot be taken with), `forces(Rows)` (traits it brings along), `icon(Path)`, `edit(|Row| ...)` and `register()`. Call them in an `onTables` setup in a `Both` mod; new rows appear in the trait screen and can be given with `startAs`.


Trait and PhD icons are covered in [Icons and images](icons.md).