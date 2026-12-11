# How it works

## Loading

The game executable imports a few functions from `dwmapi.dll`, and the server imports from `dsound.dll`. Neither is a protected system DLL, so Windows loads the copy next to the executable first. The SCIENCE! DLL exports the same functions and forwards each call to the real system DLL. When it loads, it starts its own thread and does the rest there, outside the loader lock.

## Finding the engine

Abiotic Factor ships its program database (PDB) with the executable. SCIENCE! reads engine function addresses from it by name and caches them per build in `SCIENCE/Symbols-<stamp>.txt`. No byte pattern scanning is used. A game update with a new build stamp reads the PDB again.

## Hooks

| Hook | Used for |
| --- | --- |
| `UObject::ProcessEvent` | Event patches and game actions |
| `UGameViewportClient::PostRender` | Drawing the console and popups on the debug canvas, above the game menus |
| The game window's message procedure | Keys, mouse buttons, wheel, keybinds |

Function hooks are inline detours. Other threads are paused and the process heap is held while a hook is written.

## Crates

| Crate | Role |
| --- | --- |
| `science` | The mod SDK, on crates.io as `ScienceEngine`: `scienceMod!`, `Mod`, `Event`, the game modules (items, NPCs, world, camera...), and the C ABI table |
| `science-log` | Log, history, alerts, crash attribution |
| `science-engine` | PDB symbols, detours, names, reflection, canvas drawing, data table tracking |
| `science-datatype` | The patch type shared by events and keys, and the ProcessEvent and blueprint interpreter hooks |
| `science-key` | Window input, key patches, keybinds, game actions |
| `science-ui` | The UI-Manager: panels, textures, fonts, drawing |
| `science-loadscreen` | The loader screen shown while SCIENCE! starts |
| `science-server` | Networking, join checks, mod save data, game events |
| `science-shader` | GPU shaders and screen effects |
| `science-assets` | Content packs, texture swaps, asset load hooks |
| `science-proxy` | The DLL itself: exports, start-up, console, popups, mod loading, world types, server commands |
| `science-installer` | The installer and mod manager |
| `sciencify` | The mod build tool, on crates.io |
| `xtask` | Build, install and PDB search commands for working on SCIENCE! |

## Mod ABI

Mods talk to SCIENCE! through a table of C functions, so a mod and the loader do not need the same Rust compiler version. The table has a version number and only grows: new functions are added at the end. A mod built for an older supported version keeps working. A mod built for a newer version than the loader is refused with a clear reason.

## Reading the game

`cargo xtask symbols <text>` searches the PDB for engine symbols. In game, `events`, `watch` and `params` show event names and parameter layouts.
