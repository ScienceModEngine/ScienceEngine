# Adding, changing and removing content

Most of the game is data: tables of items, recipes, creatures, status effects and settings, plus assets (textures, models, sounds). This page shows where each kind is added, changed or removed. Table changes go in an `onTables` setup ([data tables](tables.md)) in a `Both` mod, so every player has the same data.

| Content | Add | Change the game's | Remove |
| --- | --- | --- | --- |
| [Items](items.md) | `items::define(New, From)` | `items::define(Item, Item)` | `items::remove(Item)` |
| [Recipes](items.md) | `recipes::add(&Recipe)` | `recipes::remove` then `add` | `recipes::remove(Name)` |
| [Creatures](npcs.md) | `Entity::new(Id, Base)` | `Entity::of(Row)` | `Entity::of(Row).blocked()` |
| [Creature drops](npcs.md) | `addHarvestDrop` | `harvestDrops` | `noLoot()` |
| [Loot pools](npcs.md) (containers, nodes, scrapping) | `loot::define(New, From)` | `loot::addTo`, `loot::edit` | `loot::removeFrom(Row, Item)` |
| [Natural spawns](npcs.md) | `.spawnsIn(Group, Weight)`, `npcs::addToSpawns` | `npcs::addToSpawns` / `removeFromSpawns` | `npcs::removeFromSpawns(Row)` |
| [Traits and PhDs](players.md) | `character::defineTrait`, `definePhd` | `editTrait`, `editPhd` | `.available(false)` |
| [Guns](guns.md) | `guns::define(New, From)` | `guns::edit(Gun)` | `items::remove(Gun)` |
| [Projectiles](guns.md) | `projectiles::defineRow(New, From, Edit)` | | |
| [Status effects](status.md) | `status::define(New, From)` | `status::edit(Row)` | stop giving it; rows other rows use should stay |
| [Sandbox settings](sandbox.md) | `Setting::...register()` | `sandbox::set` (this session) | not shown when the mod is gone |
| [World types](worlds.md) | `WorldType::new(...).register()` | | |
| [Bench upgrades](items.md) | planned | | |
| [Textures](assets.md) | mod images (`Image::Mod`) | `replaceTexture` | |
| [Any cooked asset](assets.md) | content pack (`content/` folder) | content pack at the same path | |
| [Effects](effects.md), [sounds](sound.md) | the game's by path; custom files planned | content pack | |
| [Models](models.md) | OBJ files (`models::load`), on items with `items::useModel` | content pack | |
| Animations | the game's by path | content pack | |

## Finding names

Row names come from the game's tables. List them in code (`items::all()`, `recipes::all()`, `npcs::rows()`, `status::all()`, `sandbox::keys()`) or in the console. Asset paths start with `/Game/` and end with the asset's name twice: `/Game/Particles/Niagara_Debris.Niagara_Debris`.

## Removing safely

Rows that other rows point to (an item a recipe makes, a creature a spawn group lists) should be taken out of those places first, or replaced, rather than deleted: a missing row can leave an empty slot or a creature without data. `Entity::of(Row).blocked()` does this for creatures.
