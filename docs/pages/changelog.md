# Changelog

## 0.1.4

- First run creates the `SCIENCE` folder with `Settings.ini`, `LoadOrder.ini` and `README.txt`.
- `LoadOrder.ini`: start order and on/off for each mod.
- Mods can add sliders and checkboxes to the game's settings pages (`addSetting`), with values saved in `ModSettings.ini`.
- Sciencify, the build tool for mods: new, check, build, install, package, with compiled asset bundles.
- Sharper text in the console and popups: text is drawn at its real size instead of scaled up.
- Mod ABI version 5.

## 0.1.3

- Mod dependencies (`Depends`, `Optional`) with version requirements, start order and clear load errors.
- Interfaces: library mods publish tables of functions; other mods import them.
- Official mods are switched off while SCIENCE! is installed. The title screen Mods button is red and shows a note with a close button.
- The console hides detailed start-up lines; `verbose on` shows them.
- Mod ABI version 4.

## 0.1.2

- Engine access for mods (`science::engine`): find and load objects, read and write properties, call functions with parameters, look up and call native functions by name, native hooks, run code on the game thread.
- Mods can be split into parts in separate files (`Parts: [...]`).
- `SkipIntro` setting skips the startup movies.
- Mod ABI version 3. The ABI now only grows: mods built for version 2 still load.

## 0.1.1

- Keybinds appear in the game's keybind settings with readable names and can be changed there.
- `keybindIn` places a keybind in an existing game section (`KeybindSection`) or a new named section.
- Mod ABI version 2 (keybind sections). Rebuild mods against this version.
- Keybinds can be unbound (`None` in `Keybinds.ini`).
- `Settings.ini` with `ConsoleOnStart`.
- Fixed a crash ("pure virtual function being called") about a minute after the console or a popup was first shown. The console font was freed by the engine's garbage collector while still in use.
- Exception reports no longer blame SCIENCE! for a module handle found on the stack.

## 0.1.0

- Loader DLL for the game client (`dwmapi.dll`) and the dedicated server (`dsound.dll`).
- Engine addresses from the game's PDB, cached per build.
- Event patches: extend, override, remove, parameter access, chains.
- Keys: raw key patches with key remapping, game action patches, keybinds in `Keybinds.ini`.
- In-game console on tilde with log view and commands.
- Load error popup.
- Mod identity and side (client, server, both).
- Catalog: `TitleButton`, `Action`, `Key`.
- Crash attribution by mod.
