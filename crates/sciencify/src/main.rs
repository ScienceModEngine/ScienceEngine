#![allow(non_snake_case, non_upper_case_globals)]

mod bundle;
mod compile;
mod manifest;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use manifest::Manifest;

const WindowsTarget: &str = "x86_64-pc-windows-gnu";
const WindowsLinker: &str = "x86_64-w64-mingw32-gcc";
const ClientSubdir: &str = "steamapps/common/AbioticFactor/AbioticFactor/Binaries/Win64";
const ServerSubdir: &str = "steamapps/common/Abiotic Factor Dedicated Server/AbioticFactor/Binaries/Win64";
const ClientExe: &str = "AbioticFactor-Win64-Shipping.exe";
const ServerExe: &str = "AbioticFactorServer-Win64-Shipping.exe";

const Usage: &str = "sciencify: build tool for SCIENCE! mods

  sciencify new <folder> --identity <author.name> [--name <Name>] [--side client|server|both] [--sdk <path>]
  sciencify check                 validate Science.toml and the project
  sciencify build [--debug]       compile the mod DLL and its asset bundle into dist/
  sciencify install [--server] [--game <dir>]   build and copy into SCIENCE/Mods
  sciencify package               build and write one .scimod file for sharing

Run the commands inside a mod folder (the one with Science.toml), or pass --path <folder>.";

struct Options {
    Words: Vec<String>,
    Flags: Vec<(String, Option<String>)>,
}

impl Options {
    fn parse() -> Options {
        let mut Words = Vec::new();
        let mut Flags = Vec::new();
        let Args: Vec<String> = env::args().skip(1).collect();
        let mut Index = 0;
        while Index < Args.len() {
            let Arg = &Args[Index];
            if let Some(Name) = Arg.strip_prefix("--") {
                let TakesValue = matches!(Name, "identity" | "name" | "side" | "sdk" | "game" | "path");
                let Value = if TakesValue { Args.get(Index + 1).cloned() } else { None };
                if TakesValue {
                    Index += 1;
                }
                Flags.push((Name.to_string(), Value));
            } else {
                Words.push(Arg.clone());
            }
            Index += 1;
        }
        Options { Words, Flags }
    }

    fn flag(&self, Name: &str) -> Option<String> {
        self.Flags.iter().find(|(Key, _)| Key == Name).and_then(|(_, Value)| Value.clone())
    }

    fn has(&self, Name: &str) -> bool {
        self.Flags.iter().any(|(Key, _)| Key == Name)
    }
}

fn main() -> ExitCode {
    let Chosen = Options::parse();
    let Outcome = match Chosen.Words.first().map(String::as_str).unwrap_or("help") {
        "new" => create(&Chosen),
        "check" => projectFolder(&Chosen).and_then(|Folder| check(&Folder).map(|Found| println!("ok: {} ({}, {} side)", Found.Identity, Found.Name, Found.Side))),
        "build" => projectFolder(&Chosen).and_then(|Folder| build(&Folder, !Chosen.has("debug")).map(|_| ())),
        "install" => projectFolder(&Chosen).and_then(|Folder| install(&Folder, &Chosen)),
        "package" => projectFolder(&Chosen).and_then(|Folder| package(&Folder)),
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

fn projectFolder(Chosen: &Options) -> Result<PathBuf, String> {
    let Start = Chosen.flag("path").map(PathBuf::from).unwrap_or(env::current_dir().map_err(|Problem| Problem.to_string())?);
    let Start = Start.canonicalize().map_err(|Problem| format!("{}: {Problem}", Start.display()))?;
    let mut Current = Some(Start.as_path());
    while let Some(Folder) = Current {
        if Folder.join(manifest::FileName).exists() {
            return Ok(Folder.to_path_buf());
        }
        Current = Folder.parent();
    }
    Err(format!("no {} in {} or its parents", manifest::FileName, Start.display()))
}

fn defaultSdk() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().map(|Crates| Crates.join("science")).unwrap_or_default()
}

fn crateName(Folder: &Path) -> String {
    let Raw = Folder.file_name().map(|Name| Name.to_string_lossy().to_ascii_lowercase()).unwrap_or_else(|| "mod".into());
    Raw.chars().map(|Letter| if Letter.is_ascii_alphanumeric() { Letter } else { '-' }).collect::<String>().trim_matches('-').to_string()
}

fn sideIdent(Side: &str) -> &'static str {
    match Side {
        "server" => "Server",
        "both" => "Both",
        _ => "Client",
    }
}

