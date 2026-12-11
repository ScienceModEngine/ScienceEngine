# Install

SCIENCE! is a single DLL placed next to the game executable. The game loads it at start.

| Install | File | Folder |
| --- | --- | --- |
| Game client | `dwmapi.dll` | `AbioticFactor/Binaries/Win64` |
| Dedicated server | `dsound.dll` | `AbioticFactor/Binaries/Win64` in the server install |

Both are the same DLL under a different name. It detects which executable loaded it.

## The installer

The SCIENCE! installer puts the DLL in place, updates it, removes it, and installs and removes mods. Download it once from the [releases page](https://github.com/ScienceModEngine/ScienceEngine/releases/latest):

| System | File |
| --- | --- |
| Windows | `science-installer.exe` |
| Linux | `science-installer-linux` (make it runnable: `chmod +x science-installer-linux`) |

The installer never needs updating to install new releases: every time it opens it reads the list of releases from GitHub and installs what the newest one contains. The version menu at the top also offers older releases.

### Keeping the installer as an app

On the Tools tab, **Add to the Start menu** (Windows) or **Add to the app menu** (Linux) copies the installer to `%LOCALAPPDATA%\Programs\SCIENCE Installer` or `~/.local/share/science-installer`, adds a menu entry and, if ticked, a desktop shortcut. To pin it to the taskbar, right-click it in the Start menu (or your dock) and pin it; programs are not allowed to pin themselves. Once installed, the installer shows **Update installer** when a release has a newer installer, replaces itself and restarts. **Remove the app** takes the copy and the shortcuts away again.

It finds Abiotic Factor and the dedicated server in your Steam libraries, and Epic Games installs (the Epic launcher on Windows, Heroic or Legendary on Linux). For a copy somewhere else, enter its folder under "Another folder".

1. Open the installer. Each install it found has a card.
2. Press **Install** on the game's card.
3. On Linux, follow the launch option note on the card (below).
4. Press **Play**, or start the game as usual.

**Update** installs a newer release over the old one. **Uninstall** removes the DLL; tick "also delete mods, settings and logs" to remove the `SCIENCE` folder too.

### Linux launch options

Proton uses its own copy of `dwmapi.dll` unless told otherwise, so the game needs a launch option:

```
WINEDLLOVERRIDES="dwmapi=n,b" %command%
```

The installer shows whether it is set. With Steam closed, **Add it to Steam for me** writes it into Steam's settings for every Steam user on the computer (keeping any launch options already there, with a backup of the file). With Steam open, copy the line into Steam > Abiotic Factor > Properties > General > Launch Options.

Windows needs nothing: Windows always loads `dwmapi.dll` from the game's folder first.

### Epic Games

Abiotic Factor is sold on Steam and Xbox / PC Game Pass today. If you run a copy through the Epic Games launcher, or through Heroic or Legendary on Linux, the installer finds it and gives it its own card marked Epic Games. Install SCIENCE! there the same way, then set the launch argument below.

**Windows, Epic Games launcher.** Nothing to set. The launcher's Launch Options box (Library > Abiotic Factor > ... > Manage > Launch Options) passes arguments to the game, and SCIENCE! needs none: the game loads it from its own folder, as with Steam.

**Linux.** Epic games run through Wine or Proton, which use their own `dwmapi.dll` unless told otherwise. The setting is the same as on Steam, but launchers take it as an environment variable, not as a `%command%` line:

| Name | Value |
| --- | --- |
| `WINEDLLOVERRIDES` | `dwmapi=n,b` |

| Launcher | Where it goes |
| --- | --- |
| Heroic | Abiotic Factor > Settings (gear) > Advanced > Environment Variables: add the name and the value above, then save |
| Lutris | Right-click Abiotic Factor > Configure > System options > Environment variables: add the name and the value |
| Legendary | Start it with `WINEDLLOVERRIDES="dwmapi=n,b" legendary launch <app name>`, or add to `~/.config/legendary/config.ini`: a section `[<app name>.env]` with the line `WINEDLLOVERRIDES = dwmapi=n,b` |
| Epic launcher added to Steam | Put `WINEDLLOVERRIDES="dwmapi=n,b" %command%` in the launch options of the Epic launcher's Steam shortcut |

If Wine already has other overrides in that variable, separate them with a semicolon: `winhttp=n,b;dwmapi=n,b`.

The installer's card shows these steps for the launcher it found, with a Copy button for the value. To check that it worked, start the game: the Mods button on the title screen is red, and the log is `AbioticFactor/Binaries/Win64/SCIENCE/SCIENCE.log` in the game's install folder.

### Without the window

The installer also works from a terminal:

```
science-installer status
science-installer install
science-installer uninstall [--all]
science-installer launch-option
science-installer mods
science-installer add-mod <file or folder>
science-installer remove-mod <name>
science-installer enable-mod <identity>
science-installer disable-mod <identity>
science-installer sciencify
science-installer move-mod <identity> up|down
science-installer install-app [--desktop]
science-installer uninstall-app
science-installer update-installer
```

Add `--server` for the dedicated server, `--game <folder>` for an install it did not find, and `--version <tag>` to pick a release.

## Dedicated server

There are three ways, depending on what you can run on the server machine.

### The installer, on the same computer

If the server runs on your own Windows or Linux computer, open the installer: the dedicated server gets its own card when it is installed through Steam. Press **Install** on it. It goes in as `dsound.dll`, because the server does not load `dwmapi.dll`.

### The installer, on a server without a screen

Copy `science-installer-linux` (or `science-installer.exe` for a Windows server) to the server and run:

```
./science-installer-linux install --server
```

If the server is not a Steam install, name its folder (the one with `AbioticFactorServer-Win64-Shipping.exe`, or the folder above it):

```
./science-installer-linux install --server --game /srv/abiotic-server
```

Mods are installed the same way: `./science-installer-linux add-mod my-mod.scimod --server`.

### By hand, on a host where you can only upload files

1. Download `science-loader.dll` from the [releases page](https://github.com/ScienceModEngine/ScienceEngine/releases/latest).
2. Rename it to `dsound.dll`.
3. Upload it to `AbioticFactor/Binaries/Win64/` in the server files, next to `AbioticFactorServer-Win64-Shipping.exe`.
4. Upload mods into `AbioticFactor/Binaries/Win64/SCIENCE/Mods/`, one folder per mod with its `Science.toml` (unpack a `.scimod` with the installer on your own computer first, or use the folder `sciencify build` makes). Create the folders if they are missing.
5. Restart the server. `SCIENCE/SCIENCE.log` appears next to the executable.

A server that runs under Wine or Proton (a Linux host) also needs the environment variable `WINEDLLOVERRIDES="dsound=n,b"`; hosts running the Windows server need nothing else. See [Dedicated server](server.md) for what changes on the server.

## Mods

Mods come as `.scimod` packages, zip, rar or 7z archives, or mod folders. In the installer, open the Mods tab, choose the install, and drop the file on the window (or enter its path). Every mod in an archive is installed, also when they sit in subfolders.

Each mod carries a `Science.toml` that names it (identity, name, version, side and the mods it needs). The installer only accepts mods that have one, so it can tell them apart, update them and check their dependencies. When a mod needs another that is not installed, it says which and asks before installing anyway.

The tick box next to an installed mod turns it on or off (the `LoadOrder.ini` setting below); **Up** and **Down** change the load order; **Remove** deletes it. The list shows mods in load order.

## Build from source

For working on SCIENCE! itself.

1. Install Rust from [rustup.rs](https://rustup.rs). On Linux also run `rustup target add x86_64-pc-windows-gnu` and install the MinGW cross compiler:

| Distribution | Command |
| --- | --- |
| Arch, CachyOS, Manjaro | `sudo pacman -S mingw-w64-gcc` |
| Debian, Ubuntu, Mint | `sudo apt install gcc-mingw-w64-x86-64` |
| Fedora | `sudo dnf install mingw64-gcc` |

2. Run:

```
git clone https://github.com/ScienceModEngine/ScienceEngine
cd ScienceEngine
cargo xtask install
cargo xtask install --server
```

`cargo xtask uninstall` removes it again. The install command finds the game through your Steam libraries; otherwise pass `--game <folder>` or set `SCIENCE_GAME_DIR` (`SCIENCE_SERVER_DIR` for the server).

## Check that it works

The Mods button on the title screen is red, and the tilde key opens the console. The log is `SCIENCE/SCIENCE.log` next to the executable.

## Files

SCIENCE! creates a `SCIENCE` folder next to the executable on its first run, with default files and a `README.txt`. Missing files are created again on later runs.

| Path | Contents |
| --- | --- |
| `SCIENCE/SCIENCE.log` | The log of the current run |
| `SCIENCE/Mods` | Installed mods, one folder each |
| `SCIENCE/Installed.txt` | The release the installer put in, and its files |
| `SCIENCE/Keybinds.ini` | Keybinds, editable |
| `SCIENCE/Settings.ini` | Loader settings |
| `SCIENCE/LoadOrder.ini` | The order mods start in, and which are on or off |
| `SCIENCE/ModSettings.ini` | Values of mod settings from the game's settings menu |
| `SCIENCE/README.txt` | What each file is |
| `SCIENCE/Crashes` | One file per crash report |
| `SCIENCE/Symbols-<stamp>.txt` | Cached engine addresses for this game build |

## Settings.ini

`SCIENCE/Settings.ini` changes loader behaviour. Values are `true` or `false`.

```
[Settings]
SkipIntro=true
ConsoleOnStart=true
```

| Setting | Effect |
| --- | --- |
| `SkipIntro` | Skips the startup movies (engine and studio logos). For testing |
| `ConsoleOnStart` | Opens the console as soon as the game starts |
| `PreviewModsNotice` | Shows the "mods are disabled" note at start. For checking its layout |
| `AllowPlayersWithoutScience` | Servers and hosted worlds: let players without SCIENCE! join. Off by default, so they are refused with a link to install it |

## Load order

`SCIENCE/LoadOrder.ini` lists every installed mod. Mods start from top to bottom. A mod always starts after the mods it depends on, wherever it is in the list. Set a mod to `off` to keep it installed without loading it. New mods are added at the end when the game starts.

```
[LoadOrder]
someone.utils=on
yourname.my-mod=on
yourname.old-mod=off
```

A mod that needs a mod set to `off` does not load, and the load error popup says why.

## Official mods

While SCIENCE! is installed, the game does not load official mods (mod.io or local). See the [overview](index.md). Removing SCIENCE! brings them back.

## Remove

Press **Uninstall** in the installer, or delete the DLL. The `SCIENCE` folder is left in place unless you tick "also delete mods, settings and logs".
