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
| `models::loadParts(Path, Options, Material)` | one mesh per group (`o` or `g` line) of an OBJ file, as `(name, mesh)` |
| `models::parseObjParts(Text, Options)` | the triangles of each group |

`ObjOptions { Scale, ZUp }`: OBJ files are read in centimetres with Y up, as most tools write them; set `Scale: 100.0` for files in metres and `ZUp: true` for files written with Z up. Faces are read the usual OBJ way, counter-clockwise seen from outside (what Blender and most tools export). Faces with more than three corners are split into triangles. Each face gets its own corners, so edges stay sharp; normals are worked out when the mesh is built. The mesh gets simple collision and one material slot (`Material`, or set later with `render`).

A built mesh is put on components that are already in the world: `SetStaticMesh` on a mesh component, `world::setMeshObject(Component, Mesh)`, `world::meshActorOf(Mesh, Transform)` for a new actor, or `Npc::attachModel` to give a creature a body made from the model.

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

## Bodies that animate

In the game, every creature and player is a skinned mesh: its animation blueprint moves a skeleton, and each vertex of the mesh follows the bones it is weighted to, so the mesh bends. A model from a file has no skin weights, but it can still move with every one of the game's animations by riding the skeleton in parts.

Split the model into groups named after the bones they should follow, and model it standing in the skeleton's rest pose. `Npc::wearModel(Path, Material)` hides the creature's own body (its skeleton keeps animating), puts each group on its bone and keeps it in the same place relative to that bone as in the rest pose. Walking, attacking and dying then move the parts like a jointed figure: right for robots, armour and anything rigid. Groups not named after a bone follow the root.

```
Entity::new("mymod_robot", "Zombie")
    .onSpawn(|Robot| { Robot.wearModel("models/robot.obj", None); })
    .register();
```

The rest pose is the skeleton's own pose, not the T-pose of any other tool. `science::bodies::skeletonObj(Body)` writes the skeleton of a body as an OBJ file, one small cube per bone named after it, to model around; `bodies::skeleton(Body)` lists the bones with their parents and rest poses. The human skeleton (zombies, soldiers, scientists, the players) faces +X with +Y on its right, which is x front, z right and y up in an OBJ file. The debug plate's `models/robot.obj` is an example.

Bodies that bend smoothly with the game's own animations need a skeletal mesh made for the same skeleton, cooked in a content pack ([asset overrides](assets.md)), with `Npc::setBody`. A model with its own skeleton and its own animations can be used without cooking: see [animated models](#animated-models).

| Call | Does |
| --- | --- |
| `bodies::skeleton(Body)`, `rest(Body, Bone)`, `hasBone`, `rootBone` | the bones of a skinned mesh component and their rest poses (body space) |
| `bodies::attach(Owner, Body, Mesh, Bone, Placement, HideFromOwner)` | a mesh component on `Owner` that follows `Bone`, placed where `Placement` puts it in the rest pose |
| `bodies::attachRelative(...)`, `remove(Part)` | the same placed relative to the bone, and taking a part off |
| `bodies::hideSkin(Owner, Hidden)` | hides every skinned mesh of an actor (modular clothes too) |
| `bodies::Pose` | position, rotation (quaternion) and scale, with `then` and `inverse` |

## Animated models

A model with its own skeleton, skin weights and animation clips, exported from Blender or any tool as glTF (`.gltf` or `.glb`), plays in the game and bends as it plays. Put the file in the mod's `assets` folder; Sciencify compiles it into the bundle (the build says how many animated models it found).

```
use science::skinned;

let Blob = skinned::spawn("models/blob.glb", Transform::at([0.0, 0.0, 100.0]), None)?;
Blob.play("Wobble", true, 1.0);
```

| Call | Does |
| --- | --- |
| `skinned::spawn(Path, Transform, Material)` | the model in the world, on this machine, in its rest pose |
| `skinned::attach(Actor, Path, Material, Transform)` | the model as a component of an existing actor, placed relative to its root: it moves, hides and goes away with that actor. Use it for a creature's body |
| `skinned::on(Actor)` | the animated models on an actor |
| `play(Clip, Loop, Speed)`, `stop()`, `playing()` | plays one of the file's clips by name, stops in the rest pose, the clip playing |
| `play(Clip, false, Speed)` | plays once and holds the last frame (a death pose) |
| `setScale(Scale)`, `setHidden(Hidden)`, `mesh()`, `actor()`, `destroy()` | size, hiding, the mesh component (for materials), the actor it is on, removing it (an attached model removes only its component) |
| `skinned::load(Path)` | the model's data: `clips()`, `bones()`, `clipLength(Clip)` |

