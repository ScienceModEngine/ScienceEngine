# Dedicated server

The same DLL runs on the Abiotic Factor dedicated server, installed as `dsound.dll`. The [install page](install.md#dedicated-server) shows three ways: the installer window, the installer on a server without a screen (`science-installer install --server`), and by hand for hosts where you can only upload files.

On Linux the server runs through Wine or Proton and needs `WINEDLLOVERRIDES="dsound=n,b"` in its launch options or environment. Mods go into `SCIENCE/Mods` next to the server executable (`science-installer add-mod <file> --server`).

Players need SCIENCE! too: a server running SCIENCE! refuses players without it and tells them where to get it, unless `AllowPlayersWithoutScience=true` is set in the server's `SCIENCE/Settings.ini`.

## Differences from the client

- There is no overlay, console or key input. Read `SCIENCE/SCIENCE.log` in the server folder.
- Only mods with side `Server` or `Both` load. `Client` mods are skipped.
- Official mods are off on the server too.
- Event patches work the same way. The server runs the game's authority logic, so server patches change what every player sees.

## Joining, messages and save data

When a player joins, the server compares their `Both` mods with its own and refuses mismatched players with a list of what differs. Mods send their own messages between server and players, keep data in the world save and react to game events. See [Networking](network.md).
