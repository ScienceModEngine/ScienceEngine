#![allow(non_snake_case, non_upper_case_globals)]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const WindowsTarget: &str = "x86_64-pc-windows-gnu";
const Mark: &[u8] = b"SCIENCE! v";

struct Install {
    Subdir: &'static str,
    Exe: &'static str,
    Proxy: &'static str,
    Override: &'static str,
    Label: &'static str,
    Variable: &'static str,
}

const Client: Install = Install {
    Subdir: "steamapps/common/AbioticFactor/AbioticFactor/Binaries/Win64",
    Exe: "AbioticFactor-Win64-Shipping.exe",
    Proxy: "dwmapi.dll",
    Override: "dwmapi",
    Label: "game",
    Variable: "SCIENCE_GAME_DIR",
};

const Server: Install = Install {
    Subdir: "steamapps/common/Abiotic Factor Dedicated Server/AbioticFactor/Binaries/Win64",
    Exe: "AbioticFactorServer-Win64-Shipping.exe",
    Proxy: "dsound.dll",
    Override: "dsound",
    Label: "dedicated server",
    Variable: "SCIENCE_SERVER_DIR",
};

const Usage: &str = "cargo xtask <command> [--server] [--game <dir>]
  build [--debug]        build the SCIENCE! loader DLL
  install                build and install the loader (dwmapi.dll, or dsound.dll with --server)
  uninstall              remove the loader
  log                    print SCIENCE/SCIENCE.log
  mod <name>             build mods/<name> and install it into SCIENCE/Mods
  unmod <name>           remove an installed mod
  symbols <text>...      search the PDB for symbols containing every <text>";

fn main() -> ExitCode {
    let Args: Vec<String> = env::args().skip(1).collect();
    let Chosen = if Args.iter().any(|Arg| Arg == "--server") { &Server } else { &Client };
    let flag = |Name: &str| Args.iter().position(|Arg| Arg == Name).and_then(|Index| Args.get(Index + 1)).cloned();
    let mut Words: Vec<String> = Vec::new();
    let mut Index = 1;
    while Index < Args.len() {
        if Args[Index] == "--game" {
            Index += 2;
            continue;
        }
        if !Args[Index].starts_with("--") {
            Words.push(Args[Index].clone());
        }
        Index += 1;
    }
    let Outcome = match Args.first().map(String::as_str).unwrap_or("help") {
        "build" => buildPackage("science-proxy", "dwmapi", !Args.iter().any(|Arg| Arg == "--debug")).map(|Dll| println!("built {}", Dll.display())),
        "install" => install(Chosen, flag("--game")),
        "uninstall" => uninstall(Chosen, flag("--game")),
        "log" => gameDir(Chosen, flag("--game")).and_then(|Dir| {
            let LogPath = Dir.join("SCIENCE").join("SCIENCE.log");
            fs::read_to_string(&LogPath).map(|Text| print!("{Text}")).map_err(|Problem| format!("{}: {Problem}", LogPath.display()))
        }),
        "mod" => match Words.first() {
            Some(Name) => installMod(Chosen, Name, flag("--game")),
            None => Err("mod <name>: name a folder in mods/".into()),
        },
        "unmod" => match Words.first() {
            Some(Name) => removeMod(Chosen, Name, flag("--game")),
            None => Err("unmod <name>".into()),
        },
        "addr" => gameDir(Chosen, flag("--game")).and_then(|Dir| {
            let Rvas: Vec<usize> = Words.iter().filter_map(|Word| usize::from_str_radix(Word.trim_start_matches("0x").trim_start_matches('+'), 16).ok()).collect();
            for (Rva, Name, Start) in science_engine::nearestPublic(&Dir.join(Chosen.Exe).with_extension("pdb"), &Rvas)? {
                println!("{Rva:#010x}  {Name} + {:#x}", Rva - Start);
            }
            Ok(())
        }),
        "symbols" => gameDir(Chosen, flag("--game")).and_then(|Dir| {
            let Found = science_engine::searchPdb(&Dir.join(Chosen.Exe).with_extension("pdb"), &Words)?;
            for (Name, Rva) in &Found {
                println!("{Rva:#010x}  {Name}");
            }
            println!("{} match(es)", Found.len());
            Ok(())
        }),
        _ => {
            println!("{Usage}");
            Ok(())
        }
    };
    match Outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(Problem) => {
            eprintln!("error: {Problem}");
            ExitCode::FAILURE
        }
    }
}

fn workspaceRoot() -> PathBuf {
    let Manifest = env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    Manifest.parent().expect("xtask lives in the workspace").to_path_buf()
}

fn buildPackage(Package: &str, LibraryName: &str, Release: bool) -> Result<PathBuf, String> {
    let Root = workspaceRoot();
    let mut Cargo = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    Cargo.current_dir(&Root).args(["build", "--package", Package]);
    if Release {
        Cargo.arg("--release");
    }
    let mut Out = Root.join("target");
    if !cfg!(windows) {
        Cargo.args(["--target", WindowsTarget]);
        Out = Out.join(WindowsTarget);
    }
    let Status = Cargo.status().map_err(|Problem| format!("running cargo: {Problem}"))?;
    if !Status.success() {
        return Err(format!("building {Package} failed"));
    }
    let Dll = Out.join(if Release { "release" } else { "debug" }).join(format!("{LibraryName}.dll"));
    if Dll.exists() { Ok(Dll) } else { Err(format!("built, but {} is missing", Dll.display())) }
}

