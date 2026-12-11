# Items and recipes

Items and recipes are rows in the game's tables (see [data tables](tables.md)). `science::items` and `science::recipes` add, change and remove them. Do this inside `Science.onTables(|| ...)`, so SCIENCE! can apply it again when the game reloads its tables. Mods that add items or recipes must be `Both` side: the server and every player need the same rows.

## Items

To replace the model or icon of one of the game's items, see [Replacing game assets](replacing.md); for icons in detail, [Icons and images](icons.md).

An item is a row in the global item table, named like `scrap_metal` or `weapon_pipe`. `items::all()`, `items::exists`, `items::displayName`, `items::description` and `items::stackSize` read them.

A new item copies an existing one and changes it. The copy keeps the original's model, icon and behaviour, so a new weapon can reuse a game weapon without any content pack:

```
items::define("my_wrench", "weapon_pipe")
    .map(|Item| Item.name("Heavy Wrench").description("Hits hard.").durability(500.0).register());
```

| Call | Changes |
| --- | --- |
| `name`, `description`, `flavor` | the shown text |
| `stack`, `weight`, `durability` | stack size, weight, maximum durability |
| `icon(Path)`, `mesh(Path)`, `itemClass(Path)` | the icon, world model and behaviour class, by game path |
| `iconImage(Path)`, `meshObject(Mesh)` | an icon from the mod's images, a [model built from a file](models.md) |
| `food(Hunger, Thirst)`, `consumable(Edit)` | what eating or using it does |
| `givesStatus(Rows)`, `curesStatus(Rows)` | [status effects](status.md) it gives or removes when used |
| `weapon(Edit)` | weapon stats |
| `armor(Points)`, `resist(Heat, Cold)` | armor and temperature protection when worn |
| `statusWhileWorn(Rows)` | status effects while it is worn |
| `wornMesh(Path)`, `equipment(Edit)` | the worn model, any other equipment field (set bonus, container size) |
| `slot(Slot)` | the equipment slot it is worn in |
| `items::useWornModel(Item, WornModel)` | a model on a bone while it is worn, in place of the worn mesh; see [worn gear](models.md#worn-gear) |
| `interactText(Verb)`, `worldScale(Scale)` | the word in the prompt when looking at it on the ground ("Press", "Pick up"), and the size of its world model |
| `edit(Edit)` | any field of the row |

`items::remove(Name)` removes an item, and `items::spawn(Name, Location, Count)` drops one in the world (server). Items made by `spawn` and `Player::give` start at the row's full durability.

A model or icon made by the mod (not a game asset) also needs `items::useModel(Item, Model)` and `items::useIcon(Item, Path)`, called once in `start`: they put it in the hand, on the ground and in the inventory slots at run time. See [custom models](models.md#items).

### Armor and consumables

Armor is an item whose row has equipment data. Copy a piece of armor of the slot you want, then change its numbers; the slot, the worn model and how it hides the body come from the copy:

```
items::define("my_helmet", "armor_helmet_security")
    .map(|Item| Item.name("Lab Helmet").armor(4).resist(2, 0).statusWhileWorn(&["Buff_WellFed"]).register());
```

Every slot is supported: `Slot::Head`, `Torso`, `Arms`, `Legs`, `Suit`, `Backpack`, `Headlamp`, `Trinket`, `Trinket2`, `Wristwatch`, `Hacker`, `Shield` and `Companion`. `slot(Slot)` moves a copied piece to another slot; a trinket made with `Slot::Trinket` or `Slot::Trinket2` fits either trinket slot, as the game's own trinkets do. `items::slotOf(Item)` reads an item's slot. To see who wears what, see [equipment](players.md#equipment).

```
items::define("my_charm", "trinket_geigercounter")
    .map(|Item| Item.name("Lucky Charm").slot(Slot::Trinket).statusWhileWorn(&["Buff_WellFed"]).register());
```

A consumable is an item with consumable data: food and drink fill hunger and thirst, medicine gives or removes status effects:

```
items::define("my_tonic", "bandage")
    .map(|Item| Item.name("Tonic").givesStatus(&["Buff_SteamPowered"]).curesStatus(&["Debuff_Flask_Panic"]).register());
```

### Item effects

Items can do things while a player holds, carries or wears them, or for a while after eating them. All of it runs on the server; call these once in `start` of a `Both` mod.

```
use science::items::{self, Effect};
use science::modifiers::Modifier;

items::consumeEffect("my_bread", Effect::Status("my_happy".into()), 30.0);
items::consumeEffect("my_snack", Effect::Modifier(Modifier::Jump(2.0)), 20.0);
items::whileCarried("my_feather", Effect::Modifier(Modifier::Gravity(0.5)));
items::whileHeld("my_pipe", Effect::Modifier(Modifier::Speed(1.5)));
items::whileWorn("my_boots", Effect::Status("Buff_SteamPowered".into()));
items::onConsume("my_bread", |Who| science::info(&format!("{} ate bread", Who.name())));
```

| Call | Does |
| --- | --- |
| `items::consumeEffect(Item, Effect, Seconds)` | when a player finishes eating or using the item: a status effect for that long, or a modifier removed after that long |
| `items::onConsume(Item, Run)` | your own code when a player finishes eating or using it |
| `items::whileHeld(Item, Effect)` | while it is in the player's hand |
| `items::whileCarried(Item, Effect)` | while it is anywhere in their inventory (backpack, hotbar or worn) |
| `items::whileWorn(Item, Effect)` | while it is in one of their equipment slots |

`items::alwaysUsable(Item)` lets players use an item whenever they hold it: it answers yes to the game's own "can this be used now" check (for example a drink whose container the game thinks is empty). The game does not refuse food or drink because a player is not hungry or thirsty.

`Effect::Status(Row)` is a [status effect](status.md) row; a lasting status is given again if it runs out while the condition still holds. `Effect::Modifier(...)` is any [modifier](players.md#modifiers): `Speed`, `Jump`, `Gravity` (multipliers) or `InventorySlots`. Effects stack: two items that each halve gravity give a quarter.

The debug plate's "Item effects" console lays out bread (eat it to be Happy: 1 health a second for 30 seconds), a spring snack, a feather, a lucky rock, a speed pipe and moon boots.

## Recipes

```
use science::recipes::{self, Category, Recipe};

recipes::add(&Recipe::new("recipe_my_wrench", "my_wrench")
    .needs("scrap_metal", 2)
    .needs("ducttape", 1)
    .bench("Deployable_Bench_Crafting")
    .category(Category::Weapon)
    .seconds(2.0));
```

- `needs(Item, Count)` adds an ingredient. Names of "any" groups such as `AnyPipe` work too.
- `bench(Item)` requires a bench, by its item name. A recipe with several benches can be made at any of them; with none it is made by hand.
- `idea(Research::Medium)` makes it an idea that players invent before they can craft it (see below).
- By default a recipe unlocks when a player has picked up every ingredient, as in the game. `unlockOnPickup(false)` (or `manualUnlock()`) turns that off.

`recipes::remove(Name)` removes a recipe from the game, and `recipes::producing(Item)` lists the recipes that make an item.

### Ideas

An idea is a recipe a player has unlocked but must invent first, on the "IDEA" screen of the crafting menu: the screen shows a set of items to try, and the player moves the right ones into the slots.

```
recipes::add(&Recipe::new("recipe_my_charm", "my_charm")
    .needs("scrap_metal", 2)
    .needs("ducttape", 1)
    .needs("knife", 1)
    .idea(Research::Medium)
    .tryItems(&["bandage", "weapon_pipe", "headlamp_default"])
    .unlockOnPickup(false));

Player.giveIdea("recipe_my_charm");
```

- The slots are the recipe's ingredients (`needs`); a recipe has room for four.
- The items to try are the ingredients plus `tryItems`, shuffled.
- `Research::Medium` and `Research::Hard` set the difficulty of the microscope step that follows; `Research::None` recipes need no inventing.
- A player gets the idea when they have picked up every ingredient (unless `unlockOnPickup(false)`), or from `Player::giveIdea(Recipe)`. `hasIdea(Recipe)` tells whether it still waits to be invented, `finishResearch` invents it from code, and `learnRecipe` does both.

The debug plate's "Idea test" console gives the Debug Charm idea.

## Benches and upgrades

Crafting benches can be upgraded (Tougher Bench, Matter Synthesizer, Item Transporter and others, the rows of `DT_BenchUpgrades`). A recipe can require a bench with an upgrade installed:

```
Recipe::new("recipe_my_tool", "my_tool")
    .needs("scrap_metal", 4)
    .benchUpgrade("Deployable_Bench_Crafting", "MatterSynthesizer")
```

The recipe then shows as craftable only at a crafting bench that has the Matter Synthesizer. Behind the scenes SCIENCE! adds a hidden bench entry named `SCI_<bench>__<upgrade>` and offers it to the crafting menu when the open bench has the upgrade. `bench` and `benchUpgrade` can be combined; any one of them is enough.

`science::benches` reads and changes benches:

| Call | Does |
| --- | --- |
| `benches::upgrades()` | every upgrade row |
| `benches::upgradeName(Upgrade)`, `upgradeTag(Upgrade)` | an upgrade's shown name and gameplay tag |
| `benches::all()` | every crafting bench in the world |
| `benches::inUse()` | the bench this player has open |
| `bench.kind()` | the bench's item row, for example `Deployable_Bench_Crafting` |
| `bench.has(Upgrade)`, `bench.upgrades()` | installed upgrades |
| `bench.addUpgrade(Upgrade)` | installs an upgrade for free (server) |

## Known by default

`recipes::knownByDefault(Name)` gives a recipe to every player when they join, already researched. The game itself has no default recipes, so SCIENCE! grants them each time a player spawns.
