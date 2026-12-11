<p align="center"><img src="docs/images/science-banner.png" alt="SCIENCE!, a mod loader for Abiotic Factor" width="100%"></p>

# SCIENCE!

A mod loader for Abiotic Factor, written in Rust. It does what the official mod support can't do yet, and runs on Windows, on Linux through Proton, in hosted games and on the dedicated server.

- World types that replace the Facility with another map.
- NPCs and creatures with their own behaviours, loot and models; items, recipes, guns, projectiles, status effects.
- Custom models from OBJ files, custom icons, effects and sound.
- Camera control for cutscenes, sandbox settings, traits and PhDs.
- Event patches on any game event or blueprint function, keybinds, game settings pages, an in-game console.
- Networking between mods and the server, save data, server operators.
- Sciencify, the build tool for mods, and an installer that manages SCIENCE! and your mods.

<p align="center"><a href="https://discord.gg/TuvdEyptJn"><img src="docs/images/join-discord.png" alt="Join the SCIENCE! Discord" width="100%"></a></p>

Questions, bug reports and finished mods go to the [Discord](https://discord.gg/TuvdEyptJn). Everything else is in the [documentation](https://sciencemodengine.github.io/ScienceEngine/).

## Install

1. Download the installer from the [latest release](https://github.com/ScienceModEngine/ScienceEngine/releases/latest):

   | System | File |
   | --- | --- |
   | Windows | `science-installer.exe` |
   | Linux | `science-installer-linux` (run `chmod +x science-installer-linux` first) |

2. Open it and press **Install** on the Abiotic Factor card.
3. On Linux, the game needs the launch option `WINEDLLOVERRIDES="dwmapi=n,b" %command%`. The installer shows whether it is set and can add it to Steam for you while Steam is closed.
4. Start the game. The Mods button on the title screen turns red, and the tilde key opens the SCIENCE! console.

The installer only needs downloading once: it reads the releases from GitHub each time it opens, so it always installs the newest SCIENCE!. It also updates and uninstalls, and finds Epic Games installs as well as Steam.

**Dedicated server:** press **Install** on the server's card, run `science-installer install --server` on a server without a screen, or upload `science-loader.dll` as `dsound.dll` to a game host. See [Install, dedicated server](https://sciencemodengine.github.io/ScienceEngine/#/install).

While SCIENCE! is installed, the game's official mods are switched off. SCIENCE! patches the same game systems, and running both can break saves or crash the game. Uninstalling brings them back.

## Mods

Open the installer's **Mods** tab and drop a mod on the window: `.scimod` packages, zip, rar and 7z archives (every mod inside) and mod folders all work. The tab turns mods on and off, removes them, and warns when a mod needs another one that is missing.

## Make a mod

Install Sciencify with `cargo install sciencify`, or from the installer's **Tools** tab, which also checks that Rust and the rest of the setup are ready. Mods use the SDK from crates.io, [`ScienceEngine`](https://crates.io/crates/ScienceEngine) (`use science::...` in code). Then:

```
sciencify new my-mod --identity yourname.my-mod
cd my-mod
sciencify install
```

Start with [Your first mod](https://sciencemodengine.github.io/ScienceEngine/#/mods) and [Sciencify](https://sciencemodengine.github.io/ScienceEngine/#/sciencify) in the documentation, and ask in `#mod-development` on the [Discord](https://discord.gg/TuvdEyptJn).

## Documentation

[sciencemodengine.github.io/ScienceEngine](https://sciencemodengine.github.io/ScienceEngine/) covers installing, every part of the mod SDK, the dedicated server and how SCIENCE! works inside. The pages are also in [`docs/pages`](docs/pages).

## Build from source

For working on SCIENCE! itself. Install Rust from [rustup.rs](https://rustup.rs); on Linux also `rustup target add x86_64-pc-windows-gnu` and the MinGW cross compiler (`mingw-w64-gcc`, `gcc-mingw-w64-x86-64` or `mingw64-gcc`). Then:

```
git clone https://github.com/ScienceModEngine/ScienceEngine
cd ScienceEngine
cargo xtask install
```

`cargo xtask install --server` installs on the dedicated server, `cargo xtask uninstall` removes it, `cargo xtask log` prints the log.

## Layout

| Path | What |
| --- | --- |
| `crates/science` | The mod SDK |
| `crates/science-proxy` | The loader DLL |
| `crates/science-engine` | Engine symbols, hooks, reflection, drawing |
| `crates/science-datatype` | The patch type and the event hook |
| `crates/science-key` | Input, keybinds, game actions |
| `crates/science-ui` | The UI-Manager |
| `crates/science-server` | Networking and save data |
| `crates/science-shader` | GPU shaders |
| `crates/science-assets` | Asset overrides and content packs |
| `crates/science-log` | Logging, alerts, crash attribution |
| `crates/science-loadscreen` | The loader screen |
| `crates/science-installer` | The installer |
| `crates/sciencify` | The mod build tool |
| `mods/` | Test mods |
| `xtask` | Build and install commands |
| `docs/` | The documentation site |

SCIENCE! is a community project. It is not made or endorsed by Deep Field Games.
