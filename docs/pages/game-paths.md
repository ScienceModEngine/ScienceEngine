# Finding game assets

Mods use the game's own assets by path: textures, materials, meshes, sounds, effects, blueprint classes and data tables. The files stay in each player's copy of the game; the mod only names them. This page shows what a path looks like and how to find the one you need.

## What a path looks like

Unreal names every asset by its package and the object inside it:

```
/Game/Textures/GUI/Icons/icon_discord.icon_discord
```

- `/Game/` is the game's content folder (`AbioticFactor/Content/` in the game's packages). Engine content starts with `/Engine/`.
- `/Game/Textures/GUI/Icons/icon_discord` is the package: the asset's file, without `.uasset`.
- `.icon_discord` is the object in the package. For an asset it has the same name as the package, which is why the name appears twice.

| Kind | Example |
| --- | --- |
| Texture | `/Game/Textures/GUI/Icons/icon_discord.icon_discord` |
| Material | `/Game/Models/Items/Deployable/M_Makeshift_Crate.M_Makeshift_Crate` |
| Sound | `/Game/Audio/UI/Crafting/crafting_finish_Cue.crafting_finish_Cue` |
| Niagara effect | `/Game/Particles/Niagara_Debris.Niagara_Debris` |
| Data table | `/Game/Blueprints/DataTables/DT_Recipes.DT_Recipes` |
| Blueprint class | `/Game/Blueprints/Items/Abiotic_Item_ParentBP.Abiotic_Item_ParentBP_C` |
| Map | `/Game/Maps/Facility` |
| Engine mesh | `/Engine/BasicShapes/Cube.Cube` |
| Native class | `/Script/Engine.StaticMeshActor` |
| Class default object | `/Script/Engine.Default__KismetSystemLibrary` |

### Blueprint classes end in `_C`

A blueprint asset holds a class with `_C` added to its name. `Abiotic_Item_ParentBP` is the blueprint; `Abiotic_Item_ParentBP_C` is the class the game spawns. Use the `_C` path to spawn actors (`world::spawn`) and to check classes (`isAPath`). [Event](events.md) names use the class name without the package, such as `Abiotic_PlayerCharacter_C:UpdateTPItemMesh`.

### Native classes

Classes written in C++ have no package file. Their path is `/Script/<module>.<class>`: `/Script/Engine.DataTable`, `/Script/Engine.Texture2D`, `/Script/AbioticFactor.AbioticWorldSettings`. `Default__<class>` is the class default object, on which library functions are called (see [Engine access](engine.md)).

### Which form to use

- Give the full path (`package.Object`) to `Object::find`, `Object::load`, `Table::find`, `Image::Game`, `Font::Game`, `Material::find`, `sound::play`, `effects::spawn` and `world::spawn`.
- `replaceTexture` and `onAssetLoad` also take the package path alone and add the object name themselves. They ignore case.
- Maps are named by their package: `/Game/Maps/Facility`.
- Paths can change when the game updates. Check what `find` and `load` return instead of assuming the asset is there.

## Paths in data table rows

Many rows name assets by path instead of holding them, and the game loads the asset when it needs it. These are soft references. Item rows have `InventoryIcon` (a texture), `WorldStaticMesh` (a mesh) and `ItemClass` (a blueprint class); NPC rows have `NPCSpawnClass`; projectile rows have `OptionalProjectileClass`. Reading a row is often the quickest way to find the asset the game uses for something:

```
use science::items;

let Row = items::row("pistol_security").ok_or("no such item")?;
for Field in ["InventoryIcon", "WorldStaticMesh", "ItemClass"] {
    science::info(&format!("{Field}: {:?}", items::softPath(&Row, Field)));
}
```

`items::softPath(Row, Field)` reads a soft path from any row, not only items, and returns it as `package.Object`, or `None` when the field is empty or is not a soft reference. `Value::setAsset(Field, Path)` writes one. The same works for any table:

