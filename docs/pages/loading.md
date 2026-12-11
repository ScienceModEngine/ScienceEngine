# Loader phase

SCIENCE! runs a loader phase before the game starts. When the game launches, SCIENCE! holds it at its entry point, before any game code runs and before the splash screen. While it waits, SCIENCE!:

1. reads the game's symbols,
2. installs its hooks,
3. finds the mods in `SCIENCE/Mods` and puts them in load order,
4. runs each mod's `Register` stage.

Then the game starts. Each mod's `Start` runs later, once the engine's core is ready and before the title screen loads.

## The loader screen

On the client, a SCIENCE! window shows the phase: each step, the mod being registered with its own progress, the list of mods, memory use and the latest log lines. It stays up for at least 1.5 seconds so it can be read, then the game's splash screen takes over.

Turn the window off in `SCIENCE/Settings.ini`:

```
LoaderScreen=false
```

The phase still runs; only the window and the short hold are skipped. Closing the window during the phase quits the game, which is a way out if a mod hangs while registering. The dedicated server has no window and writes the phase to `SCIENCE.log`.

## Register

`Register` is an optional stage for changes that must be in place before the game runs. Add it to `scienceMod!` before `Start`:

```
use science::{Loading, Mod, scienceMod};

scienceMod! {
    Identity: "yourname.my-mod",
    Name: "My Mod",
    Side: Both,
    Register: register,
    Start: start,
}

fn register(Science: &Mod, Loading: &Loading) -> Result<(), String> {
    Loading.step("reading tables");
    for Index in 0..10 {
        Loading.progress(Index as f32 / 10.0);
    }
    Ok(())
}
```

`Loading.step(Text)` shows what the mod is doing on the loader screen. `Loading.progress(Fraction)` fills its progress bar, from 0 to 1. Returning `Err` fails the mod: its patches are removed, it does not start, and mods that depend on it fail too.

Mods register in load order, so a mod registers after the mods it depends on.

## What works in Register

The game has not started yet, so there are no engine objects. Use Register to set things up with SCIENCE!:

- event patches, keybinds and mod settings,
- shaders written in code, with `Loading.shader(Name, Source)`; the mod's `.hlsl` files are compiled here too,
- native hooks (`science::engine::hook`) on functions the game runs during start-up,
- published interfaces for other mods,
- UI panels, which show once the game draws.

Finding or loading objects, making names and strings, and calling game functions are not available. Those calls return nothing and write a warning to the log. Do them in `Start`.

## When things are ready

A mod's `Start` runs as soon as the engine core is up, before the game has made its engine object, game instance or first world, and before the mods that start after it. SCIENCE! tells mods when the next stages are reached:

```
fn start(Science: &Mod) -> Result<(), String> {
    Science.onReady(|| science::info("every mod has started"));
    Science.onEngineReady(|| science::info("the engine and game instance exist"));
    Science.onTitleScreen(|| science::info("the main menu is up"));
    Ok(())
}
```

| Event | When | How often |
| --- | --- | --- |
| `onReady` | Every mod has started (or failed): all mods, their interfaces and their table setups exist. Use it to look at the other mods ([which mods are here](mods.md)) | once |
| `onEngineReady` | The game's engine object and game instance exist, on the game and on the dedicated server | once |
| `onTitleScreen` | The main menu was built (game only): at start and every time the game goes back to it | every time |

Subscribing after an event already happened runs the handler right away, so `onReady` and `onEngineReady` work from anywhere. Handlers run on the game thread. A mod that fails to start loses its subscriptions. For maps and players use `onMapLoad`, `onJoin` and the other [network events](network.md).

## Planned

- Custom maps and other content that has to be registered before the game loads its assets.
