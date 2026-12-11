# In-game console

Press the tilde key (the key left of 1) to open the console. Press it again or press Escape to close it. The key can be changed, see [Keys and keybinds](keys.md).

The console shows the SCIENCE! log without the detailed start-up lines (see `verbose`). Each line starts with its source: `SCIENCE!` for the loader, the mod identity for a mod, `Console` for commands. Warnings are yellow, errors red, crashes magenta.

While the console is open it takes the keyboard. The game does not receive keys or mouse look.

## Controls

| Key | Action |
| --- | --- |
| Enter | Run the command |
| Up, Down | Command history |
| Page Up, Page Down, mouse wheel | Scroll the log |
| Ctrl+L | Clear |
| Ctrl+V | Paste |
| Escape | Close |

## Commands

| Command | Does |
| --- | --- |
| `help` | Lists the commands |
| `clear` | Clears the console |
| `mods` | Loaded mods and load errors |
| `patches` | Active event and key patches |
| `events <text>` | Events seen so far whose name contains the text |
| `watch <text>` | Logs matching events every time they run. `watch off` stops it |
| `params <event>` | Parameter names, types and offsets of a seen event |
| `remove <event>` | Switches an event off until `restore` |
| `restore <event>` | Undoes console patches. `restore all` undoes all of them |
| `keys on` | Logs key presses and game actions. `keys off` stops it |
| `keybinds` | Lists keybinds |
| `verbose on` | Shows detailed start-up lines in the console. They are always in `SCIENCE.log`. `verbose off` hides them |
| `bind <name> <chord>` | Rebinds, for example `bind OpenConsole F1` |
| `fly` | Fly around: Space goes up, Ctrl goes down, looking up or down while moving climbs or dives. Run it again to land and walk |
| `noclip` | Fly through walls. The world stays loaded around you: only blocking is turned off, so the game still knows where you are. Run it again to go back to what you were doing before (flying or walking) |
| `players` | Players on the server, with their Steam ID and whether they are the host or an operator |
| `kick <name> [reason]` | Removes a player (operators) |
| `ban <name> [reason]` | Removes a player and keeps them out (operators). `unban <name or Steam ID>` lifts it, `bans` lists them |
| `op <name>` | Makes a player an operator (operators). `deop <name>` takes it away, `ops` lists them |

## Game commands

These run on the server, for operators (see below):

| Command | Does |
| --- | --- |
| `give <who> <item> [count]` | Puts items in players' inventories, for example `give @s abiotic:duct-tape 5` |
| `summon <entity> [count] [x y z]` | Spawns creatures 2.5 m in front of you, or at a position. `~` means your own position on that axis: `summon abiotic:peccary 3 ~ ~ ~500` |
| `effect give <who> <effect> [seconds]` | Gives a status effect, for its own length or for the seconds given. `effect clear <who> [effect]` takes one away, or all of them |
| `god [who] [on\|off]` | Players take no damage. It stays on after a respawn; run it again or add `off` to stop |
| `ids items\|entities\|effects [filter]` | Lists the ids, for example `ids items tape` |

`<who>` is a player name (the start of it is enough), or `@s` (you), `@p` (the nearest player, which is you when you run it), `@a` (every player) or `@r` (a random player).

### Ids

Every item, creature and status effect has an id made of a namespace and a name. The game's own are in `abiotic`, named after what the game calls them: Duct Tape is `abiotic:duct-tape`, the Peccary `abiotic:peccary`. Rows a mod adds use the mod's name, the part of its identity after the first dot: the debug plate (`science.debug-plate`) adds `debug-plate:debug-bread` and `debug-plate:debug-critter`. The full identity works too (`science.debug-plate:debug-bread`), as do the game's row names (`abiotic:ducttape`). Without a namespace, a name that only one thing has is enough: `give @s duct-tape`.

When two things share a name, the second gets its row name instead. `ids` shows the id of everything.

### Autoexec

Lines in `SCIENCE/Autoexec.txt` run in the console 10 seconds after each world loads, one command per line. Lines starting with `#` or `//` are skipped. For example:

```
# start every test world with tools
give @s abiotic:duct-tape 10
god on
```

## Operators

Operators may use `fly`, `noclip`, the game commands and the player commands on a server. In singleplayer and in a world you host, you are always an operator. On a dedicated server, add operators with `op` (as an operator) or in `SCIENCE/Ops.txt` next to the server, one Steam ID per line:

```
# SCIENCE! operators
76561198000000000 Alice
```

Bans are kept in `SCIENCE/Bans.txt` the same way; banned players are removed as soon as they join. A player's Steam ID shows in `players`. `DebugCommands=true` in the server's `SCIENCE/Settings.ini` lets everyone use `fly`, `noclip` and the game commands.

Commands typed on a joined player's console run on the server, which answers in that console.

## Finding an event to patch

1. Run `watch <part of a name>`, for example `watch MainMenu`.
2. Do the thing in game, such as clicking a button.
3. Read the event name from the log.
4. Run `remove <name>` to check that it is the right one, then `restore all`.
5. Use the name in a mod.

## Load error popup

When a mod fails to load, a card appears in the bottom right corner with the mod identity and the reason. It stays for 30 seconds or until the console is opened. The full reason is also in the log.
