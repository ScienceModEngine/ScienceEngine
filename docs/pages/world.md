# World and actors

To swap meshes and materials on the game's actors, see [Replacing game assets](replacing.md).

`science::world` puts things into the world: actors of any class, meshes, lights, and damage.

```
use science::world::{self, Transform};

let Plate = world::meshActor(world::CubeMesh, Transform::at([0.0, 0.0, 300000.0]).scaled([100.0, 100.0, 1.0]));
world::pointLight([0.0, 0.0, 301200.0], 80000.0, 6000.0, [1.0, 0.97, 0.9, 1.0]);
```

## Spawning

| Call | Does |
| --- | --- |
| `world::spawn(ClassPath, Transform)` | spawns an actor of a class, given by path (`/Script/Engine.StaticMeshActor`, `/Game/.../Thing.Thing_C`) |
| `world::spawnWith(ClassPath, Transform, Prepare)` | the same, with a chance to set properties before the actor starts, as the game does with its own spawns |
| `world::meshActor(Mesh, Transform)` | a movable static mesh; engine shapes are `CubeMesh`, `PlaneMesh`, `SphereMesh`, `CylinderMesh` |
| `world::pointLight(Location, Intensity, Radius, Color)` | a point light |

A `Transform` is a location with an optional rotation (`rotated(Pitch, Yaw, Roll)`, degrees) and scale (`scaled`). Unreal units are centimetres.

Actors from classes the game replicates (pickups, breakables, deployables) are spawned on the server and appear on every player's machine. Plain meshes and lights are not replicated: spawn them on every machine, for example from a `Both` mod reacting to a [network](network.md) message.

## Actors

An `Actor` has `location`, `setLocation`, `setScale`, `setHidden`, `setCollision`, `destroy`, `distanceTo` and `component(Name)` for its components. For components: `world::setMesh(Component, Mesh)`, `world::setMaterial(Component, Slot, Material)`, `world::setMobility(Component, Mobility)`.

## Damage

`world::pointDamage(Target, Amount, DamageTypeClass, Causer)` damages an actor on the server the way a weapon hit does. The game's characters, breakables and deployables only react to point and radial damage, and only to the game's own damage types, for example `/Game/Blueprints/DamageTypes/DamageType_Blunt.DamageType_Blunt_C`.

## Breakables

The game's generic breakable, `/Game/Blueprints/Environment/Destructibles/Abiotic_GenericDestructible_BP.Abiotic_GenericDestructible_BP_C`, has `Health` and breaks at zero. Spawn it on the server with `spawnWith`, set `Health` before it starts, and give its `StaticMesh` component any mesh on every machine.

## Wear and cracks

The game draws cracks on deployables with a material parameter, `Durability`: 0 is undamaged, 1 is about to break. Materials made from the game's item material have it; `world::CrackedWoodMaterial` is one with wood cracks. The generic breakable does not set it, so a mod does it itself:

- `Actor::setWear(Damage)` sets it on every mesh of an actor; `world::setWear(Component, Damage)` on one component.
- Patch `Abiotic_GenericDestructible_BP_C:OnRep_Health` and set the wear from `Health`. It runs on the server and on every player's machine when the health changes.

The `debug-plate` test mod (`mods/debug-plate`) does this for its cube: a dynamic instance of the crate material (`science::render`) with the engine's white grid texture, and the wear set from the health on each hit.
