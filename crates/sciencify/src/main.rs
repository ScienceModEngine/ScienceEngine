#![allow(non_snake_case, non_upper_case_globals)]

mod bundle;
mod compile;
mod loader;
mod manifest;
mod skin;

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

  sciencify new <folder> --identity <author.name> [--name <Name>] [--side client|server|both] [--sdk <path>] [--no-setup]
                                  make a project, download the SDK, and install SCIENCE! in the game if it is missing
  sciencify check                 validate Science.toml and the project
  sciencify build [--debug]       compile the mod DLL and its asset bundle into dist/
  sciencify install [--server] [--game <dir>]   build and copy into SCIENCE/Mods
  sciencify package               build and write one .scimod file for sharing
  sciencify api                   write the type file and crate other mods use to call this library
  sciencify setup [--server] [--game <dir>]   install or update SCIENCE! itself in the game
  sciencify version               print the Sciencify version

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
        "api" => projectFolder(&Chosen).and_then(|Folder| api(&Folder).map(|_| ())),
        "setup" => setupLoader(&Chosen),
        "version" => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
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
        Content: "content".into(),
        Depends: None,
        Api: "src/api.rs".into(),
    };
    manifest::check(&Found)?;
    let SdkLine = sdkDependency(Chosen.flag("sdk"));
    let Files: Vec<(&str, String)> = vec![
        (manifest::FileName, manifest::render(&Found)),
        (
            "Cargo.toml",
            format!(
                "[package]\nname = \"{Crate}\"\nversion = \"0.1.0\"\nedition = \"2024\"\nbuild = \"build.rs\"\n\n[lib]\ncrate-type = [\"cdylib\"]\n\n[dependencies]\n{SdkLine}\n\n[workspace]\n"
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
    fetchSdk(&Folder);
    checkToolchain();
    if !Chosen.has("no-setup") {
        ensureLoader(false, Chosen.flag("game"));
    }
    println!("next: cd {} && sciencify install", Folder.display());
    Ok(())
}

const SdkPackage: &str = "ScienceEngine";

fn sdkRequirement() -> String {
    env!("CARGO_PKG_VERSION").split('.').take(2).collect::<Vec<_>>().join(".")
}

fn setupLoader(Chosen: &Options) -> Result<(), String> {
    let Server = Chosen.has("server");
    let Dir = gameDir(Server, Chosen.flag("game"))?;
    println!("{}", loader::setup(&Dir, Server, Chosen.has("force"))?);
    if let Some(Note) = loader::launchNote(Server) {
        println!("{Note}");
    }
    Ok(())
}

fn ensureLoader(Server: bool, Given: Option<String>) {
    let Dir = match gameDir(Server, Given) {
        Ok(Found) => Found,
        Err(_) => {
            println!("note: {} was not found, so SCIENCE! was not installed; when it is, run sciencify setup{}", if Server { "the dedicated server" } else { "Abiotic Factor" }, if Server { " --server" } else { "" });
            return;
        }
    };
    if let Some(Version) = loader::installedVersion(&Dir) {
        println!("SCIENCE! {Version} is installed in the {}", if Server { "dedicated server" } else { "game" });
        return;
    }
    match loader::setup(&Dir, Server, false) {
        Ok(Line) => {
            println!("{Line}");
            if let Some(Note) = loader::launchNote(Server) {
                println!("{Note}");
            }
        }
        Err(Problem) => println!("warning: SCIENCE! could not be installed: {Problem} (try sciencify setup)"),
    }
}

fn output(Program: &str, Arguments: &[&str]) -> Option<String> {
    let Ran = Command::new(Program).args(Arguments).output().ok()?;
    Ran.status.success().then(|| String::from_utf8_lossy(&Ran.stdout).to_string())
}

fn checkToolchain() {
    if cfg!(windows) {
        return;
    }
    if !output("rustup", &["target", "list", "--installed"]).is_some_and(|List| List.lines().any(|Line| Line.trim() == WindowsTarget)) {
        println!("needed: the Windows target, rustup target add {WindowsTarget}");
    }
    if output(WindowsLinker, &["--version"]).is_none() {
        println!("needed: the MinGW linker {WindowsLinker} (mingw-w64-gcc on Arch, gcc-mingw-w64-x86-64 on Debian and Ubuntu, mingw64-gcc on Fedora)");
    }
}

fn fetchSdk(Folder: &Path) {
    let Fetched = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into())).arg("fetch").arg("--manifest-path").arg(Folder.join("Cargo.toml")).status();
    match Fetched {
        Ok(Status) if Status.success() => println!("downloaded the SCIENCE! SDK ({SdkPackage})"),
        _ => println!("warning: the SDK could not be downloaded now; cargo will fetch it on the first build"),
    }
}

