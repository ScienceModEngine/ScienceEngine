# Install

SCIENCE! is a single DLL placed next to the game executable. The game loads it at start.

| Install | File | Folder |
| --- | --- | --- |
| Game client | `dwmapi.dll` | `AbioticFactor/Binaries/Win64` |
| Dedicated server | `dsound.dll` | `AbioticFactor/Binaries/Win64` in the server install |

Both are the same DLL under a different name. It detects which executable loaded it.

## Windows

1. Install Rust from [rustup.rs](https://rustup.rs) with the default setup, including the Visual Studio C++ build tools.
2. Run:

```
git clone https://github.com/ScienceModEngine/ScienceEngine
cd ScienceEngine
cargo xtask install
```

3. Start the game from Steam. Nothing else needs to be set.

## Linux (Steam with Proton)

1. Install Rust from [rustup.rs](https://rustup.rs), then run `rustup target add x86_64-pc-windows-gnu`.
2. Install the MinGW cross compiler.

| Distribution | Command |
| --- | --- |
| Arch, CachyOS, Manjaro | `sudo pacman -S mingw-w64-gcc` |
| Debian, Ubuntu, Mint | `sudo apt install gcc-mingw-w64-x86-64` |
| Fedora | `sudo dnf install mingw64-gcc` |

3. Run:

```
git clone https://github.com/ScienceModEngine/ScienceEngine
cd ScienceEngine
cargo xtask install
```

4. In Steam, open Abiotic Factor > Properties > General > Launch Options and enter `WINEDLLOVERRIDES="dwmapi=n,b" %command%`. Proton uses its own copy of the DLL unless told otherwise.
5. Start the game from Steam.

## Dedicated server

`cargo xtask install --server` installs SCIENCE! next to the server as `dsound.dll`. On Linux the server needs the launch option `WINEDLLOVERRIDES="dsound=n,b" %command%`.

## Check that it works

The Mods button on the title screen is red, and the tilde key opens the console. `cargo xtask log` prints the log.

## Other locations

The install command finds the game through your Steam libraries. Otherwise pass `--game <folder>` (the folder with `AbioticFactor-Win64-Shipping.exe`) or set `SCIENCE_GAME_DIR`, or `SCIENCE_SERVER_DIR` for the server.

## Update

Run `git pull`, then `cargo xtask install` again. On Windows close the game first.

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
