# Custom models

`science::models` builds static meshes in the game from model files, with no Unreal cooking. Put the file in the mod's `assets` folder; [Sciencify](sciencify.md) packs it into the mod's bundle.

```
use science::models::{self, ObjOptions};

let Blade = models::load("models/cube_knife.obj", ObjOptions::default(), None);
world::setMesh(Component, &Blade?.path());
```

| Call | Does |
| --- | --- |
| `models::load(Path, Options, Material)` | reads an OBJ file from the mod's bundle and builds a mesh, once; later calls return the same mesh |
| `models::fromObj(Name, Text, Options, Material)` | the same from OBJ text in code |
| `models::build(Name, Triangles, Material)` | from triangles you make yourself (`Corner { Position, Uv }`) |
| `models::get(Name)` | a mesh built before |
| `models::parseObj(Text, Options)` | the triangles of an OBJ file |

`ObjOptions { Scale, ZUp }`: OBJ files are read in centimetres with Y up, as most tools write them; set `Scale: 100.0` for files in metres and `ZUp: true` for files already in Unreal's axes. Faces with more than three corners are split into triangles. Each face gets its own corners, so edges stay sharp; normals are worked out when the mesh is built. The mesh gets simple collision and one material slot (`Material`, or set later with `render`).

A built mesh is put on components that are already in the world: `SetStaticMesh` on a mesh component, `world::setMesh(Component, &Mesh.path())`, or `Npc::attachPart`.

## Items

To use a model in place of a game item's or actor's model, see [Replacing game assets](replacing.md).

An item shows its model in three places: on the item actor (dropped, or the held actor), in first person (`CurrentFPItemMesh` on the character) and in third person (`TP_ItemInHand`). The game reads the model's path from the item row. Do both of these:

```
let Blade = models::load("models/cube_knife.obj", ObjOptions::default(), None);
items::define("mymod_knife", "knife").map(|Item| Item.meshObject(Blade?).register());
items::useModel("mymod_knife", "models/cube_knife.obj");
```

- `ItemDefinition::meshObject(Mesh)` writes the built mesh's path into the row, so the crafting preview and the item use it when the path can be found.
- `items::useModel(Item, Model)` (call it once, in `start`) puts the model on all three places at run time, whatever the row's path loaded: when the character changes the item in hand (`RefreshSelectedHotbarSlot`, `UpdateTPItemMesh`) and when an item actor starts. `Model` is the name the mesh was built under (the path given to `models::load`).

The model keeps the row's scale (`Scale_FirstPersonMesh`, `Scale_TPHeldMesh`, `Scale_WorldMesh`) and sits on the row's hand sockets, so build it in centimetres with the grip at the origin.

Meshes are built on every machine (also the dedicated server, which uses them for collision). Build them in an `onTables` setup or later: the very first setup runs before the engine can build meshes, and runs again when the main menu loads. Built meshes are kept from the garbage collector; one built before the game instance exists is registered as soon as it does. If the engine frees one anyway, `models::get` and `models::load` notice and build it again.

## Icons

`ItemDefinition::iconImage(Path)` writes a mod image (PNG in the bundle) into the row as the item's icon; the recipe list uses it. `items::useIcon(Item, Path)` (once, in `start`) also puts it on every inventory and hotbar slot that holds the item (`W_InventoryItemSlot_C:UpdateSlot_UI`), whatever the row's path loaded.

## Skinned models and animations

Characters need skinned meshes and animations, which can't be built in the game yet; they come from cooked content packs ([asset overrides](assets.md)). A creature can still get a custom look from static parts on its bones (`Npc::attachPart`).
