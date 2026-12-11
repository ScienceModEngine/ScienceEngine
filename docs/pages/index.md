![SCIENCE!, a mod loader for Abiotic Factor](images/science-banner.png)

# SCIENCE! documentation

SCIENCE! is a mod loader for Abiotic Factor. It is written in Rust and runs on Windows and on Linux through Proton. It also runs on the dedicated server.

Mods are Rust DLLs. A mod can switch off, replace or extend any game event, change event parameters, react to keys and game actions, and add its own keybinds.

To install it, download the installer from the [latest release](https://github.com/ScienceModEngine/ScienceEngine/releases/latest); see [Install](install.md). For help, bug reports and finished mods, join the [SCIENCE! Discord](https://discord.gg/TuvdEyptJn).

[![Join the SCIENCE! Discord](images/join-discord.png)](https://discord.gg/TuvdEyptJn)

## What works

- Loading into the game, hosted games, single player and the dedicated server, on Windows and Linux (Proton).
- [World types](worlds.md) that replace the Facility with another map, and [sandbox settings](sandbox.md) of your own.
- [NPCs and creatures](npcs.md) with behaviours, factions, loot and spawning; [guns and projectiles](guns.md), [status effects](status.md).
- [Items and recipes](items.md), armor and consumables, [players](players.md) (inventory, stats, character creation, traits).
- [Custom models](models.md) from OBJ files, custom icons, [effects](effects.md) and [sound](sound.md), [asset overrides](assets.md).
- [Camera control](camera.md) for cutscenes, a [UI-Manager](ui.md) and [shaders](shaders.md).
- [Event patches](events.md) on any game event or blueprint function, [keys and keybinds](keys.md), [game settings](settings.md).
- [Networking](network.md) between mods and the server, save data, server operators and bans.
- An in-game [console](console.md), load error popups, crash reports that name the mod.
- Mod dependencies and shared interfaces between mods, and direct [engine access](engine.md).
- The [installer](install.md) and mod manager, and [Sciencify](sciencify.md) for building mods. The SDK is on crates.io as [`ScienceEngine`](https://crates.io/crates/ScienceEngine).

## Official mods are off

SCIENCE! replaces the game's built-in mod support. Official mods (mod.io and local mods) change the same game systems SCIENCE! patches, and running both at once can break saves or crash the game. While SCIENCE! is installed, the game does not load official mods. They are not deleted. The Mods button on the title screen shows in red and opens a note that explains this. In the world menus the Mods buttons are disabled, and new or continued worlds start with no official mods, so a world made with them before still opens.

## Planned

- Custom sounds from plain files, and overriding the game's sounds, models and animations.
- Custom maps from cooked levels, on top of the world types that exist now.
- NPCs with custom animations, and NPCs you can talk to and interact with.
- Registering new bench upgrades.

## Pages

- [Install](install.md) SCIENCE! and mods with the installer, also on a dedicated server and with Epic Games launchers.
- [Your first mod](mods.md) shows the smallest working mod; [Sciencify](sciencify.md) makes and builds mod projects.
- [Events](events.md) and [Keys and keybinds](keys.md) cover patching.
- [Add, change, remove](content.md) shows how each kind of game content is made, changed or taken out.
- [Catalog](catalog.md) lists ready-made targets such as title screen buttons.
- [Changelog](changelog.md) lists what each release added.
