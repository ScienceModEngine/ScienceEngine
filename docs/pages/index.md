# SCIENCE!

SCIENCE! is a mod loader for Abiotic Factor. It is written in Rust and runs on Windows and on Linux through Proton. It also runs on the dedicated server.

Mods are Rust DLLs. A mod can switch off, replace or extend any game event, change event parameters, react to keys and game actions, and add its own keybinds.

## What works

- Loading into the game client and the dedicated server.
- Event patches: extend, override and remove, with access to parameters.
- Keys: raw key patches, game actions, rebindable keybinds.
- An in-game console on the tilde key, with logs and commands.
- A popup in the bottom right corner when a mod fails to load.
- Error and crash reports that name the mod involved.
- Mod dependencies and shared interfaces between mods.
- Direct engine access for anything without a SCIENCE! feature.

## Official mods are off

SCIENCE! replaces the game's built-in mod support. Official mods (mod.io and local mods) change the same game systems SCIENCE! patches, and running both at once can break saves or crash the game. While SCIENCE! is installed, the game does not load official mods. They are not deleted. The Mods button on the title screen shows in red and opens a note that explains this.

## Planned

- Mod list matching between server and client, and custom messages between them.
- Custom maps.
- Custom NPCs with custom animations.
- A mod manager for installing and updating mods.

## Pages

- [Install](install.md) the loader.
- [Your first mod](mods.md) shows the smallest working mod.
- [Events](events.md) and [Keys and keybinds](keys.md) cover patching.
- [Catalog](catalog.md) lists ready-made targets such as title screen buttons.
