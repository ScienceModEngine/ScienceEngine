# Dedicated server

The same DLL runs on the Abiotic Factor dedicated server. Install it as `dsound.dll`:

```
cargo xtask install --server
cargo xtask mod my-mod --server
cargo xtask log --server
```

On Linux the server runs through Proton. Use `WINEDLLOVERRIDES="dsound=n,b"` in its launch options.

## Differences from the client

- There is no overlay, console or key input. Read `SCIENCE/SCIENCE.log` in the server folder.
- Only mods with side `Server` or `Both` load. `Client` mods are skipped.
- Official mods are off on the server too.
- Event patches work the same way. The server runs the game's authority logic, so server patches change what every player sees.

## Joining, messages and save data

When a player joins, the server compares their `Both` mods with its own and refuses mismatched players with a list of what differs. Mods send their own messages between server and players, keep data in the world save and react to game events. See [Networking](network.md).