fn sdkDependency(Given: Option<String>) -> String {
    let Local = Given.map(PathBuf::from).or_else(|| Some(defaultSdk()).filter(|Found| Found.join("Cargo.toml").is_file()));
    match Local {
        Some(Found) => format!("science = {{ path = \"{}\", package = \"{SdkPackage}\" }}", Found.to_string_lossy().replace('\\', "/")),
        None => format!("{SdkPackage} = \"{}\"", sdkRequirement()),
    }
}

fn sourceList(Source: &str, Key: &str) -> Vec<String> {
    let Some(Start) = Source.find(&format!("{Key}: [")) else { return Vec::new() };
    let Rest = &Source[Start + Key.len() + 3..];
    let Inside = &Rest[..Rest.find(']').unwrap_or(Rest.len())];
    Inside.split(',').map(|Item| Item.trim().trim_matches('"').to_string()).filter(|Item| !Item.is_empty()).collect()
}

fn identityOf(Spec: &str) -> String {
    Spec.split(|Letter: char| Letter.is_whitespace() || matches!(Letter, '>' | '<' | '=' | '@' | '^' | '~')).next().unwrap_or("").to_string()
}

fn sourceDepends(Folder: &Path) -> Vec<String> {
    sourceList(&fs::read_to_string(Folder.join("src/lib.rs")).unwrap_or_default(), "Depends")
}

