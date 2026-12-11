# Sciencify

Sciencify is the build tool for SCIENCE! mods. It creates mod projects, builds the DLL for the game, compiles the mod's assets into one bundle, installs the mod and packages it for sharing.

## Install Sciencify

With Rust installed:

```
cargo install sciencify
```

Or open the [installer](install.md#the-installer), go to the Tools tab and press **Install** (or run `science-installer sciencify`): it downloads Sciencify from the newest release into `~/.cargo/bin`, where Rust puts its own tools, and the Tools tab checks the rest of the setup. From the SCIENCE! source folder it can also be built with `cargo install --path crates/sciencify`.

So a new mod works straight away, `sciencify new` also downloads the SDK and, when SCIENCE! is not in your game yet, installs the newest release (the same files the installer puts in, with the same install record, so the installer can update or remove it later). On Linux it then prints the Proton launch option the game needs, and it lists any missing Rust setup.

Mods are Rust, so [Rust](https://rustup.rs) is needed. On Linux the MinGW cross linker (`x86_64-w64-mingw32-gcc`) and the `x86_64-pc-windows-gnu` Rust target are needed too, to build mods for the game.

## Commands

| Command | Does |
| --- | --- |
| `sciencify new <folder> --identity <author.name>` | Creates a mod project, downloads the SDK, and installs SCIENCE! in the game when it is missing. Options: `--name`, `--side client\|server\|both`, `--sdk <path to crates/science>`, `--game <folder>`, `--no-setup` (leave the game alone) |
| `sciencify setup` | Installs or updates SCIENCE! itself in the game from the newest release. `--server` for the dedicated server, `--game <folder>` for another install, `--force` to install again |
| `sciencify check` | Checks `Science.toml` and the project |
| `sciencify build` | Builds the DLL and the asset bundle into `dist/<mod>/` |
| `sciencify install` | Builds and copies the mod into the game's `SCIENCE/Mods/<mod>/`, installing SCIENCE! first if the game does not have it. `--server` for the dedicated server, `--game <folder>` for another install |
| `sciencify package` | Builds and writes `dist/<mod>-<version>.scimod`, one file for sharing (and the type files, when the mod has `src/api.rs`) |
| `sciencify api` | Writes the type file and crate other mods use to call this library (below) |
| `sciencify version` | Prints the Sciencify version |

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
content = "content"
depends = ["someone.utils >= 0.1"]
```

`build.rs` passes the identity and name to the code, so they are written in one place. The side is also written in `src/lib.rs` (`Side: Client`); `sciencify check` warns if the two differ. The version comes from `Cargo.toml`.

Every mod needs its `Science.toml`: it is how the installer and the game tell mods apart. The copy Sciencify puts in `dist/` and in the package also gets `version` (from `Cargo.toml`) and `depends` (from `Depends` in `scienceMod!`, when `Science.toml` does not list them itself). The installer reads `depends` to warn about missing mods before installing; `sciencify check` warns when the code depends on a mod the list leaves out.

`sciencify new` adds the SDK from crates.io (`ScienceEngine = "0.1"`, the newest 0.1 release; the crate is `science` in code) and downloads it right away. Pass `--sdk <path>` to use a local copy of `crates/science` instead.

## Library type files

A library mod lets other mods call it through an interface (see [Mods](mods.md)). Put the types the callers need in `src/api.rs`: the `#[repr(C)]` table, its `Interface` impl and any helper functions. Use only `science` and `std` in that file, and use it from your own mod with `mod api;`.

```
sciencify api
```

writes `dist/<crate>_api.rs`, one file an addon can copy into its `src`, and `dist/<crate>-api/`, a crate it can depend on. Both add `pub const Identity` (the library's identity) when the file does not define it. An addon then adds the crate to its `Cargo.toml`, names the library in `Depends`, and calls `science::import::<Table>(Identity)`. Set `api = "src/other.rs"` in `Science.toml` to use another file.

## Assets

Every file type, path rules and sizes: [Files in your mod](mod-assets.md).

Files in `assets/` are compiled into `<mod>.sciasset` next to the DLL. The bundle lists every file with its path, size and a content hash. At run time the mod reads from it by path: images and fonts for the [UI](ui.md), shaders, models for [`models::load`](models.md), and any other file through `science::assetBytes`.

## Content packs

Cooked Unreal content (`.pak`, `.utoc`, `.ucas`) in the `content` folder is copied into `dist/<mod>/content/`, the install and the package. See [Asset overrides](assets.md).

## Package format

A `.scimod` file holds `Science.toml`, the DLL and the asset bundle. Both `.scimod` and `.sciasset` start with an 8-byte tag (`SCIMOD01`, `SCIASSET`), a format version, an entry count, then one index entry per file (path, hash, offset, size), then the file data.