```
use science::table::Table;

let Npcs = Table::find(science::npcs::NpcTable).ok_or("no NPC table")?;
for Name in Npcs.names() {
    if let Some(Row) = Npcs.row(&Name) {
        science::info(&format!("{Name}: {:?}", science::items::softPath(&Row, "NPCSpawnClass")));
    }
}
```

Field names come from the row's struct; `Value::has(Name)` checks one. The game's packages show every field (below). Row names come from `Table::names()`, `items::all()` and the other lists in [Adding, changing and removing content](content.md). See [Data tables](tables.md) for reading and changing rows.

## Finding paths while the game runs

The [console](console.md) shows what the game is doing, by class and function name:

| Command | Shows |
| --- | --- |
| `events <text>` | Events seen so far whose name contains the text, as `Class:Function`, such as `W_SettingsPage_Keybinds_C:Construct` |
| `watch <text>` | Each matching event as it runs. `watch off` stops it |
| `params <event>` | The event's parameters with their types and offsets |

A class name such as `W_SettingsPage_Keybinds_C` tells you which blueprint is involved: the asset is `W_SettingsPage_Keybinds`. The console has no command that lists asset paths, but a few lines of mod code print them.

The class path of the object an event runs on:

```
Science.extendEvent("W_SettingsPage_Keybinds_C:Construct", |Event| {
    if let Some(Class) = Event.object().and_then(|Found| Found.class()) {
        science::info(&Class.path());
    }
});
```

Opening the keybind settings then logs `/Game/Blueprints/Widgets/MenuSystem/W_SettingsPage_Keybinds.W_SettingsPage_Keybinds_C`.

Every loaded object of a class:

```
use science::engine::Object;

for Texture in Object::all("/Script/Engine.Texture2D") {
    let Path = Texture.path();
    if Path.contains("/Icons/") {
        science::info(&Path);
    }
}
```

`Object::all` lists only what is loaded now, so first do the thing in game that uses the asset (open the menu, hold the item). `engine::actorsOf(ClassPath)` lists the actors of a class in the current world, and `className()` names an object's class.

## Looking inside the game's packages

The game's content is in `AbioticFactor/Content/Paks` (`pakchunk0-Windows.pak` with its `.utoc` and `.ucas`). Community tools built on CUE4Parse, such as FModel, open these files read-only. They list every package, show data tables and blueprints as text, and preview textures, meshes and sounds. It is the easiest way to browse the folders, read a row's field names and get an asset's exact name.

- Set the engine version to Unreal Engine 5.4.
- The packages are unversioned, so the tool also needs a mappings file (`.usmap`) made for the game's current build to read their properties.
- The packages are not encrypted; no key is needed.

A package in the tool becomes a path like this:

| In the tool | In a mod |
| --- | --- |
| `AbioticFactor/Content/Textures/GUI/Icons/icon_discord.uasset` | `/Game/Textures/GUI/Icons/icon_discord.icon_discord` |
| `AbioticFactor/Content/Blueprints/Items/Abiotic_Item_ParentBP.uasset` | `/Game/Blueprints/Items/Abiotic_Item_ParentBP.Abiotic_Item_ParentBP_C` (its class) |
| `AbioticFactor/Content/Maps/Facility.umap` | `/Game/Maps/Facility` |
| `Engine/Content/BasicShapes/Cube.uasset` | `/Engine/BasicShapes/Cube.Cube` |

> Study only. Use these tools to learn names, paths and how the game is built. Never export files from the game into a mod, edited or not: mods use game assets by path and ship only files their authors made. See [Files in your mod](mod-assets.md).

## Common paths

These paths are already used by the SDK. Most have a constant; use it in code.

