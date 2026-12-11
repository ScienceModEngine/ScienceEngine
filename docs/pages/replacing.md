# Replacing game assets

This page shows how to make the game use something else in place of one of its own assets: a texture, a model, a material, a sound, a row of data, or any cooked asset. Each section gives the ways that work, a short example, where the code must run, whether it lasts across map loads, and its limits. The table at the end sums it up.

The game finds its assets by path, such as `/Game/Textures/GUI/ItemIcons/itemicon_hammer` ([finding game assets](game-paths.md) shows how to find one). There are three ways to put something else in place:

- change the asset after it loads: its pixels (`replaceTexture`) or its properties (`onAssetLoad`);
- change what points at it: a row of a data table, or the mesh, material or sound set on an object;
- give the game another file at the same path: a content pack. Only this way needs cooked Unreal content.

## Where a replacement runs

Every machine keeps its own copy of the game's assets and tables: each player's game, and the server. In single player and in a hosted game, the player's game is also the server. A replacement only changes the copy on the machines where the mod runs, which its [side](mods.md) decides.

- Looks (textures, materials, sounds) only matter where something is drawn or heard: the players' games. A `Client` mod is enough, and each player can choose. A dedicated server draws nothing and plays no sound.
- Anything the game uses for play (rows, collision, blueprints) must be the same on every machine: use a `Both` mod. The server refuses players whose `Both` mods differ from its own.

## What lasts across map loads

When the map changes, the game frees most assets, tables and actors, and loads them again when it needs them.

- Replacements SCIENCE! applies on every load last for the whole session: `replaceTexture`, `onAssetLoad`, `onTables` changes, `items::useModel`, `items::useIcon` and content packs.
- Changes made on one object last as long as that object: `world::setMesh`, `world::setMaterial`, `applyTo`, `Npc::setBody`, `attachPart` and actor fields. Make them each time such an object starts, from a `ReceiveBeginPlay` [event patch](events.md) or a creature's `onSpawn`.

## Textures and icons

### Every use of a texture

`replaceTexture` puts a mod image in place of a game texture. SCIENCE! swaps the pixels of the texture itself, so every material, widget and icon that uses it shows the image.

```
use science::ui::Image;

fn start(Science: &Mod) -> Result<(), String> {
    Science.replaceTexture("/Game/Textures/GUI/ItemIcons/itemicon_hammer", Image::Mod("icons/hammer.png"));
    Ok(())
}
```

The image is a PNG in the mod's `assets` folder, compiled by [Sciencify](sciencify.md) ([files in your mod](mod-assets.md)). [Icons and images](icons.md) covers every kind of icon and the image sizes to use. The target is the texture's package path; the object name after a dot may be added. To find the icon texture of an item, read its row: `items::row("weapon_pipe").and_then(|Row| items::softPath(&Row, "InventoryIcon"))`.

- **Runs on:** players' games, in a `Client` or `Both` mod. On a dedicated server the call does nothing. Call it in `Register` or `Start`.
- **Map loads:** lasts. A texture that is already loaded is swapped as soon as the engine has started (or at once, when the call comes later), and again each time the game loads it.
- **Limits:** the source must be a mod image (`Image::Mod`); a game texture as the source is refused with a warning in the log. Only 2D textures (`Texture2D`) can be replaced. The image may have another size than the original. It is kept uncompressed at one size (no smaller mip levels), so keep it no larger than needed. It is made for colour images; for textures that hold other data, such as normal maps, check the result in game. A texture shared by several items or materials changes for all of them. When two mods replace the same texture, the one that registered last wins.

### One item's icon

To change the icon of one item only, change its row instead of the texture:

- `icon(Path)` on an [item definition](items.md) points the row at another texture that has a file: one of the game's, or one from a content pack.
- `iconImage(Path)` writes a mod image into the row (the recipe list uses it), and `items::useIcon(Item, Path)`, called once in `start`, puts the image on every inventory and hotbar slot that holds the item. Both are needed, for the reason given under models below.

```
fn setup() {
    items::define("weapon_pipe", "weapon_pipe").map(|Item| Item.iconImage("icons/pipe.png").register());
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.onTables(setup);
    items::useIcon("weapon_pipe", "icons/pipe.png");
    Ok(())
}
```