What is read from the file: the first mesh with a skin (all its triangle primitives), positions, normals, the first UV set, up to four joints and weights per vertex, the skeleton with its rest pose and inverse bind matrices, and every animation's translation, rotation and scale tracks (linear and step; cubic spline uses its key values). Materials and textures in the file are ignored; give a material in code. glTF is Y up in metres; models arrive Z up in centimetres, with the model's front (+Z in glTF) along the actor's +X.

The mesh is skinned on the processor about 60 times a second, which suits props and creatures of a few thousand vertices. It is shown on each machine separately: spawn it on every machine that should see it (for example from a [network](network.md) message), and start clips there.

The debug plate's "Animated cube" console shows `models/wobble.gltf`: a column on a three-bone spine with its own Wobble and Spin clips.

### A creature with its own body

A creature made with `science::entities` can wear an animated model instead of the game's mesh: on every machine, in its `onSpawn`, attach the model to the creature, hide the game's mesh, and pick a clip from what the creature is doing. The debug plate's Critter (`mods/debug-plate/src/critter.rs`) does this:

```
let Body = skinned::attach(Who.actor(), "models/critter.gltf", Material, Transform::at([0.0, 0.0, -HalfHeight]))?;
bodies::hideSkin(Who.object(), true);
Body.play("Idle", true, 1.0);
```

It plays Run while it moves, Watch when a player is near, and Death once when it dies (`*:LocalPerformDeathSequence` runs on every machine), and it hides its body as soon as the corpse is harvested (`*:OnRep_IsGibbed`). The model goes away with the creature.

Some tips from building it:

- Let the engine turn the creature: `bOrientRotationToMovement` while it runs, a focal point on its controller (`K2_SetFocalPoint`) with `bUseControllerDesiredRotation` while it watches. Setting the rotation yourself a few times a second looks shaky.
- Movement input (`AddMovementInput`) lasts one frame. Steer often (the critter steers every 10 ms) and turn braking off while it runs (`BrakingDecelerationWalking` and `BrakingFrictionFactor` 0), or it slows down on every frame without input.
- `SetAnimRootMotionTranslationScale(0)` stops the hidden body's hit reactions from shoving the creature.
- The game marks harvesting with the `CutDamage` parameter on the creature's own materials (0 to 1). The critter reads it and switches its own texture to one with more cuts at 0.15, 0.45 and 0.75.

Its fleeing runs on the server and works where there is no navigation mesh.

## Painting on bodies

A decal paints an image onto whatever surface is under it, so a decal fixed to a bone shows on the skin and moves with it: on a face it follows the head and the jaw, instead of floating like a separate model. `bodies::decal(Owner, Body, Material, Bone, Placement, Size)` places one (each machine); `bodies::decalMaterial(Image)` makes a decal material from a mod image with the game's decal master. `Size` is half the box: depth, width, height in centimetres; the image faces along the placement's +X.

## Worn gear

Worn armour is skinned too: the game puts the row's `WorldSkeletalMesh` on the player's body for that slot. `items::useWornModel` shows a model on a bone instead, on every machine, while the item is worn:

```
items::useWornModel("my_helmet", items::WornModel {
    Model: world::CubeMesh.to_string(),
    Bone: "head".to_string(),
    Offset: [2.0, 0.0, 11.0],
    Scale: [0.3; 3],
});
```

`items::useWornDecal(Item, WornDecal { Image, Bone, Offset, Size, Turn })` paints an image on the body instead, while the item is worn: face paint, tattoos, badges. The debug plate's Debug Face Paint is one. Your own head is hidden from you in first person, so you see your own paint in the inventory's character preview: SCIENCE! turns decals on for your preview while you wear one (the game's preview leaves them off).

`Model` is a game or engine mesh path, or a model file in the mod. `Offset` is from the bone's rest position, in body space (centimetres; x front, y right, z up on the human skeleton). The slot's own worn mesh is hidden while the model shows (also after the game finishes loading it), and comes back when the item is taken off. The model follows the same visibility rules as the game's gear (your own player does not see it in first person; other players do), it shows in the inventory's character preview, and the preview is taken again after each change. For the item itself (on the ground, in the hand, the icon), use `useModel` and `useIcon` with the same model.
