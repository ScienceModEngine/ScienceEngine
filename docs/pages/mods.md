# Your first mod

A mod is a Rust library built as a DLL. It depends on the `science` crate and declares itself with the `scienceMod!` macro.

## Cargo.toml

```
[package]
name = "my-mod"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
ScienceEngine = "0.1.10"
```

The SDK is on crates.io as [`ScienceEngine`](https://crates.io/crates/ScienceEngine); in code the crate is `science`. Inside the SCIENCE! source tree, mods use it by path instead: `science = { path = "../../crates/science", package = "ScienceEngine" }`.

## src/lib.rs

```
use science::{Mod, TitleButton, scienceMod};

scienceMod! {
    Identity: "yourname.my-mod",
    Name: "My Mod",
    Side: Client,
    Start: start,
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.removeEvent(TitleButton::Quit);
    Science.info("quit button switched off");
    Ok(())
}
```

`start` runs once, on the game thread, when the engine's core is ready and before the title screen loads. Return `Err` with a reason to fail the load. The reason shows in the load error popup and the log.

A mod can also have a `Register` stage, which runs earlier, in the [loader phase](loading.md) before the game starts.

## Splitting a mod into files

A mod can be split into parts. Each part is a module with a `setup` function, usually one file each. List the parts instead of `Start`:

```
mod buttons;
mod input;
mod hud;

scienceMod! {
    Identity: "yourname.my-mod",
    Name: "My Mod",
    Side: Client,
    Parts: [buttons, input, hud],
}
```

```
pub fn setup(Science: &Mod) -> Result<(), String> {
    Science.removeEvent(TitleButton::Quit);
    Ok(())
}
```

Parts run in the listed order. If one returns `Err`, the load fails with the part name in front of the reason. `Parts` and `Start` can be used together; `Start` then runs after the parts.

## Identity

Every mod has an identity. It names the mod in logs, error popups and crash reports, and it is how server and client compare mod lists.

- 1 to 64 characters.
- Lowercase letters, digits, `.`, `_` and `-`.
- Use `author.modname`.
- Two mods with the same identity cannot load together.

## SCIENCE! version

Every mod records the version of the `science` crate it was built with. A mod built for an older SCIENCE! still loads on newer versions, with a warning in the log and a note on the loader screen: it may not work with changes made since then. Rebuild it against the current `science` crate to clear the warning.

## Side

| Side | Loads on |
| --- | --- |
| `Client` | The game client only |
| `Server` | The dedicated server, and the game client, where it runs when that game hosts a world or plays singleplayer |
| `Both` | Client and server. Both ends must have it |

A `Client` mod is skipped on a dedicated server and listed as skipped in `mods`.

A `Server` mod also loads in the game, because a game that hosts a world or plays singleplayer is the server for that world. The same game may later join someone else's server, so check `net::isServer()` before doing server work, and keep table changes (items, recipes, settings) in `Both` mods: players joining a server do not need its `Server` mods.

## Build and install

The easiest way is [Sciencify](sciencify.md): `sciencify new`, then `sciencify install`.

Mods in the `mods` folder of the SCIENCE! workspace can be built and installed with xtask:

```
cargo xtask mod my-mod
cargo xtask mod my-mod --server
cargo xtask unmod my-mod
```

Otherwise build with `cargo build --release --target x86_64-pc-windows-gnu` (or the MSVC target on Windows) and copy the DLL into `SCIENCE/Mods`. A DLL can also go in its own folder: `SCIENCE/Mods/my-mod/my-mod.dll`. Other DLLs in that folder are not loaded as mods.

## Dependencies

A mod can depend on other mods. List them by identity, with an optional version requirement:

```
scienceMod! {
    Identity: "yourname.my-mod",
    Name: "My Mod",
    Side: Client,
    Depends: ["someone.utils >= 1.2", "someone.core"],
    Optional: ["someone.fancy-hud"],
    Parts: [buttons, input],
}
```

| Requirement | Matches |
| --- | --- |
| `someone.utils` | Any version |
| `someone.utils >= 1.2` | 1.2.0 or newer. Also `>`, `<=`, `<`, `=` |
| `someone.utils ^1.2` | 1.2.0 or newer with the same major version |

SCIENCE! starts dependencies first. A mod does not load when a required dependency is missing, has the wrong version, failed to load, or does not run on this side. Optional dependencies only change the start order. A dependency cycle fails every mod in it. Each case shows the load error popup with the reason.

### Sharing code between mods

A library mod publishes an interface: a `#[repr(C)]` struct of functions. Put the struct in a small separate crate (for example `someone-utils-api`) that both the library and its users depend on. Do not depend on the library crate itself.

```
#[repr(C)]
pub struct UtilsApi {
    pub add: extern "C" fn(Left: i32, Right: i32) -> i32,
}

unsafe impl science::Interface for UtilsApi {
    const Name: &'static str = "utils";
    const Version: u32 = 1;
}
```

The library publishes it in its start:

```
static Table: UtilsApi = UtilsApi { add };
Science.publish(&Table);
```

A dependent imports it:

```
let Utils = science::import::<UtilsApi>("someone.utils")?;
let Sum = (Utils.add)(2, 3);
```

`import` fails if the library does not provide the interface or provides an older version. Add new functions only at the end of the struct and raise `Version`; older users keep working. Log lines from library code are credited to the library.

`science::modVersion(Identity)` returns the version of a loaded mod, or nothing.

## Panics

A panic inside a handler is caught. It is logged with the mod identity and raises a popup once. Keep the default `panic = "unwind"` in your release profile so this works.

## Example mods

| Mod | Shows |
| --- | --- |
| `mods/title-test` | Parts in separate files, a dependency, removing a title screen button, watching an action, keybinds and sections, engine access |
| `mods/util-test` | A library mod that publishes an interface |
| `mods/util-test-api` | The interface crate shared by the two |

The examples are not installed by default. Install them with `cargo xtask mod util-test` and `cargo xtask mod title-test`.