fn steamLibraries() -> Vec<PathBuf> {
    let mut Roots: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        Roots.push(PathBuf::from("C:\\Program Files (x86)\\Steam"));
        Roots.push(PathBuf::from("C:\\Program Files\\Steam"));
    } else if let Some(Home) = env::var_os("HOME").map(PathBuf::from) {
        for Base in [".steam/steam", ".local/share/Steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"] {
            Roots.push(Home.join(Base));
        }
    }
    let mut Libraries = Vec::new();
    for Root in Roots {
        let Ok(Text) = fs::read_to_string(Root.join("steamapps").join("libraryfolders.vdf")) else { continue };
        for Line in Text.lines() {
            if let Some(Rest) = Line.trim().strip_prefix("\"path\"") {
                Libraries.push(PathBuf::from(Rest.trim().trim_matches('"').replace("\\\\", "\\")));
            }
        }
        Libraries.push(Root);
    }
    Libraries
}

fn gameDir(Chosen: &Install, Given: Option<String>) -> Result<PathBuf, String> {
    let Candidates: Vec<PathBuf> = match Given.or_else(|| env::var(Chosen.Variable).ok()) {
        Some(Dir) => vec![PathBuf::from(&Dir), PathBuf::from(&Dir).join("AbioticFactor/Binaries/Win64")],
        None => steamLibraries().into_iter().map(|Library| Library.join(Chosen.Subdir)).collect(),
    };
    Candidates
        .into_iter()
        .find(|Dir| Dir.join(Chosen.Exe).exists())
        .ok_or_else(|| format!("couldn't find the {} ({}): pass --game <its folder> or set {}", Chosen.Label, Chosen.Exe, Chosen.Variable))
}

fn place(Built: &Path, Target: &Path) -> Result<(), String> {
    let Staging = Target.with_extension("dll.new");
    fs::copy(Built, &Staging).map_err(|Problem| format!("copying to {}: {Problem}", Staging.display()))?;
    fs::rename(&Staging, Target).map_err(|Problem| {
        let _ = fs::remove_file(&Staging);
        format!("replacing {} (is the game running on Windows?): {Problem}", Target.display())
    })
}

fn isOurs(Dll: &Path) -> bool {
    fs::read(Dll).map(|Bytes| Bytes.windows(Mark.len()).any(|Window| Window == Mark)).unwrap_or(false)
}

fn install(Chosen: &Install, Given: Option<String>) -> Result<(), String> {
    let Built = buildPackage("science-proxy", "dwmapi", true)?;
    let Dir = gameDir(Chosen, Given)?;
    let Target = Dir.join(Chosen.Proxy);
    if Target.exists() && !isOurs(&Target) {
        return Err(format!("{} exists and isn't SCIENCE! (another loader?): not replacing it", Target.display()));
    }
    place(&Built, &Target)?;
    fs::create_dir_all(Dir.join("SCIENCE").join("Mods")).map_err(|Problem| Problem.to_string())?;
    println!("installed {}", Target.display());
    if !cfg!(windows) {
        println!("Linux/Proton: launch options   WINEDLLOVERRIDES=\"{}=n,b\" %command%", Chosen.Override);
    }
    Ok(())
}

fn uninstall(Chosen: &Install, Given: Option<String>) -> Result<(), String> {
    let Dir = gameDir(Chosen, Given)?;
    let Target = Dir.join(Chosen.Proxy);
    if !Target.exists() {
        println!("not installed");
        return Ok(());
    }
    if !isOurs(&Target) {
        return Err(format!("{} isn't SCIENCE!: leaving it alone", Target.display()));
    }
    fs::remove_file(&Target).map_err(|Problem| Problem.to_string())?;
    println!("removed {} (logs and mods stay in {})", Target.display(), Dir.join("SCIENCE").display());
    Ok(())
}

fn installMod(Chosen: &Install, Name: &str, Given: Option<String>) -> Result<(), String> {
    if !workspaceRoot().join("mods").join(Name).join("Cargo.toml").exists() {
        return Err(format!("no mod at mods/{Name}"));
    }
    let Built = buildPackage(Name, &Name.replace('-', "_"), true)?;
    let Folder = gameDir(Chosen, Given)?.join("SCIENCE").join("Mods");
    fs::create_dir_all(&Folder).map_err(|Problem| Problem.to_string())?;
    let Target = Folder.join(format!("{Name}.dll"));
    place(&Built, &Target)?;
    println!("installed {}", Target.display());
    Ok(())
}

fn removeMod(Chosen: &Install, Name: &str, Given: Option<String>) -> Result<(), String> {
    let Target = gameDir(Chosen, Given)?.join("SCIENCE").join("Mods").join(format!("{Name}.dll"));
    if !Target.exists() {
        println!("{} is not installed", Target.display());
        return Ok(());
    }
    fs::remove_file(&Target).map_err(|Problem| Problem.to_string())?;
    println!("removed {}", Target.display());
    Ok(())
}