- **Runs on:** players' games. A `Client` mod is enough when only the icon changes; changes to other fields of the row belong in a `Both` mod.
- **Map loads:** lasts. SCIENCE! runs the `onTables` setup again when the table is reloaded, and `useIcon` is an event patch.
- **Limits:** `useIcon` covers inventory and hotbar slots. Other places use the path in the row.

## Models

### Item models

An item's model is the static mesh named in its row (`WorldStaticMesh`). The game shows it on the ground, in first person and in third person.

- Another existing mesh: `mesh(Path)` on an item definition, with the path of a game mesh or one from a content pack.
- A model file: build it with `models::load` ([custom models](models.md)), write it into the row with `meshObject(Mesh)`, and call `items::useModel(Item, Model)` once in `start`.

Both work on the game's own items, not only on new ones:

```
use science::models::{self, ObjOptions};

fn setup() {
    if let Some(Pipe) = models::load("models/pipe.obj", ObjOptions::default(), None) {
        items::define("weapon_pipe", "weapon_pipe").map(|Item| Item.meshObject(Pipe).register());
    }
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.onTables(setup);
    items::useModel("weapon_pipe", "models/pipe.obj");
    Ok(())
}
```

- **Runs on:** every machine, in a `Both` mod. Meshes are also built on the dedicated server, which uses them for collision.
- **Map loads:** lasts.
- **Limits:** static meshes only. Guns are shown with a skinned mesh that their animations move, and worn items with a skinned mesh too; a new look for those needs a content pack (`wornMesh(Path)` points a worn item at another existing skinned mesh). The model keeps the row's scale and hand sockets ([custom models](models.md#items)).

### Why built meshes need a run-time swap

The game loads models by path: the row holds a path, and the game loads the asset behind it when it needs it. A game mesh, or a mesh from a content pack, has a file behind its path, so this works anywhere. A mesh built in the game from an OBJ file exists only in memory: it has a path, but no file. Where the game loads that path, it can come back empty, and the item keeps its old model or shows none.

So `items::useModel` also sets the mesh on the item's components directly, while the game runs: when the character changes the item in hand (`RefreshSelectedHotbarSlot`, `UpdateTPItemMesh`) and when an item actor starts. Images from `iconImage` have no file either, which is why `items::useIcon` does the same for inventory slots.

### Meshes on actors

Any static mesh component can be given another mesh while the game runs:

- `world::setMesh(Component, Path)` loads the mesh by path: a game mesh, one from a content pack, or a built mesh's `path()`.
- `SetStaticMesh` takes the mesh object itself: `Component.call("SetStaticMesh", ...)` with `setObject("NewMesh", Mesh)`.

To change every actor of a class, patch its `ReceiveBeginPlay` ([events](events.md)) and set the mesh there. Here every generic breakable gets a mesh built earlier with `models::load`:

```
Science.extendEvent("Abiotic_GenericDestructible_BP_C:ReceiveBeginPlay", |Event| {
    let Component = Event.object().and_then(|Found| Found.getObject("StaticMesh"));
    if let (Some(Component), Some(Crate)) = (Component, models::get("models/crate.obj")) {
        world::setMobility(Component, 2);
        world::setMesh(Component, &Crate.path());
    }
});
```

- **Runs on:** every machine that shows the actor. A mesh set this way is not sent over the network, so run it on each player's game, and on the server too when collision matters (a `Both` mod).
- **Map loads:** ends with the actor. The `ReceiveBeginPlay` patch sets it again on each new one.
- **Limits:** static mesh components only. Components placed as static may refuse a new mesh; make them movable first with `world::setMobility(Component, 2)`, as above. Collision follows the new mesh.

### Creatures

A creature's body is a skinned mesh on its `Mesh` component. Two calls change it, on one creature at a time:

- `Npc::setBody(Mesh, AnimClass)` gives it another skinned mesh and, optionally, another animation blueprint. Both must use the same skeleton as the original (humans, robots, pests and the big beasts each share one). A skinned mesh of your own comes from a content pack.
- `Npc::attachPart(Mesh, Bone, Offset, Scale)` fixes a static mesh to a bone: a game mesh, a packed one or a built one. With `hideBody(true)` a creature can be made only of parts.

Call them from `onSpawn`, which runs on every machine for each creature of the type:

