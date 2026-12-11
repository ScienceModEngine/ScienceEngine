# Sciencify

The build tool for [SCIENCE!](https://github.com/ScienceModEngine/ScienceEngine) mods for Abiotic Factor.

```
cargo install sciencify
sciencify new my-mod --identity yourname.my-mod --name "My Mod"
cd my-mod
sciencify install
```

| Command | Does |
| --- | --- |
| `sciencify new` | Makes a mod project that uses the [`ScienceEngine`](https://crates.io/crates/ScienceEngine) SDK |
| `sciencify check` | Checks `Science.toml` and the project |
| `sciencify build` | Builds the DLL and the asset bundle into `dist/` |
| `sciencify install` | Builds and copies the mod into the game (`--server` for the dedicated server) |
| `sciencify package` | Writes one `.scimod` file to share |
| `sciencify api` | Writes the type file other mods use to call a library mod |

Mods are built for Windows. On Linux add the target with `rustup target add x86_64-pc-windows-gnu` and install the MinGW linker (`mingw-w64-gcc`, `gcc-mingw-w64-x86-64` or `mingw64-gcc`).

Documentation: <https://sciencemodengine.github.io/ScienceEngine/#/sciencify>. Community: <https://discord.gg/TuvdEyptJn>.
