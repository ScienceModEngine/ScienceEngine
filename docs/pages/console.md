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

## Operators

Operators may use `fly`, `noclip` and the player commands on a server. In singleplayer and in a world you host, you are always an operator. On a dedicated server, add operators with `op` (as an operator) or in `SCIENCE/Ops.txt` next to the server, one Steam ID per line:

```
# SCIENCE! operators
76561198000000000 Alice
```

Bans are kept in `SCIENCE/Bans.txt` the same way; banned players are removed as soon as they join. A player's Steam ID shows in `players`. `DebugCommands=true` in the server's `SCIENCE/Settings.ini` lets everyone use `fly` and `noclip`.

Commands typed on a joined player's console run on the server, which answers in that console.

## Finding an event to patch

1. Run `watch <part of a name>`, for example `watch MainMenu`.
2. Do the thing in game, such as clicking a button.
3. Read the event name from the log.
4. Run `remove <name>` to check that it is the right one, then `restore all`.
5. Use the name in a mod.

## Load error popup

When a mod fails to load, a card appears in the bottom right corner with the mod identity and the reason. It stays for 30 seconds or until the console is opened. The full reason is also in the log.