```
use science::entities::Entity;
use science::models::{self, ObjOptions};

Entity::of("Pest")
    .onSpawn(|Who| {
        if let Some(Hat) = models::load("models/hat.obj", ObjOptions::default(), None) {
            Who.attachPart(&Hat.path(), "head", [0.0, 0.0, 10.0], 1.0);
        }
    })
    .register();
```

- **Runs on:** every machine, in a `Both` mod. Bodies and parts are not sent over the network.
- **Map loads:** per creature; `onSpawn` makes it again for each new one.
- **Limits:** a mesh on another skeleton breaks the animations. A part is an actor of its own, without collision; `attachPart` returns it as an `Actor`. See [NPCs and creatures](npcs.md).

## Materials and colours

`science::render` changes the materials on meshes:

- `Material::find(Path)` finds a game material. `world::setMaterial(Component, Slot, Found.0)` puts it on one slot of a mesh component.
- `instance()` makes a dynamic instance of a material, whose parameters can then be changed: `scalar(Name, Value)`, `vector(Name, Color)` and `texture(Name, Texture)`. The texture is `Texture::Game(Path)`, `Texture::Mod(Path)` (a mod image), `Texture::Object(Object)` or `Texture::Shader(Element)` (the output of a [shader](shaders.md) element).
- `applyTo(Target, Slot)` puts the instance on a component, or on that slot of every mesh of an actor.
- `world::setScalarOnMaterials(Component, Name, Value)` sets one scalar on all materials of a component.
- `render::captureShows(Capture, Flag, Show)` turns one show flag of a scene capture on or off while it runs (`"Decals"`, `"Fog"`, `"Bloom"` and the other engine show flag names). The game's captures switch some off: the inventory character preview has no decals, for example.

```
use science::render::{Material, Texture};

if let Some(Look) = Material::find(world::CrackedWoodMaterial).and_then(|Found| Found.instance()) {
    Look.texture("Texture", Texture::Mod("textures/planks.png")).scalar(world::WearParameter, 0.3).applyTo(Component, 0);
    Look.release();
}
```

Parameter names belong to each material. The crate material above has `Texture` and the wear parameter `Durability` ([wear and cracks](world.md)). The character materials made from `/Game/Models/Characters/M_AbioticCharacter_Master` have, among others, `Texture`, `Color`, `Roughness` and `Metallic`.

- **Runs on:** players' games; a `Client` mod is enough. Mod images do not exist on a dedicated server, which draws nothing.
- **Map loads:** ends with the actor. Apply it again from a `ReceiveBeginPlay` patch or `onSpawn`.
- **Limits:** only parameters the material has can be set; other names change nothing. A new kind of material needs a content pack. To change a game material everywhere, replace its textures with `replaceTexture`, or the material itself with a content pack. An instance is kept from the garbage collector until `release()`: call it once the instance is applied, the mesh keeps it alive from then on.

## Sounds

Sounds from plain files are planned. For now a sound is replaced by pointing the game at another sound it has, or with a content pack. [Sounds](custom-sounds.md) covers this in full, with events that carry a sound and how to cook your own.

Rows: guns and other items play the `FireSound` of their weapon data (for food and drink it is the sound of using it). `fireSound(Path)` sets it on a gun, and `setAsset("FireSound", Path)` inside `weapon(...)` on any item:

```
use science::{guns, sound};

fn setup() {
    guns::edit("pistol_security").map(|Gun| Gun.fireSound(sound::GlassBreakSound).register());
}
```

Actor fields: some actors keep the sound they play in a field, such as `BreakSFX` on the generic breakable (by default the glass break). Write the sound object into it as its address:

```
Science.extendEvent("Abiotic_GenericDestructible_BP_C:ReceiveBeginPlay", |Event| {
    if let (Some(Found), Some(Crash)) = (Event.object(), sound::asset(sound::BreakSound)) {
        Found.set::<usize>("BreakSFX", Crash.address());
    }
});
```

Whole sounds: a cooked sound in a content pack, at the path of a game sound, replaces it everywhere it plays. To make a game sound louder or quieter everywhere, change it as it loads (`onAssetLoad`, below).

