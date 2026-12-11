# World types

A world type replaces the game's map. A world that uses one never loads the Facility: SCIENCE! opens the mod's map instead, by default the game's empty map, and the mod builds the world in it.

```
use science::worlds::WorldType;

fn start(Science: &Mod) -> Result<(), String> {
    WorldType::new("science.debug-plate.flat", "Debug Flat World")
        .describe("A flat, lit grid with a breakable cube, for testing.")
        .spawnAt([0.0, 0.0, 200.0])
        .onBuild(buildFlatWorld)
        .register();
    Ok(())
}
```

Register world types in `Start`, in a `Both` mod: the server needs the type to open the map, and every player needs it to build their side of the world.

## Choosing a world type

When a mod registers a world type, the sandbox settings get a **World Type** setting under the World heading, with Facility (the normal game) and every registered type. Pick it while creating a world. The game saves it in the world's `SandboxSettings.ini`.

On a dedicated server, set it in the world's `SandboxSettings.ini`:

```
[SandboxSettings]
ScienceWorldType=science.debug-plate.flat
```

or with the launch option `-ScienceWorldType=science.debug-plate.flat`. Either the key or the number the settings page stores works. A world whose type no loaded mod provides opens the Facility, with a warning in the log.

## What SCIENCE! does

- Opens the type's map instead of the Facility: on a dedicated server, when hosting and in singleplayer.
- On the server, before the game's world setup: turns saving on for the map (the game only saves the Facility by itself), adds a player start and the game's world start at the spawn point (new players appear there), and the day and night manager (time, weather, autosave).
- On each machine that draws the world: a sun, a sky and a sky light, unless the type has `daylight(false)`.
- On each machine that draws the world: the crafting menu's 3D item preview (`3D_ItemDisplay_BP`, which the Facility map has placed in it), linked to the player's controller.
- Runs `onBuild` on the server after the game's world setup, and on each joining player's machine when the world's settings arrive.

## Building the world

`onBuild` runs on every machine. Spawn actors the game replicates (breakables, items, deployables) only on the server (`net::isServer()`); spawn meshes and lights on every machine. Build the ground with `world::floor`, so players stay in step with the server. See [World and actors](world.md).

| Call | Does |
| --- | --- |
| `map(Path)` | the map to open, default `/Game/Maps/Empty` |
| `spawnAt(Location)` | where new players appear, default `[0, 0, 200]` |
| `daylight(On)` | add the sun, sky and sky light, default on |
| `worlds::isActive(Key)` | true when the current world uses this type |
| `worlds::active()` | the current world's type value, 0 for the Facility |
| `worlds::isCustom()` | true when the current world uses any mod world type |

## Saves

The game saves each map in its own file in the world's folder (`WorldSave_Empty.sav` for the empty map), next to `WorldSave_Facility.sav`. Changing a world's type keeps both: the Facility save is untouched and comes back when the type is set back to Facility. Player saves are per world, not per map: after a world's type changes, returning players start at their last position from the other map. New players appear at the spawn point.

## Not there yet

A mod world has none of the Facility's content: no enemies, story, vendors or level streaming. The mod adds what it needs.