| Asset | Path | Constant |
| --- | --- | --- |
| All items (composite table) | `/Game/Blueprints/Items/ItemTable_Global.ItemTable_Global` | `items::GlobalTable` |
| Recipe substitutes | `/Game/Blueprints/Items/ItemTable_RecipeSubstitutes.ItemTable_RecipeSubstitutes` | `items::SubstituteTable` |
| Recipes | `/Game/Blueprints/DataTables/DT_Recipes.DT_Recipes` | `recipes::RecipeTable` |
| Bench upgrades | `/Game/Blueprints/DataTables/DT_BenchUpgrades.DT_BenchUpgrades` | `benches::UpgradeTable` |
| NPCs | `/Game/Blueprints/DataTables/DT_NPCList.DT_NPCList` | `npcs::NpcTable` |
| NPC spawns | `/Game/Blueprints/DataTables/DT_NPCSpawns.DT_NPCSpawns` | `npcs::SpawnTable` |
| Status effects | `/Game/Blueprints/DataTables/BuffsDebuffs/DT_BuffsDebuffs.DT_BuffsDebuffs` | `status::StatusTable` |
| Loot pools | `/Game/Blueprints/DataTables/DT_Salvage.DT_Salvage` | `loot::SalvageTable` |
| Projectiles | `/Game/Blueprints/DataTables/DT_Projectiles.DT_Projectiles` | `projectiles::ProjectileTable` |
| Traits | `/Game/Blueprints/DataTables/Traits/DT_Traits.DT_Traits` | `character::TraitTable` |
| PhDs | `/Game/Blueprints/DataTables/Traits/DT_PhDs.DT_PhDs` | `character::PhdTable` |
| Sandbox options | `/Game/Blueprints/DataTables/DT_SandboxOptions.DT_SandboxOptions` | `sandbox::OptionsTable` |
| Debris meshes | `/Game/Blueprints/DataTables/DT_Debris.DT_Debris` | `effects::DebrisTable` |
| Player character | `/Game/Blueprints/Characters/Abiotic_PlayerCharacter.Abiotic_PlayerCharacter_C` | `player::CharacterClass` |
| NPC base class | `/Game/Blueprints/Characters/NPCs/NPC_Base_ParentBP.NPC_Base_ParentBP_C` | `npcs::NpcClass` |
| NPC controller | `/Game/Blueprints/Characters/NPCs/Abiotic_AI_Controller_ParentBP.Abiotic_AI_Controller_ParentBP_C` | `npcs::ControllerClass` |
| Item actor | `/Game/Blueprints/Items/Abiotic_Item_ParentBP.Abiotic_Item_ParentBP_C` | `items::ItemActorClass` |
| Crafting bench | `/Game/Blueprints/DeployedObjects/Furniture/AbioticDeployed_CraftingBench_ParentBP.AbioticDeployed_CraftingBench_ParentBP_C` | `benches::BenchClass` |
| Projectile base | `/Game/Blueprints/Projectiles/AbioticProjectile_ParentBP.AbioticProjectile_ParentBP_C` | `projectiles::ProjectileClass` |
| Blunt damage | `/Game/Blueprints/DamageTypes/DamageType_Blunt.DamageType_Blunt_C` | `npcs::KillDamageType` |
| Title screen widget | `/Game/Blueprints/Widgets/MenuSystem/W_MainMenu_Initial.W_MainMenu_Initial_C` | |
| Facility map | `/Game/Maps/Facility` | `worlds::FacilityMap` |
| Empty map | `/Game/Maps/Empty` | `worlds::EmptyMap` |
| Break effect | `/Game/Particles/Niagara_Debris.Niagara_Debris` | `effects::DebrisEffect` |
| Break sound | `/Game/Audio/Deployables/break_furniture_Cue.break_furniture_Cue` | `sound::BreakSound` |
| Glass break sound | `/Game/Audio/Environment/Glass/glass_break_Cue.glass_break_Cue` | `sound::GlassBreakSound` |
| Crafting sound | `/Game/Audio/UI/Crafting/crafting_finish_Cue.crafting_finish_Cue` | `sound::CraftedSound` |
| Cracked wood material | `/Game/Models/Items/Deployable/M_Makeshift_Crate.M_Makeshift_Crate` | `world::CrackedWoodMaterial` |
| Discord icon | `/Game/Textures/GUI/Icons/icon_discord.icon_discord` | |
| Engine cube | `/Engine/BasicShapes/Cube.Cube` | `world::CubeMesh` |
| White grid texture | `/Engine/EngineMaterials/DefaultWhiteGrid.DefaultWhiteGrid` | `world::WhiteGridTexture` |