- **Runs on:** row changes in a `Both` mod: the shooter's game plays its own row's sound, and the other players hear the sound the server sends. Actor fields and content packs on every player's game that should play the new sound. A dedicated server plays no sound.
- **Map loads:** row changes and content packs last; actor fields end with the actor.
- **Limits:** only sounds the game has, or that a content pack brings. A sound a blueprint plays without a field can only be replaced with a content pack.

## Data

Most of what the game shows comes from rows of data tables: names, descriptions, stats, and the paths of icons, meshes, sounds and classes. Changing a row changes every use of it, with no asset work. [Data tables](tables.md) explains how changes are made and kept, and [add, change, remove](content.md) lists the call for each kind of content.

```
use science::entities::Entity;
use science::{items, status};

fn setup() {
    items::define("weapon_pipe", "weapon_pipe").map(|Item| Item.name("Lead Pipe").icon("/Game/Textures/GUI/ItemIcons/itemicon_hammer").register());
    status::edit("Buff_WellFed").map(|Row| Row.name("Stuffed").register());
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.onTables(setup);
    Entity::of("Pest").name("Hopper").register();
    Ok(())
}
```

- `items::define(Item, Item)`, `guns::edit`, `status::edit` and `Entity::of` change the game's own rows; their `edit` reaches any field. `Entity` builders are registered in `start` and make their own table setup.
- `Value::setAsset(Field, Path)` points any asset field of a row at another asset by path, whether the field holds a path or a loaded object.

- **Runs on:** every machine, in a `Both` mod. Only row names travel over the network, not their contents, so the server and every player need the same change.
- **Map loads:** lasts. The game reloads tables from disk when a map loads, and SCIENCE! runs the `onTables` setup again each time.
- **Limits:** a path must lead to something the game can load: its own assets, or a content pack's. Mod images and built meshes need `iconImage` with `useIcon`, and `meshObject` with `useModel` (see above). Objects that already exist may keep values they copied from the row when they were made (a gun reads its magazine size when the item is set up); new ones get the change. If the mod fails to load, SCIENCE! undoes its table changes.

## Whole assets: content packs

