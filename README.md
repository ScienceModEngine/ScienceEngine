# SCIENCE!

A mod loader for Abiotic Factor, written in Rust. It runs on Windows, on Linux through Proton, and on the dedicated server. Mods are Rust DLLs.

- Event patches: extend, override or remove any game event, with access to its parameters.
- Keys: keybinds that show in the game's keybind settings, key and action patches.
- Game settings: mods add sliders and checkboxes to the game's settings pages.
- An in-game console on the tilde key, load error popups, crash reports that name the mod.
- Mod dependencies, shared interfaces between mods, and a load order file.
- Direct engine access for anything without a SCIENCE! feature.
- Sciencify, a build tool for mods with compiled asset bundles.

While SCIENCE! is installed, the game's official mods are switched off. SCIENCE! patches the same game systems, and running both can break saves or crash the game.

## Install

SCIENCE! is built from source and installed as one DLL next to the game's executable. The install command finds the game through your Steam libraries.

### Windows

1. Install Rust from [rustup.rs](https://rustup.rs). Accept the default setup, including the Visual Studio C++ build tools it asks for.
2. Download SCIENCE! and install it:

   ```
   git clone https://github.com/ScienceModEngine/ScienceEngine
   cd ScienceEngine
   cargo xtask install
   ```

3. Start Abiotic Factor from Steam as usual.

This puts `dwmapi.dll` in `steamapps\common\AbioticFactor\AbioticFactor\Binaries\Win64`. Nothing else needs to be set.

### Linux (Steam with Proton)

1. Install Rust from [rustup.rs](https://rustup.rs), then add the Windows target:

   ```
   rustup target add x86_64-pc-windows-gnu
   ```

2. Install the MinGW cross compiler:

   | Distribution | Command |
   | --- | --- |
   | Arch, CachyOS, Manjaro | `sudo pacman -S mingw-w64-gcc` |
   | Debian, Ubuntu, Mint | `sudo apt install gcc-mingw-w64-x86-64` |
   | Fedora | `sudo dnf install mingw64-gcc` |

3. Download SCIENCE! and install it:

   ```
   git clone https://github.com/ScienceModEngine/ScienceEngine
   cd ScienceEngine
   cargo xtask install
   ```

4. In Steam, open Abiotic Factor > Properties > General > Launch Options and enter:

   ```
   WINEDLLOVERRIDES="dwmapi=n,b" %command%
   ```

   Proton uses its own copy of `dwmapi.dll` unless told otherwise. This line makes it load SCIENCE! first.

5. Start Abiotic Factor from Steam.

### Dedicated server

Install with `cargo xtask install --server`. This puts SCIENCE! next to the server as `dsound.dll`. On Linux, give the server the launch option `WINEDLLOVERRIDES="dsound=n,b" %command%`.

### Check that it works

- The Mods button on the title screen is red.
- The tilde key (left of 1) opens the SCIENCE! console.
- `cargo xtask log` prints `SCIENCE/SCIENCE.log` from the game folder.

### If the game is not found

Pass the folder that contains `AbioticFactor-Win64-Shipping.exe`:

```
cargo xtask install --game "/path/to/AbioticFactor/Binaries/Win64"
```

Or set `SCIENCE_GAME_DIR` (`SCIENCE_SERVER_DIR` for the server) to that folder.

### Update

Run `git pull`, then `cargo xtask install` again. Close the game first on Windows.

### Uninstall

Run `cargo xtask uninstall` (add `--server` for the server), or delete `dwmapi.dll` from the game folder. On Linux, also remove the launch option. The `SCIENCE` folder with logs, settings and mods stays until you delete it. Official mods work again once SCIENCE! is removed.

## Make a mod

```
cargo install --path crates/sciencify
sciencify new my-mod --identity yourname.my-mod
cd my-mod
sciencify install
```

## Documentation

The `docs` folder is the documentation site. Open `docs/index.html` through a web server, for example `python3 -m http.server` inside `docs`.

## Layout

| Path | What |
| --- | --- |
| `crates/science` | The mod SDK |
| `crates/science-log` | Logging, alerts, crash attribution |
| `crates/science-engine` | Engine symbols, hooks, reflection, drawing |
| `crates/science-datatype` | The patch type and the event hook |
| `crates/science-key` | Input, keybinds, game actions |
| `crates/science-proxy` | The loader DLL |
| `crates/sciencify` | The mod build tool |
| `mods/` | Test mods |
| `xtask` | Build and install commands |
| `docs/` | Documentation site |
