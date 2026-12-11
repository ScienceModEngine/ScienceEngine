# ScienceEngine

The mod SDK for [SCIENCE!](https://github.com/ScienceModEngine/ScienceEngine), a mod loader for Abiotic Factor. Mods are Rust DLLs that SCIENCE! loads into the game, on Windows, on Linux through Proton, and on the dedicated server.

The package is called `ScienceEngine`; in code the crate is `science`.

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
ScienceEngine = "0.1"
```

```rust
use science::{Mod, scienceMod};

scienceMod! {
    Identity: "yourname.my-mod",
    Name: "My Mod",
    Side: Client,
    Start: start,
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.info("hello from my mod");
    Ok(())
}
```

The easiest start is [Sciencify](https://crates.io/crates/sciencify): `cargo install sciencify`, then `sciencify new my-mod --identity yourname.my-mod`. Mods are built for Windows (`x86_64-pc-windows-gnu` on Linux, with the MinGW linker).

- Documentation: <https://sciencemodengine.github.io/ScienceEngine/>
- Players install SCIENCE! with the installer from the [releases](https://github.com/ScienceModEngine/ScienceEngine/releases/latest).
- Community: <https://discord.gg/TuvdEyptJn>

SCIENCE! is a community project. It is not made or endorsed by Deep Field Games.