For anything the calls above cannot reach (a gun's model, a new skinned body, animations, a material, a blueprint), a mod ships cooked Unreal content: a `.pak` with its `.utoc` and `.ucas`, made with the Abiotic Factor Mod Editor or Unreal Engine 5.4. Put the files in the mod's `content` folder ([asset overrides](assets.md) shows the layout); Sciencify copies them into the build, the install and the package.

- An asset at the same path as a game asset replaces it, everywhere the game loads that path.
- An asset at a new path is added. Load it by path from code (`world::setMesh`, `Npc::setBody`, `sound::play`) or from a row (`mesh(Path)`, `fireSound(Path)`).

SCIENCE! mounts every `.pak` in the mod's `content` folder when the engine starts, before mods start, at priority 1000 plus the mod's place in the load order. That is above the game's own content, so a pack wins over the game, and a mod later in the load order wins over an earlier one.

- **Runs on:** every machine where the mod loads, the dedicated server included. Packs that only change looks can be in a `Client` mod. Packs that change play (collision, blueprints, data assets) belong in a `Both` mod, so the server and the players load the same assets.
- **Map loads:** lasts for the whole session.
- **Limits:** needs cooked content made for the game's engine version (Unreal Engine 5.4). Assets the game loaded before the mount are not replaced; most game content, including maps, items and characters, loads later. A replacement must fit where the original is used: the same kind of asset, a skinned mesh on the same skeleton, a blueprint with the variables and functions other assets call. The mod must be installed in its own folder, `SCIENCE/Mods/<mod>/`, named like the mod's DLL, as [Sciencify](sciencify.md) does. Every asset in a pack at a game path replaces that game asset, so a pack holds only the assets you mean to replace and your new ones.

## Changing an asset as it loads

`onAssetLoad` runs mod code each time a game asset is loaded. The handler gets the loaded object and can change its properties with the [engine API](engine.md). Use it when the asset should stay, but one of its settings should change for every use. This makes the props' break sound quieter:

```
Science.onAssetLoad(sound::BreakSound, |Cue| {
    Cue.set::<f32>("VolumeMultiplier", 0.5);
});
```

The path is the asset's package path, optionally followed by `.ObjectName` (for a blueprint class, the name ending in `_C`). SCIENCE! sees the asset when it finishes loading, then runs the handler on the game thread at the next engine event, once for each loaded copy. An asset that is already loaded gets the handler as soon as the engine has started (or at once, when it is registered later).

- **Runs on:** every machine where the mod loads, the dedicated server included.
- **Map loads:** lasts. The handler runs again each time the asset is loaded again.
- **Limits:** only assets loaded from files (the game's or a content pack's), not objects made at run time. The handler runs just after the load, so code that uses the asset in that same moment can still see the old values. Some settings are only read when the engine prepares the asset for drawing or playing, so changing them later may show nothing. It cannot change cooked data such as the shape of a mesh: use a content pack for that, and `replaceTexture` for pixels.

## Turning a mod off or removing it

Replacing never changes the game's files. Swapped pixels, changed rows, meshes and materials set on objects, and mounted content packs exist only in the memory of the running game. Turn the mod off (the tick box in the [installer](install.md), or `off` in `SCIENCE/LoadOrder.ini`) or remove it, and the next start shows the game's own assets again. Mods are not unloaded while the game runs: the change takes effect when the game or the server starts again.

If a mod fails while loading, SCIENCE! undoes what it can at once. It removes the mod's event patches (so `useModel` and `useIcon` stop), its UI and images, and its table changes, and it stops its texture replacements and `onAssetLoad` handlers for assets loaded from then on. What was already done stays until the game replaces it: a swapped texture keeps the mod's pixels until the game loads it again, a component keeps the mesh or material it was given, and the mod's content packs, mounted before its `Start` ran, stay mounted until the game closes.

A `Both` mod must be the same on the server and on every player's game. When one side turns it off, the server refuses the player and lists what differs ([networking](network.md)).

## Your own work only

SCIENCE! mods never ship files taken from the game. A replacement image, model, sound or content pack must be your own work. A game texture, mesh or sound extracted, edited and shipped back is still the game's file, even when changed.

To reuse something of the game's, point at it by path (`/Game/...`): every player already has it, and nothing is copied. A content pack must not hold the game's assets either, not even ones your project needed while you made your own.

## Which way to use

| I want to change | Use | Needs cooked content? | Works on server, hosted, single player? |
| --- | --- | --- | --- |
| A texture or icon, everywhere it shows | `replaceTexture` with a mod image | No | Hosted and single player: yes. A dedicated server skips it. A `Client` mod is enough |
| One item's icon | `icon(Path)` for a texture with a file; `iconImage` and `items::useIcon` for a mod image | No | Yes, all three. A `Client` mod is enough |
| An item's model | `mesh(Path)` for a mesh with a file; `models::load`, `meshObject` and `items::useModel` for an OBJ file | No | Yes, all three, in a `Both` mod |
| A gun's model or a worn model | a content pack; `wornMesh(Path)` for another existing skinned mesh | Yes, for a new look | Yes, all three, in a `Both` mod |
| The mesh of actors in the world | `world::setMesh` or `SetStaticMesh`, from a `ReceiveBeginPlay` patch | No | Yes, all three; run it on every machine |
| A creature's look | `Npc::setBody` and `attachPart`, from `onSpawn` | For a new skinned body, yes | Yes, all three, in a `Both` mod |
| The material or colour of an object | `render`: `instance`, `scalar`, `vector`, `texture`, `applyTo` | No | Hosted and single player: yes. Not needed on a dedicated server |
| A game material everywhere | `replaceTexture` on its textures, or a content pack | For the material itself, yes | Yes, all three |
| A gun's or item's sound | `fireSound(Path)` or `setAsset("FireSound", Path)` in `onTables` | Only for a sound the game does not have | Yes, all three, in a `Both` mod |
| A sound an actor plays | its field, for example `BreakSFX` | Only for a sound the game does not have | Hosted and single player: yes. A dedicated server plays no sound |
| A sound everywhere | a content pack at the sound's path | Yes | Yes, all three; only players hear it |
| Names, stats and asset paths in rows | `onTables` with `items`, `guns`, `status`, `Table`; `Entity` in `start` | No | Yes, all three, in a `Both` mod |
| Properties of an asset, for every use | `onAssetLoad` | No | Yes, all three, the dedicated server included |
| Any other asset (models, animations, blueprints) | a content pack at the asset's path | Yes | Yes, all three; a `Both` mod when it changes play |
