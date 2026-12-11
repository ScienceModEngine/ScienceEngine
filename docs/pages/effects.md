# Effects

`science::effects` spawns the game's particle effects. The game's effects are Niagara systems, most of them in `/Game/Particles/`.

```
use science::effects;

effects::spawn("/Game/Particles/Trailer/Niagara_Portal_BurstOnce.Niagara_Portal_BurstOnce", [0.0, 0.0, 200.0]);
effects::breakEffect(Cube.object());
```

Effects are drawn on the machine that spawns them. To show one to every player, spawn it on every machine (for example in a `Both` mod reacting to a replicated change or a [network](network.md) message), or call `effects::broadcast` on the server. A dedicated server draws nothing.

## Spawning

| Call | Does |
| --- | --- |
| `effects::spawn(Path, Location)` | an effect at a point; it removes itself when it ends |
| `effects::spawnWith(Path, Transform)` | the same with a rotation and scale |
| `effects::attach(Path, Target, Socket, Offset)` | an effect that follows an actor or component; `Socket` may be empty |
| `effects::broadcast(Path, Location, Sound)` | server: every player sees the effect and hears the optional sound (the game's own multicast) |

An `Effect` can be changed after it starts: `setFloat`, `setInt`, `setBool`, `setColor`, `setVector`, `setPosition` and `setMesh` set the effect's user parameters by name (for example `BloodColorPrimary` on `Niagara_Blood_Impact_Alien`), `setBounds` fixes its bounds, `stop` lets it finish and `kill` ends it at once.

## The break effect

When the game's props break they burst into debris and play a crash: `/Game/Particles/Niagara_Debris` filled with meshes from the `DT_Debris` table, sized to the prop, with `sound::BreakSound`.

| Call | Does |
| --- | --- |
| `effects::breakEffect(Target)` | debris sized to an actor or component, and the break sound |
| `effects::debris(Target, Row)` | only the debris; `Row` is a `DT_Debris` row, `effects::GenericDebris` is the game's |
| `effects::bounds(Target)` | the centre and half size of an actor or component |

Call it where the thing breaks on every machine. For the game's breakables that is a patch on `Abiotic_GenericDestructible_BP_C:OnRep_Broken`, which runs on the server and on every player's machine. The breakable's own sound is its `BreakSFX` property.