fn create(Chosen: &Options) -> Result<(), String> {
    let Folder = PathBuf::from(Chosen.Words.get(1).ok_or("new <folder>: name the folder to create")?);
    if Folder.join(manifest::FileName).exists() {
        return Err(format!("{} already has a {}", Folder.display(), manifest::FileName));
    }
    let Crate = crateName(&Folder);
    let Identity = Chosen.flag("identity").ok_or("new needs --identity <author.name>")?;
    let Found = Manifest {
        Identity,
        Name: Chosen.flag("name").unwrap_or_else(|| Crate.clone()),
        Version: "0.1.0".into(),
        Side: Chosen.flag("side").unwrap_or_else(|| "client".into()).to_ascii_lowercase(),
        Crate: Crate.clone(),
        Assets: "assets".into(),
        FontSizes: String::new(),
    };
    manifest::check(&Found)?;
    let Sdk = Chosen.flag("sdk").map(PathBuf::from).unwrap_or_else(defaultSdk);
    let SdkText = Sdk.to_string_lossy().replace('\\', "/");
    let Files: Vec<(&str, String)> = vec![
        (manifest::FileName, manifest::render(&Found)),
        (
            "Cargo.toml",
            format!(
                "[package]\nname = \"{Crate}\"\nversion = \"0.1.0\"\nedition = \"2024\"\nbuild = \"build.rs\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n\n[dependencies]\nscience = {{ path = \"{SdkText}\" }}\n\n[workspace]\n"
            ),
        ),
        (
            "build.rs",
            "#![allow(non_snake_case)]\n\nfn main() {\n    println!(\"cargo:rerun-if-changed=Science.toml\");\n    let Text = std::fs::read_to_string(\"Science.toml\").unwrap_or_default();\n    for Line in Text.lines() {\n        let Some((Key, Value)) = Line.split_once('=') else { continue };\n        let Value = Value.trim().trim_matches('\"');\n        match Key.trim() {\n            \"identity\" => println!(\"cargo:rustc-env=SCIENCE_IDENTITY={Value}\"),\n            \"name\" => println!(\"cargo:rustc-env=SCIENCE_NAME={Value}\"),\n            _ => {}\n        }\n    }\n}\n".to_string(),
        ),
        (
            "src/lib.rs",
            format!(
                "#![allow(non_snake_case)]\n\nmod hello;\n\nscience::scienceMod! {{\n    Identity: env!(\"SCIENCE_IDENTITY\"),\n    Name: env!(\"SCIENCE_NAME\"),\n    Side: {},\n    Parts: [hello],\n}}\n",
                sideIdent(&Found.Side)
            ),
        ),
        ("src/hello.rs", "use science::Mod;\n\npub fn setup(Science: &Mod) -> Result<(), String> {\n    Science.info(\"hello from a new SCIENCE! mod\");\n    Ok(())\n}\n".to_string()),
        ("assets/README.txt", "Files in this folder are compiled into the mod's .sciasset bundle by sciencify build.\n".to_string()),
        (".gitignore", "/target\n/dist\n".to_string()),
    ];
    for (Name, Text) in Files {
        let Target = Folder.join(Name);
        if let Some(Parent) = Target.parent() {
            fs::create_dir_all(Parent).map_err(|Problem| format!("{}: {Problem}", Parent.display()))?;
        }
        fs::write(&Target, Text).map_err(|Problem| format!("{}: {Problem}", Target.display()))?;
    }
    println!("created {} ({}, {} side)", Folder.display(), Found.Identity, Found.Side);
    println!("next: cd {} && sciencify install", Folder.display());
    Ok(())
}

fn check(Folder: &Path) -> Result<Manifest, String> {
    let Found = manifest::read(Folder)?;
    if !Folder.join("Cargo.toml").exists() {
        return Err("Cargo.toml is missing".into());
    }
    let Source = fs::read_to_string(Folder.join("src/lib.rs")).map_err(|Problem| format!("src/lib.rs: {Problem}"))?;
    if !Source.contains("scienceMod!") {
        return Err("src/lib.rs does not declare the mod with science::scienceMod!".into());
    }
    let Wanted = format!("Side: {}", sideIdent(&Found.Side));
    if !Source.contains(&Wanted) {
        println!("warning: Science.toml says side = \"{}\" but src/lib.rs does not contain \"{Wanted}\"", Found.Side);
    }
    Ok(Found)
}

fn cargoVersion(Folder: &Path) -> String {
    fs::read_to_string(Folder.join("Cargo.toml"))
        .unwrap_or_default()
        .lines()
        .find_map(|Line| Line.trim().strip_prefix("version").and_then(|Rest| Rest.split_once('=')).map(|(_, Value)| Value.trim().trim_matches('"').to_string()))
        .unwrap_or_else(|| "0.0.0".into())
}

struct Built {
    Found: Manifest,
    Output: PathBuf,
    Files: Vec<PathBuf>,
}

