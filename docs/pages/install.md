# Install

SCIENCE! is a single DLL placed next to the game executable. The game loads it at start.

| Install | File | Folder |
| --- | --- | --- |
| Game client | `dwmapi.dll` | `AbioticFactor/Binaries/Win64` |
| Dedicated server | `dsound.dll` | `AbioticFactor/Binaries/Win64` in the server install |

Both are the same DLL under a different name. It detects which executable loaded it.

## Build and install from source

Requires Rust. On Linux the MinGW cross linker is also required (`x86_64-w64-mingw32-gcc`).

```
cargo xtask install
cargo xtask install --server
```

The commands find the game through your Steam libraries. Pass `--game <folder>` or set `SCIENCE_GAME_DIR` (client) or `SCIENCE_SERVER_DIR` (server) if it is somewhere else.

## Linux and Proton

Wine prefers its own built-in copy of these DLLs. Set the Steam launch options so it loads SCIENCE! first.

| Install | Launch options |
| --- | --- |
| Game client | `WINEDLLOVERRIDES="dwmapi=n,b" %command%` |
| Dedicated server | `WINEDLLOVERRIDES="dsound=n,b" %command%` |

Windows needs no extra setting.

## Files

SCIENCE! creates a `SCIENCE` folder next to the executable on its first run, with default files and a `README.txt`. Missing files are created again on later runs.

| Path | Contents |
| --- | --- |
| `SCIENCE/SCIENCE.log` | The log of the current run |
| `SCIENCE/Mods` | Mod DLLs |
| `SCIENCE/Keybinds.ini` | Keybinds, editable |
| `SCIENCE/Settings.ini` | Loader settings |
| `SCIENCE/LoadOrder.ini` | The order mods start in, and which are on or off |
| `SCIENCE/ModSettings.ini` | Values of mod settings from the game's settings menu |
| `SCIENCE/README.txt` | What each file is |
| `SCIENCE/Crashes` | One file per crash report |
| `SCIENCE/Symbols-<stamp>.txt` | Cached engine addresses for this game build |

## Settings.ini

`SCIENCE/Settings.ini` changes loader behaviour. Values are `true` or `false`.

```
[Settings]
SkipIntro=true
ConsoleOnStart=true
```

| Setting | Effect |
| --- | --- |
| `SkipIntro` | Skips the startup movies (engine and studio logos). For testing |
| `ConsoleOnStart` | Opens the console as soon as the game starts |
| `PreviewModsNotice` | Shows the "mods are disabled" note at start. For checking its layout |

## Load order

`SCIENCE/LoadOrder.ini` lists every installed mod. Mods start from top to bottom. A mod always starts after the mods it depends on, wherever it is in the list. Set a mod to `off` to keep it installed without loading it. New mods are added at the end when the game starts.

```
[LoadOrder]
someone.utils=on
yourname.my-mod=on
yourname.old-mod=off
```

A mod that needs a mod set to `off` does not load, and the load error popup says why.

## Official mods

While SCIENCE! is installed, the game does not load official mods (mod.io or local). See the [overview](index.md). Removing SCIENCE! brings them back.

## Remove

```
cargo xtask uninstall
cargo xtask uninstall --server
```

Or delete the DLL. The `SCIENCE` folder is left in place.
