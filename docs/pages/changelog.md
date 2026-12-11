# Changelog

## 0.1.14

- `science::raw`: engine access with no wrappers for library makers: list a class's fields and functions, parent classes, whether an object is still alive, raw `ProcessEvent` calls, new objects of any class, memory reads, writes and patches (code and virtual tables), and globals. See [Engine access](engine.md#raw-access). Mod ABI 15.
- Game commands in the console: `give`, `summon`, `effect`, `god` and `ids`, with Minecraft-style targets (`@s`, `@p`, `@a`, `@r` or a name). Everything has an id: `abiotic:duct-tape` for the game's own, the mod's name for a mod's rows (`debug-plate:debug-bread`). See [In-game console](console.md#game-commands).
- `SCIENCE/Autoexec.txt`: console commands to run each time a world loads.
- `skinned::attach` puts an animated model on an existing actor as one of its components, so it moves, hides and is removed with that actor (a creature's body). `skinned::on(Actor)` lists them, `Animated::setHidden` hides one. `Animated` now holds the actor and the mesh component (`Holder`, `Mesh`). See [Custom models](models.md#animated-models).
- Fix: mod keybinds no longer fire while you type. In the SCIENCE! console, letters such as F typed into the console instead of running a keybind; in the game's own text boxes (chat, names) keybinds and key patches wait.
- Debug plate: a Critter console calls a small creature with its own model and Idle, Watch, Run and Death animations. It watches you from a distance, runs away when you come close or hit it, falls over when it dies, shows cuts while you harvest it, and vanishes when it is gibbed. Its code (`mods/debug-plate/src/critter.rs`) is a worked example of a custom creature.
- Debug plate: joins the address in `SCIENCE/game-test-join.txt` once from the main menu, then deletes the file.
- The shader test mod starts hidden; F6 shows its panels.

## 0.1.13

- `science::modifiers`: changes to a player that can be taken back one by one. The first is `Modifier::InventorySlots`, extra backpack slots on top of what the backpack gives. See [Players](players.md#modifiers).
- Equipment: every gear slot is supported (`items::Slot`, including both trinket slots), `ItemDefinition::slot`, `Player::equipped`, `equipment` and `isWearing`, and `player::onEquip` / `onUnequip` events.
- Items: `interactText` (the prompt word) and `worldScale` (the size on the ground).
- Models built from files can be used directly: `world::meshActorOf`, `world::setMeshObject` and `Npc::attachModel`.
- Models that animate: `Npc::wearModel` puts a model file's parts on the bones they are named after, so a custom body moves with all of the creature's own animations. `science::bodies` reads skeletons and rest poses and attaches meshes to bones; `skeletonObj` writes a skeleton to model around. `models::loadParts` splits an OBJ file by group.
- Worn gear can show a model: `items::useWornModel` puts a model on a bone while an item is worn (the debug plate's Debug Helmet is a cube model over the head).
- Interactable structures: `science::interact` defines things players use with the interact key (prompt, outline, use on the server), with a model of your own. See [Interactable structures](interact.md).
- Animated models: glTF files with their own skeleton, skin weights and clips are compiled by Sciencify and play in the game with `science::skinned`, bending as they animate. See [Custom models](models.md#animated-models).
- Fix: `items::useModel` only changes items lying in the world. It also changed the hidden actor the game uses for a held or equipped item, which made custom food unusable for a few seconds and could stop it being eaten or offered.
- Fix: material instances made with `Material::instance()` no longer disappear when the map changes (a model's texture made on the main menu showed as untextured in game).
- `items::alwaysUsable(Item)` lets an item be used whenever it is held.
- `render::captureShows(Capture, Flag, Show)`: turns a show flag of a scene capture on or off while it runs. See [Replacing game assets](replacing.md#materials-and-colours).
- Fix: models built from OBJ files (`models::build`, `load`, `loadParts`) drew the engine's gray checker instead of their material. The mesh's section did not find its material slot. Custom item models, worn models and interactable structures now show their materials and textures.
- Fix: worn face paint (`items::useWornDecal`) now shows on your own character in the inventory preview.
- Fix: the loader checks that an object still exists before reading or calling it, so a mod that kept an object from the previous map gets nothing back instead of crashing the game.
- `world::floor`: static meshes for players to stand on, built on every machine. See [World and actors](world.md#spawning).
- Fix: food could not be eaten or offered in the debug flat world (left click shoved, no offer menu). The plate was a movable mesh built on each machine, so the server stopped correcting the player's position, and the held food's actor was spawned too far from the player to reach them. The plate is now a `world::floor`.
- Item effects: `items::consumeEffect`, `onConsume`, `whileHeld`, `whileCarried`, `whileWorn` give status effects or modifiers. New modifiers `Speed`, `Jump` and `Gravity`. `status::onTick` and `status::regenerate` for effects over time. See [Items and recipes](items.md#item-effects).
- Painting on bodies: `bodies::decal` and `items::useWornDecal` put an image on a character's skin that moves with it (face paint, tattoos). See [Custom models](models.md#painting-on-bodies).
- Fake players: `science::bots` spawns server-run players that wear gear, hold items and walk, seen by everyone like real players. See [Players](players.md#fake-players).
- Fix: when an inventory shrinks (a modifier removed), the items that no longer fit drop at the player's feet instead of being flung away.
- Ideas: `Recipe::idea(Difficulty)`, `tryItems(Items)` (the extra items offered on the IDEA screen) and `unlockOnPickup`, with `Player::giveIdea` and `hasIdea`. See [Items and recipes](items.md#ideas).
- Fix: the crafting preview showed the sky as a bright background in custom world types.
- Fix: models built from files were black; their normals are now computed when they are built.
- Fix: items with a mod icon (`items::useIcon`) could not be dragged in the inventory. The icon replaced the slot's icon material, which the game reads to start a drag; it now goes into that material the way the game's icons do.
- Fix: items made by `Player::give` and `items::spawn` get full durability from their row when the game leaves them at zero (zero counts as broken).
- Fix: `items::useModel` no longer changes the hidden logic actor of equipped gear, which could make custom gear refuse to swap or drop off.
- Worn models (`items::useWornModel`) show in the inventory's character preview, in third person (they follow the game's switch for emotes and other third-person views) and to other players; the game's own worn mesh stays hidden after it finishes loading.
- Fix (loader): queued game-thread tasks no longer run inside other tasks. A task that held a lock across an engine call could freeze the game.
- Fix (loader): the game window is hooked once the engine is ready; hooking it during start-up could stall the game.
- Fix: OBJ faces are read counter-clockwise, as Blender and other tools write them; before, such models showed inside out. `ZUp: true` files are no longer mirrored.
- Fix: `Npc::attachPart` snaps the part to the bone's rotation as documented.
- `character::skipCreationWhen` skips character creation only while a condition holds.
- Debug plate (test mod): a "Debug Plate" world setting, off by default, turns the plate on for that world and skips character creation; buttons on the plate run each test (knife, hammer, cube, Leyak, camera, gear for every slot, a robot entity with a custom model, shader UI, shaded models, network ping).
- Installer: Up and Down buttons change the mod load order; the installer can install itself as an app (Start menu or app menu, desktop shortcut) and then update itself when a newer one is released.
- Fix: with a custom item model (`items::useModel`), other items could show the custom model after switching; the hand model now follows the hotbar slot being equipped.
- Lifecycle events: `Science.onReady` (every mod has started), `onEngineReady` (the engine and game instance exist) and `onTitleScreen` (the main menu is up). See [Loader phase](loading.md). ABI 14.

## 0.1.12

- Servers and hosted worlds refuse players without SCIENCE!, telling them which version to install and where to get it. `AllowPlayersWithoutScience=true` in `SCIENCE/Settings.ini` lets them in.
- `science::mods` lists the mods in this game or server, the server's mods and each player's, so a mod can adapt to the mods it plays with (ABI 13).
- New guides: [Files in your mod](mod-assets.md), [Finding game assets](game-paths.md), [Icons and images](icons.md), [Sounds: game, custom and replaced](custom-sounds.md) and [Replacing game assets](replacing.md).
- Fix: `entities::isPlayer` and the `IgnorePlayers` behaviour looked for the player class at a wrong path, so they never matched players.
- The title screen says "SCIENCE! Edition" in its bottom left corner, in the game's own title font.
- Press Up, Up, Down, Down, Left, Right, Left, Right anywhere in the game.
- Fix: `noclip` no longer makes walls and objects disappear. It used to switch your collision off, which the game also uses to know which parts of the map to keep loaded; now walls just stop blocking you.
- Fix: turning `noclip` off goes back to flying when you were flying before, instead of dropping you.

## 0.1.11

- Sciencify sets up a new mod completely: `sciencify new` downloads the SDK and installs SCIENCE! in the game when it is missing, `sciencify install` does the same before copying the mod, and `sciencify setup` installs or updates SCIENCE! by itself (`--server`, `--game`, `--force`). On Linux it names the Proton launch option and any missing Rust setup.
- New projects ask for `ScienceEngine = "0.1"`, so they get the newest compatible SDK.
- The documentation site has the Abiotic Factor look: the game's fonts (from their open-source releases), the dark lab palette, hazard stripes and the SCIENCE! icon.
- Everything is released together at 0.1.11: the loader, the installer, Sciencify and the SDK on crates.io. A server and its players need the same version; update both with the installer.

## 0.1.10

- The SCIENCE! installer (`science-installer`, Windows and Linux): installs, updates and removes SCIENCE! for the game and the dedicated server from the GitHub releases, so it never needs replacing itself. It finds Steam and Epic (launcher, Heroic, Legendary) installs, checks the Proton launch option and can add it to Steam, manages mods (install from `.scimod`, zip, rar, 7z or folders, every mod in an archive, on and off, remove, missing dependency warnings), installs Sciencify, and has a terminal mode. Each release carries `science-manifest.json`, the list of files the installer places.
- Mods are identified by their `Science.toml`; the installer only accepts mods that have one. Sciencify writes `version` and `depends` into the packaged copy.
- Sciencify: `sciencify api` writes the type file and crate other mods use to call a library (from `src/api.rs`); `sciencify version`; new projects use the SDK from GitHub at the matching tag.
- Camera (`science::camera`): take the player's view for cutscenes or a frozen shot, keyframed paths, look at, glide, fades, hiding the HUD and locking movement and looking, and giving the view back. The debug plate's F10 key shows a short tour.
- The SCIENCE! icon.
- The SDK is on crates.io as `ScienceEngine` (the crate is still `science` in code), and Sciencify as `sciencify` (`cargo install sciencify`). New projects use the SDK from crates.io.
- Docs: how to run SCIENCE! with Epic Games launchers (Epic launcher, Heroic, Lutris, Legendary) and their launch settings.
- Data tables (`science::table`): read, add, replace and remove rows of any game table; struct values, arrays and row handles by field name. Changes are undone when a mod fails.
- Players (`science::player`): give and take items, inventory, stats, limb health, money, skill XP, speed and jump multipliers, teleport, local hiding, invincibility, recipe unlocks and research.
- Items (`science::items`): define new items from existing ones, change their text, stats, icon, model and class; remove and spawn items.
- Recipes (`science::recipes`): add recipes with ingredients, benches, research and category; remove recipes; recipes known by default.
- Benches (`science::benches`): recipes that need a bench with a given upgrade; bench upgrades, installed upgrades, the open bench.
- `Science.onTables(Setup)`: table changes are made in a setup that SCIENCE! runs again whenever the game reloads a table it changed.
- Patches now also run for blueprint functions called from other blueprints (a hook on the blueprint interpreter), not only for calls through `ProcessEvent`.
- World (`science::world`): spawn actors, meshes and lights; move, scale, hide and destroy them; apply point damage.
- Engine: list objects of a class, class checks, game mode and game state, delayed tasks, marking properties for replication, the object of a patched event.
- Sandbox settings (`science::sandbox`): mods add world settings to the sandbox page (checkbox, sliders, drop-down lists); the game saves them with the world and sends them to players. Read and change any sandbox value.
- World: `Actor::setWear` and `world::setWear` show the game's crack effect on materials made from its item material.
- The debug plate's cube shows cracks as it takes damage, takes its health from a sandbox setting, and is replaced when you come back after breaking it.
- World types (`science::worlds`): a mod world replaces the Facility with another map, by default the game's empty map, and builds it. Chosen with the World Type sandbox setting, in `SandboxSettings.ini` or with `-ScienceWorldType=`. SCIENCE! turns saving on, adds spawn points, the day and night manager, a sky and the crafting menu's 3D item preview.
- Effects (`science::effects`): spawn and attach the game's particle effects, set their parameters, show them to every player; the game's break effect (debris sized to a prop, with its crash sound).
- Sound (`science::sound`): play the game's sounds at a point, in 2D or attached, control them, let every player hear them.
- `Server` mods also load in the game, so they run when that game hosts a world or plays singleplayer.
- The world menus no longer offer official mods: the per-world Mods buttons are disabled, the world list hides its mods icon, and new or continued worlds start with no official mods.
- NPCs and creatures (`science::entities`, `science::npcs`): new creature types from existing ones, changes to the game's types, blocking types, natural spawn groups, spawning, factions, targets, health; behaviours with hooks for spawn, AI ticks, spotting and losing targets, alerts, sounds heard, attacks, damage and death, and ready-made behaviours (passive, ignore players, invincible, armor, regenerate, frozen, scale, drops, break apart, lifetime).
- Creature drops: what creature bodies give when harvested, added to or replaced, for new and existing creatures; `noLoot()` turns off loot rolled on death; `onLoot` and `onHarvest` hooks. Loot pools (`science::loot`): read and change the salvage rows behind creature drops, containers, resource nodes and scrapping.
- Custom models (`science::models`): static meshes built in the game from OBJ files in the mod's bundle. `items::useModel` shows one in first person, third person and on dropped items; `items::useIcon` shows a mod image in inventory slots. Mods read any file of their bundle with `science::assetBytes`.
- Players: `hotbarSlot`, `selectSlot` and `hold` pick the item in a player's hand.
- Objects kept from the garbage collector before the game instance exists are registered with it once it does (they could be freed before).
- Fix: field and parameter names are matched without regard to case, as the engine does. A name the engine first saw in other casing (for example `position`) was not found, so models built from files had every corner at the origin and drew nothing.
- `science::debug` writes a line to the log file only.
- The debug plate is a Sciencify mod now: its Debug Cube Knife (harvests like a knife) is an OBJ cube with an icon from its assets; the plate no longer smears hit marks.
- Mod ABI version 12.
- NPCs from code: move, follow, stop, look, speed, puppet mode (no AI), behaviour trees, melee attacks, replicated montages, body and animation swaps, parts on bones; `science::nav` for navigation queries. Entities spawned with a size are built at that size.
- Console: `fly` and `noclip` (run again to stop), `players`, `kick`, `ban`, `unban`, `bans`, `op`, `deop`, `ops`; server operators in `SCIENCE/Ops.txt` (the host is always one), bans in `SCIENCE/Bans.txt`.
- The server no longer fills its log with `ServerMove: TimeStamp expired` warnings.
- Fix: skipping character creation kept the player frozen and without a HUD; it now follows the game's own order (spawn, then traits, then game input).
- Creature death drops land on the ground when the creature dies.
- Guns (`science::guns`): new guns from existing ones (damage, fire rate, burst, pellets, spread, range, recoil, magazine, ammunition, hitscan or projectile, sound, tracers, debuffs) and an `onFire` hook. Projectiles (`science::projectiles`): fire the game's projectiles from code, explosions, new projectile rows, `onSpawn` and `onHit` hooks.
- Traits and professions: `character::defineTrait`, `definePhd`, `editTrait`, `editPhd`.
- Fix: reading a name from a field that is not a name crashed the server; `getName` now returns nothing for such fields.
- Character creation (`science::character`): skip the PhD and trait screen for new players, or start them with a given PhD and traits (the base for premade classes).
- The debug plate skips character creation and has a joke mode (F9): a Leyak that zips around the player leaving ghosts.
- Fix: creatures made bigger no longer fly apart when they die (their physics is rebuilt at the new size).
- Status effects (`science::status`): give, remove and list buffs and debuffs on players and NPCs; new and changed status effect rows.
- Engine: `enumValues`, `enumValue` and `enumName` read any game enum by name.
- Items: armor (`armor`, `resist`, `statusWhileWorn`, `wornMesh`, `equipment`) and consumables that give or cure status effects (`givesStatus`, `curesStatus`).
- Docs: a page on adding, changing and removing each kind of content.
- - Blueprint struct fields can be read by their plain names (without the `_N_<id>` suffix the editor adds).
- The debug plate registers a Debug Flat World world type, and its cube bursts into debris when it breaks.
- Fix: the overlay could crash the client while joining a server.

## 0.1.9

- Asset overrides: `replaceTexture` swaps a game texture for a mod image; `onAssetLoad` runs mod code when an asset loads; content packs (cooked `.pak`, `.utoc`, `.ucas`) in a mod's `content` folder are mounted above the game.
- Sciencify copies a mod's `content` folder into builds, installs and packages.
- The server refuses players running another SCIENCE! version; the reject card shows both versions.
- Mods record the SCIENCE! version they were built for. Older mods still load, with a warning and a note on the loader screen.
- SCIENCE! version numbers now match the changelog.
- Shader textures (`ui::shaderTexture`) and a material API (`science::render`): game materials, dynamic instances, parameters, and applying them to models in the world; `engine::actorsOf` lists actors.

## 0.1.8

- Shaders: mods draw UI with their own HLSL pixel shaders (`panel.shader`), with `Time`, `Size`, `Screen`, `Mouse` and eight parameters.
- Shaders are compiled in the loader phase with the system HLSL compiler and cached in `SCIENCE/ShaderCache`; errors show the file and line.
- `Loading.shader(Name, Source)` registers a shader written in code.
- Sciencify packs and counts `.hlsl` files, and accepts a relative `--path`.
- Fix: UI textures, fonts and materials kept by SCIENCE! are no longer collected by the engine every 30 seconds.
- Shader textures: `texture(Index, Image)` fills `Image0` to `Image3` with mod images or game textures; `Smooth` and `Sharp` samplers.
- Full-screen effects: `panel.effect(Name, Shader)` runs a shader over the finished frame, reading it from `Scene`.
- Mod ABI version 9.

## 0.1.7

- Networking (`science::net`): the join check compares `Both` mods by identity and version, and a SCIENCE! card lists missing, outdated and extra mods.
- Mod messages over named channels between server and players, delivered locally in singleplayer and for the host.
- A `Client` object per player on the server: name, save id, mods, engine objects, the game's save object, kick.
- Mod save data per world and per player, written with the game's save.
- Game events: player joined, left and saved; world loaded, saved and unloaded; map loaded and unloaded; connected and disconnected.
- `science::engine::world()` and `science::engine::consoleCommand()`.
- Mod ABI version 8.

## 0.1.6

- Loader phase: SCIENCE! holds the game at its entry point, before the splash screen, while it reads symbols, installs hooks and registers mods.
- Loader screen: a SCIENCE! window shows each step, the mods and their progress. `LoaderScreen=false` in `Settings.ini` turns it off.
- New optional `Register` stage in `scienceMod!`, with `Loading.step` and `Loading.progress`.
- Mod `Start` now runs once the engine's core is ready, on the game thread, before the title screen loads.
- Mod ABI version 7.

## 0.1.5

- UI-Manager (`science::ui`): panels and elements (rectangles, images, text, materials) with anchors, scaling, layers, rounded corners, borders, gradients, shadows, rotation, hover and click events, an in-game cursor mode and full teardown.
- Mod images and fonts compiled by Sciencify (PNG, TTF, OTF) and loaded from the mod's bundle.
- The console, popups and notes are drawn with the UI-Manager.
- Mod ABI version 6.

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
