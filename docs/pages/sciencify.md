# Sciencify

Sciencify is the build tool for SCIENCE! mods. It creates mod projects, builds the DLL for the game, compiles the mod's assets into one bundle, installs the mod and packages it for sharing.

## Install Sciencify

From the SCIENCE! source folder:

```
cargo install --path crates/sciencify
```

On Linux the MinGW cross linker (`x86_64-w64-mingw32-gcc`) and the `x86_64-pc-windows-gnu` Rust target are needed to build mods for the game.

## Commands

| Command | Does |
| --- | --- |
| `sciencify new <folder> --identity <author.name>` | Creates a mod project. Options: `--name`, `--side client\|server\|both`, `--sdk <path to crates/science>` |
| `sciencify check` | Checks `Science.toml` and the project |
| `sciencify build` | Builds the DLL and the asset bundle into `dist/<mod>/` |
| `sciencify install` | Builds and copies the mod into the game's `SCIENCE/Mods/<mod>/`. `--server` for the dedicated server, `--game <folder>` for another install |
| `sciencify package` | Builds and writes `dist/<mod>-<version>.scimod`, one file for sharing |

Run them inside the mod folder, or pass `--path <folder>`.

## Project layout

```
my-mod/
  Science.toml
  Cargo.toml
  build.rs
  src/lib.rs
  src/hello.rs
  assets/
```

`Science.toml` describes the mod:

```
[mod]
identity = "yourname.my-mod"
name = "My Mod"
side = "client"
crate = "my-mod"
assets = "assets"
```

`build.rs` passes the identity and name to the code, so they are written in one place. The side is also written in `src/lib.rs` (`Side: Client`); `sciencify check` warns if the two differ. The version comes from `Cargo.toml`.

## Assets

Files in `assets/` are compiled into `<mod>.sciasset` next to the DLL. The bundle lists every file with its path, size and a content hash. Later versions of SCIENCE! will load assets from bundles, and the hashes let a mod manager download only the assets it does not already have.

## Package format

A `.scimod` file holds `Science.toml`, the DLL and the asset bundle. Both `.scimod` and `.sciasset` start with an 8-byte tag (`SCIMOD01`, `SCIASSET`), a format version, an entry count, then one index entry per file (path, hash, offset, size), then the file data.