fn packagedManifest(Folder: &Path, Found: &Manifest) -> Result<String, String> {
    let mut Text = fs::read_to_string(Folder.join(manifest::FileName)).map_err(|Problem| Problem.to_string())?;
    if !Text.ends_with('\n') {
        Text.push('\n');
    }
    let HasKey = |Key: &str| Text.lines().any(|Line| Line.split('=').next().is_some_and(|Name| Name.trim() == Key));
    if !HasKey("version") {
        Text.push_str(&format!("version = \"{}\"\n", cargoVersion(Folder)));
    }
    if Found.Depends.is_none() {
        let Wanted = sourceDepends(Folder);
        if !Wanted.is_empty() {
            Text.push_str(&manifest::dependsLine(&Wanted));
            Text.push('\n');
        }
    }
    Ok(Text)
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
    if let Some(Listed) = &Found.Depends {
        let Listed: Vec<String> = Listed.iter().map(|Spec| identityOf(Spec)).collect();
        for Spec in sourceList(&Source, "Depends") {
            if !Listed.contains(&identityOf(&Spec)) {
                println!("warning: src/lib.rs depends on {Spec}, but the depends list in Science.toml does not name it (the installer reads Science.toml)");
            }
        }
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
    Files: Vec<(PathBuf, String)>,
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
        let _ = if Old.path().is_dir() { fs::remove_dir_all(Old.path()) } else { fs::remove_file(Old.path()) };
    }
    let mut Files = Vec::new();
    let DllTarget = Output.join(format!("{}.dll", Found.Crate));
    fs::copy(&Dll, &DllTarget).map_err(|Problem| format!("{}: {Problem}", DllTarget.display()))?;
    Files.push((DllTarget, format!("{}.dll", Found.Crate)));
    let ManifestTarget = Output.join(manifest::FileName);
    fs::write(&ManifestTarget, packagedManifest(Folder, &Found)?).map_err(|Problem| format!("{}: {Problem}", ManifestTarget.display()))?;
    Files.push((ManifestTarget, manifest::FileName.to_string()));
    let mut ContentNote = String::new();
    let ContentFolder = Folder.join(&Found.Content);
    if let Ok(Entries) = fs::read_dir(&ContentFolder) {
        let mut Packs: Vec<PathBuf> = Entries.flatten().map(|Entry| Entry.path()).filter(|File| File.extension().map(|Extension| ["pak", "utoc", "ucas"].iter().any(|Known| Extension.eq_ignore_ascii_case(Known))).unwrap_or(false)).collect();
        Packs.sort();
        if !Packs.is_empty() {
            let ContentOutput = Output.join("content");
            fs::create_dir_all(&ContentOutput).map_err(|Problem| Problem.to_string())?;
            let mut Bytes = 0u64;
            for Pack in &Packs {
                let Name = Pack.file_name().map(|Name| Name.to_string_lossy().into_owned()).unwrap_or_default();
                let Destination = ContentOutput.join(&Name);
                Bytes += fs::copy(Pack, &Destination).map_err(|Problem| format!("{}: {Problem}", Pack.display()))?;
                Files.push((Destination, format!("content/{Name}")));
            }
            let Paks = Packs.iter().filter(|File| File.extension().map(|Extension| Extension.eq_ignore_ascii_case("pak")).unwrap_or(false)).count();
            ContentNote = format!(", {Paks} content pack(s), {:.1} MB", Bytes as f64 / 1_048_576.0);
        }
    }
    let Assets = bundle::gather(&Folder.join(&Found.Assets))?;
    let Assets: Vec<bundle::Entry> = Assets.into_iter().filter(|Item| !Item.Path.eq_ignore_ascii_case("README.txt")).collect();
    let mut AssetNote = "no assets".to_string();
    if !Assets.is_empty() {
        let (Assets, Images, Fonts, Shaders, Skins) = compile::compileAll(Assets, &compile::fontSizes(&Found.FontSizes))?;
        let BundleTarget = Output.join(format!("{}.sciasset", Found.Crate));
        bundle::write(&BundleTarget, bundle::AssetMagic, &Assets)?;
        let Total: usize = Assets.iter().map(|Item| Item.Bytes.len()).sum();
        AssetNote = format!("{} asset(s): {Images} image(s), {Fonts} font(s), {Shaders} shader(s), {Skins} animated model(s), {:.1} KB", Assets.len(), Total as f64 / 1024.0);
        Files.push((BundleTarget, format!("{}.sciasset", Found.Crate)));
    }
    println!("built {} {} ({AssetNote}{ContentNote}) into {}", Found.Identity, cargoVersion(Folder), Output.display());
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
    let Game = gameDir(Server, Chosen.flag("game"))?;
    if loader::installedVersion(&Game).is_none() {
        ensureLoader(Server, Chosen.flag("game"));
    }
    let Target = Game.join("SCIENCE").join("Mods").join(&Result.Found.Crate);
    fs::create_dir_all(&Target).map_err(|Problem| format!("{}: {Problem}", Target.display()))?;
    let _ = fs::remove_dir_all(Target.join("content"));
    for (File, Relative) in &Result.Files {
        let Destination = Target.join(Relative);
        if let Some(Parent) = Destination.parent() {
            fs::create_dir_all(Parent).map_err(|Problem| format!("{}: {Problem}", Parent.display()))?;
        }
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
    for (File, Relative) in &Result.Files {
        let Bytes = fs::read(File).map_err(|Problem| format!("{}: {Problem}", File.display()))?;
        Entries.push(bundle::Entry { Hash: bundle::hash(&Bytes), Path: Relative.clone(), Bytes });
    }
    let Target = Folder.join("dist").join(format!("{}-{}.scimod", Result.Found.Crate, cargoVersion(Folder)));
    bundle::write(&Target, bundle::PackageMagic, &Entries)?;
    println!("packaged {}", Target.display());
    if Folder.join(&Result.Found.Api).is_file() {
        api(Folder)?;
    }
    Ok(())
}

fn api(Folder: &Path) -> Result<PathBuf, String> {
    let Found = check(Folder)?;
    let Source = Folder.join(&Found.Api);
    let Text = fs::read_to_string(&Source).map_err(|_| format!("{} is missing: put the types other mods use (the #[repr(C)] table and its Interface impl) in it, and use it from src/lib.rs with mod api;", Source.display()))?;
    if Text.contains("crate::") || Text.contains("super::") {
        return Err(format!("{} uses crate:: or super::; the type file must only use science and std", Source.display()));
    }
    let mut Body = String::new();
    if !Text.contains("#![allow(") {
        Body.push_str("#![allow(non_snake_case, non_upper_case_globals)]\n\n");
    }
    Body.push_str(&Text);
    if !Text.contains("pub const Identity") {
        Body.push_str(&format!("\npub const Identity: &str = \"{}\";\n", Found.Identity));
    }
    let Dist = Folder.join("dist");
    let Crate = format!("{}-api", Found.Crate);
    let Single = Dist.join(format!("{}_api.rs", Found.Crate.replace('-', "_")));
    let CrateFolder = Dist.join(&Crate);
    fs::create_dir_all(CrateFolder.join("src")).map_err(|Problem| Problem.to_string())?;
    fs::write(&Single, &Body).map_err(|Problem| format!("{}: {Problem}", Single.display()))?;
    fs::write(CrateFolder.join("src").join("lib.rs"), &Body).map_err(|Problem| Problem.to_string())?;
    let Manifest = format!(
        "[package]\nname = \"{Crate}\"\nversion = \"{}\"\nedition = \"2024\"\ndescription = \"Types for calling the {} SCIENCE! library ({})\"\n\n[dependencies]\n{}\n",
        cargoVersion(Folder),
        Found.Name,
        Found.Identity,
        sdkDependency(None)
    );
    fs::write(CrateFolder.join("Cargo.toml"), Manifest).map_err(|Problem| Problem.to_string())?;
    println!("wrote {} and the crate {}", Single.display(), CrateFolder.display());
    println!("addons: add {Crate} = {{ path = \"...\" }} to Cargo.toml, and \"{}\" to Depends in scienceMod!", Found.Identity);
    Ok(Single)
}