fn build(Folder: &Path, Release: bool) -> Result<Built, String> {
    let Found = check(Folder)?;
    let TargetDir = Folder.join("target");
    let mut Cargo = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    Cargo.current_dir(Folder).args(["build", "--lib", "--manifest-path"]).arg(Folder.join("Cargo.toml")).arg("--target-dir").arg(&TargetDir);
    if Release {
        Cargo.arg("--release");
    }
    let mut Out = TargetDir.clone();
    if !cfg!(windows) {
        Cargo.args(["--target", WindowsTarget, "--config"]).arg(format!("target.{WindowsTarget}.linker=\"{WindowsLinker}\""));
        Out = Out.join(WindowsTarget);
    }
    let Status = Cargo.status().map_err(|Problem| format!("running cargo: {Problem}"))?;
    if !Status.success() {
        return Err("cargo build failed".into());
    }
    let Library = Found.Crate.replace('-', "_");
    let Dll = Out.join(if Release { "release" } else { "debug" }).join(format!("{Library}.dll"));
    if !Dll.exists() {
        return Err(format!("built, but {} is missing (is crate-type cdylib?)", Dll.display()));
    }
    let Output = Folder.join("dist").join(&Found.Crate);
    fs::create_dir_all(&Output).map_err(|Problem| Problem.to_string())?;
    for Old in fs::read_dir(&Output).map_err(|Problem| Problem.to_string())?.flatten() {
        let _ = fs::remove_file(Old.path());
    }
    let mut Files = Vec::new();
    let DllTarget = Output.join(format!("{}.dll", Found.Crate));
    fs::copy(&Dll, &DllTarget).map_err(|Problem| format!("{}: {Problem}", DllTarget.display()))?;
    Files.push(DllTarget);
    let ManifestTarget = Output.join(manifest::FileName);
    fs::copy(Folder.join(manifest::FileName), &ManifestTarget).map_err(|Problem| Problem.to_string())?;
    Files.push(ManifestTarget);
    let Assets = bundle::gather(&Folder.join(&Found.Assets))?;
    let Assets: Vec<bundle::Entry> = Assets.into_iter().filter(|Item| !Item.Path.eq_ignore_ascii_case("README.txt")).collect();
    let mut AssetNote = "no assets".to_string();
    if !Assets.is_empty() {
        let (Assets, Images, Fonts, Shaders) = compile::compileAll(Assets, &compile::fontSizes(&Found.FontSizes))?;
        let BundleTarget = Output.join(format!("{}.sciasset", Found.Crate));
        bundle::write(&BundleTarget, bundle::AssetMagic, &Assets)?;
        let Total: usize = Assets.iter().map(|Item| Item.Bytes.len()).sum();
        AssetNote = format!("{} asset(s): {Images} image(s), {Fonts} font(s), {Shaders} shader(s), {:.1} KB", Assets.len(), Total as f64 / 1024.0);
        Files.push(BundleTarget);
    }
    println!("built {} {} ({AssetNote}) into {}", Found.Identity, cargoVersion(Folder), Output.display());
    Ok(Built { Found, Output, Files })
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

fn gameDir(Server: bool, Given: Option<String>) -> Result<PathBuf, String> {
    let (Subdir, Exe, Variable) = if Server { (ServerSubdir, ServerExe, "SCIENCE_SERVER_DIR") } else { (ClientSubdir, ClientExe, "SCIENCE_GAME_DIR") };
    let Candidates: Vec<PathBuf> = match Given.or_else(|| env::var(Variable).ok()) {
        Some(Dir) => vec![PathBuf::from(&Dir), PathBuf::from(&Dir).join("AbioticFactor/Binaries/Win64")],
        None => steamLibraries().into_iter().map(|Library| Library.join(Subdir)).collect(),
    };
    Candidates.into_iter().find(|Dir| Dir.join(Exe).exists()).ok_or_else(|| format!("couldn't find {Exe}: pass --game <its folder> or set {Variable}"))
}

fn install(Folder: &Path, Chosen: &Options) -> Result<(), String> {
    let Result = build(Folder, true)?;
    let Server = Chosen.has("server");
    if Server && Result.Found.Side == "client" {
        println!("warning: {} is a client mod; the server will skip it", Result.Found.Identity);
    }
    if !Server && Result.Found.Side == "server" {
        println!("warning: {} is a server mod; the game will skip it", Result.Found.Identity);
    }
    let Target = gameDir(Server, Chosen.flag("game"))?.join("SCIENCE").join("Mods").join(&Result.Found.Crate);
    fs::create_dir_all(&Target).map_err(|Problem| format!("{}: {Problem}", Target.display()))?;
    for File in &Result.Files {
        let Name = File.file_name().ok_or("bad file name")?;
        let Destination = Target.join(Name);
        let Staging = Destination.with_extension("new");
        fs::copy(File, &Staging).map_err(|Problem| format!("{}: {Problem}", Staging.display()))?;
        fs::rename(&Staging, &Destination).map_err(|Problem| format!("{} (is the game running on Windows?): {Problem}", Destination.display()))?;
    }
    println!("installed into {}", Target.display());
    let _ = Result.Output;
    Ok(())
}

fn package(Folder: &Path) -> Result<(), String> {
    let Result = build(Folder, true)?;
    let mut Entries = Vec::new();
    for File in &Result.Files {
        let Bytes = fs::read(File).map_err(|Problem| format!("{}: {Problem}", File.display()))?;
        let Name = File.file_name().map(|Name| Name.to_string_lossy().into_owned()).unwrap_or_default();
        Entries.push(bundle::Entry { Hash: bundle::hash(&Bytes), Path: Name, Bytes });
    }
    let Target = Folder.join("dist").join(format!("{}-{}.scimod", Result.Found.Crate, cargoVersion(Folder)));
    bundle::write(&Target, bundle::PackageMagic, &Entries)?;
    println!("packaged {}", Target.display());
    Ok(())
}
