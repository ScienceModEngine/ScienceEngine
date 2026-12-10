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

Requires Rust. Building from Linux also needs the `x86_64-pc-windows-gnu` target and MinGW (`x86_64-w64-mingw32-gcc`).

```
cargo xtask install
cargo xtask install --server
```

On Linux set the Steam launch options to `WINEDLLOVERRIDES="dwmapi=n,b" %command%` for the game and `WINEDLLOVERRIDES="dsound=n,b" %command%` for the dedicated server.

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
