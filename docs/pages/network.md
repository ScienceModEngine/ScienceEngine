# Networking

Playing sounds for every player: [Sounds: game, custom and replaced](custom-sounds.md).

`science::net` connects the server and its players: it checks mods when a player joins, carries mod messages both ways, gives the server an object per player, stores mod data with the world save, and reports game events.

The same code works everywhere. On a dedicated server and on a host, messages travel over the network. In singleplayer, or for the host's own player, they are delivered locally, so a mod written for multiplayer also works offline.

## Where code runs

`net::mode()` returns `Standalone` (singleplayer), `DedicatedServer`, `ListenServer` (hosting) or `Client` (joined someone else). `net::isServer()` is true everywhere except `Client`: that is the side that owns the world and its saves.

## Join check

When a player joins, their client sends its SCIENCE! version and its list of `Both` mods with the login. The server refuses the join when the SCIENCE! versions differ, and compares the `Both` mods by identity and exact version, refusing the join if anything differs:

- a mod the server has and the player does not (missing),
- the same mod in another version,
- a mod the player has and the server does not (extra).

The player sees a SCIENCE! card listing each difference. `Client` and `Server` mods are not compared.

A player without SCIENCE! is refused by a server or hosted world that runs SCIENCE!: the game's own error shows the SCIENCE! version to install, where to download it, and the server's `Both` mods. To let such players in anyway (they join without any SCIENCE! features), set `AllowPlayersWithoutScience=true` in the server's (or host's) `SCIENCE/Settings.ini`; a server with `Both` mods still refuses them, because they could not play without those mods.

A client with `Both` mods that joins a server without SCIENCE! leaves after a few seconds and shows the mods that need the server. Turn them off in `LoadOrder.ini` to play there.

## Messages

Mods talk over named channels. A channel belongs to the mod that names it; `other.mod:name` reaches another mod's channel.

```
let Ping = Science.channel("ping");
Ping.onServer(|Player, Data| {
    science::info(&format!("{} sent {} bytes", Player.name(), Data.len()));
});
Ping.onClient(|Data| science::info("the server answered"));
Ping.toServer(b"hello");
```

| Call | Does |
| --- | --- |
| `toServer(Data)` | Sends to the server. In singleplayer and on a host it is delivered locally |
| `toClient(Player, Data)` | Sends to one player |
| `toEveryone(Data)` | Sends to every player |
| `onServer(Run)` | Runs on the server for each message, with the sending player |
| `onClient(Run)` | Runs on the player's game for each message from the server |

Messages are bytes, up to 64 KB each. They arrive in order and are handled on the game thread. Channel names use letters, digits, `.`, `_`, `-` and `:`.

## Players

On the server each player is a `Client`. `net::clients()` lists them.

| Call | Returns |
| --- | --- |
| `name()` | The player's name |
| `id()` | The id the game saves the player under (the Steam id) |
| `isLocal()` | True for the singleplayer or host player |
| `hasScience()` | True once the player's SCIENCE! answered |
| `mods()` | The player's `Both` mods, as identity and version |
| `controller()`, `playerState()` | The player's engine objects |
| `save()` | The game's save object for this player (`Abiotic_CharacterSave_C`), to read or change with the engine API |
| `kick(Reason)` | Removes the player from the server |
| `data()` | The player's mod data, see below |

On a client, `net::serverMods()` returns the server's `Both` mods, or `None` when the server does not run SCIENCE!.

## Save data

Mods keep their own data in the world save: one store for the world and one per player. Each mod only sees its own keys.

```
let World = net::world();
World.setText("boss_beaten", "yes");
let Visits = Player.data().getText("visits");
```

`get`, `getText`, `set`, `setText` and `remove` work on both. Values are bytes, up to 1 MB each. Data is written when the game saves the world or the player, into a `SCIENCE` folder inside the world's save folder, so it goes wherever the save goes. Changes the game never saves are dropped, like the game's own progress. Save data exists on the server side and is available from the `WorldLoaded` event until the world unloads.

## Game events

```
Science.onJoin(|Player| science::info(&format!("{} joined", Player.name())));
Science.onSave(|World| science::info(&format!("{World} saved")));
Science.onGame(|Event| science::info(&format!("{Event:?}")));
```

| Event | Shortcut | When |
| --- | --- | --- |
| `PlayerJoined(Client)` | `onJoin` | A player finished joining (server side, also the singleplayer player) |
| `PlayerLeft(Client)` | `onLeave` | A player left |
| `PlayerSaved(Client)` | `onPlayerSave` | The game saved a player |
| `WorldLoaded(Name)` | `onLoad` | A world save was opened for play |
| `WorldSaved(Name)` | `onSave` | The game saved the world |
| `WorldUnloaded(Name)` | `onUnload` | The world was closed |
| `MapLoaded(Name)` | `onMapLoad` | A map became active, including the title screen |
| `MapUnloaded(Name)` | `onMapUnload` | The previous map was left |
| `Connected` | `onConnect` | This client joined a server and the server answered |
| `Disconnected` | `onDisconnect` | This client left the server |

Events run on the game thread.
