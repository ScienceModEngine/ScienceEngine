#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(non_snake_case, non_upper_case_globals)]

mod app;
mod desktop;
mod epic;
mod install;
mod mods;
mod release;
mod selfinstall;
mod steam;
mod style;
mod tools;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

use install::{Location, State};
use release::Release;

const Usage: &str = "science-installer: installs SCIENCE! for Abiotic Factor from its GitHub releases

  science-installer                              open the installer window
  science-installer status                       what is installed and the newest release
  science-installer install [--version <tag>]    install or update SCIENCE!
  science-installer uninstall [--all]            remove SCIENCE! (--all: also its mods, settings and logs)
  science-installer mods                         list installed mods
  science-installer add-mod <file or folder>     install mods from a .scimod, .zip, .rar, .7z or folder
  science-installer remove-mod <name>            remove an installed mod
  science-installer enable-mod <identity>        turn a mod on (disable-mod turns it off)
  science-installer launch-option                add the Proton launch option to Steam (Linux, Steam closed)
  science-installer move-mod <identity> up|down  change the load order
  science-installer install-app [--desktop]      install this installer as an app (menu entry, shortcut)
  science-installer uninstall-app                remove the installer app and its shortcuts
  science-installer update-installer             update this installer to the newest release
  science-installer sciencify [--version <tag>]  install Sciencify, the mod build tool

  --server          the dedicated server instead of the game
  --game <folder>   a game or server folder the installer did not find
  --force           install mods even when a dependency is missing";

#[cfg(windows)]
fn attachConsole() {
    unsafe extern "system" {
        fn AttachConsole(Process: u32) -> i32;
    }
    unsafe {
        AttachConsole(u32::MAX);
    }
}

#[cfg(not(windows))]
fn attachConsole() {}

struct Options {
    Words: Vec<String>,
    Flags: Vec<(String, Option<String>)>,
}

impl Options {
    fn parse(Args: Vec<String>) -> Options {
        let (mut Words, mut Flags) = (Vec::new(), Vec::new());
        let mut Index = 0;
        while Index < Args.len() {
            if let Some(Name) = Args[Index].strip_prefix("--") {
                let TakesValue = matches!(Name, "game" | "version");
                let Value = if TakesValue { Args.get(Index + 1).cloned() } else { None };
                if TakesValue {
                    Index += 1;
                }
                Flags.push((Name.to_string(), Value));
            } else {
                Words.push(Args[Index].clone());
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

fn location(Chosen: &Options) -> Result<Location, String> {
    let Server = Chosen.has("server");
    if let Some(Given) = Chosen.flag("game") {
        return install::locate(&PathBuf::from(&Given)).filter(|Found| Found.Kind.IsServer == Server).ok_or_else(|| format!("{Given} is not a {} folder", if Server { "dedicated server" } else { "game" }));
    }
    install::locations()
        .into_iter()
        .find(|Found| Found.Kind.IsServer == Server)
        .ok_or_else(|| format!("the {} was not found; pass --game <its folder>", if Server { "dedicated server" } else { "game" }))
}

fn release(Chosen: &Options) -> Result<Release, String> {
    let All = release::list()?;
    match Chosen.flag("version") {
        Some(Tag) => All.into_iter().find(|Found| Found.Tag.eq_ignore_ascii_case(&Tag) || Found.version() == Tag.trim_start_matches('v')).ok_or_else(|| format!("there is no release {Tag}")),
        None => release::newest(&All).cloned().ok_or_else(|| "there is no release".to_string()),
    }
}

fn describe(Found: &State) -> String {
    match Found {
        State::NotInstalled => "not installed".to_string(),
        State::Installed(Known) => format!("SCIENCE! {} installed", Known.Version.clone().unwrap_or_else(|| "(unknown version)".to_string())),
        State::Foreign(File) => format!("{File} belongs to another program"),
    }
}

fn status() -> Result<(), String> {
    let Found = install::locations();
    if Found.is_empty() {
        println!("no Abiotic Factor install was found; use --game <folder>");
    }
    for Item in &Found {
        println!("{} ({}): {}", Item.Kind.Label, Item.Store.label(), Item.Folder.display());
        println!("  {}", describe(&install::state(&Item.Folder, Item.Kind)));
        if let Some(Help) = install::launchHelp(Item) {
            let Set = install::launchSet(Item).map(|On| if On { " (set)" } else { " (not set yet)" }).unwrap_or("");
            println!("  {Help}\n    {}{Set}", install::launchText(Item));
        }
        for Gap in mods::unmet(&Item.Folder) {
            println!("  warning: {} needs {}, which is not installed", Gap.Mod, Gap.Needs);
        }
    }
    match release::list() {
        Ok(All) => {
            if let Some(Newest) = release::newest(&All) {
                println!("newest release: {} ({})", Newest.Tag, Newest.Published);
            }
        }
        Err(Problem) => println!("releases: {Problem}"),
    }
    Ok(())
}

fn addMods(Chosen: &Options) -> Result<(), String> {
    let Source = PathBuf::from(Chosen.Words.get(1).ok_or("add-mod <file or folder>")?);
    let Target = location(Chosen)?;
    let (Found, Problems) = mods::open(&Source)?;
    for Problem in Problems {
        println!("skipped: {Problem}");
    }
    let Wanted: Vec<mods::Package> = Found.into_iter().filter(|Item| !Target.Kind.IsServer || Item.About.forServer()).collect();
    if Wanted.is_empty() {
        return Err("none of these mods run on the dedicated server".to_string());
    }
    let Gaps = mods::missing(&Target.Folder, &Wanted);
    for Gap in &Gaps {
        println!("warning: {} needs {}, which is not installed", Gap.Mod, Gap.Needs);
    }
    if !Gaps.is_empty() && !Chosen.has("force") {
        return Err("install the missing mods first, or pass --force".to_string());
    }
    for Item in &Wanted {
        println!("{}", mods::install(&Target.Folder, Item)?);
    }
    Ok(())
}

fn command(Chosen: &Options) -> Result<(), String> {
    let report = |Line: String| println!("{Line}");
    match Chosen.Words.first().map(String::as_str).unwrap_or("help") {
        "status" => status(),
        "install" => {
            let Target = location(Chosen)?;
            let Wanted = release(Chosen)?;
            println!("{}", install::install(&Target.Folder, Target.Kind, &Wanted, &report)?);
            if let Some(Help) = install::launchHelp(&Target)
                && install::launchSet(&Target) != Some(true)
            {
                println!("{Help}\n  {}", install::launchText(&Target));
            }
            Ok(())
        }
        "uninstall" => {
            let Target = location(Chosen)?;
            println!("{}", install::uninstall(&Target.Folder, Target.Kind, Chosen.has("all"))?);
            Ok(())
        }
        "mods" => {
            let Target = location(Chosen)?;
            let List = mods::ordered(&Target.Folder);
            if List.is_empty() {
                println!("no mods in {}", mods::modsFolder(&Target.Folder).display());
            }
            for Item in List {
                let About = Item.About.as_ref();
                println!(
                    "{} {} [{}] {}{}",
                    if Item.Enabled { "on " } else { "off" },
                    Item.title(),
                    Item.Entry,
                    About.map(|Known| Known.Identity.clone()).unwrap_or_else(|| "no Science.toml".to_string()),
                    About.and_then(|Known| Known.Version.clone()).map(|Version| format!(" {Version}")).unwrap_or_default()
                );
            }
            Ok(())
        }
        "add-mod" => addMods(Chosen),
        "remove-mod" => {
            let Target = location(Chosen)?;
            println!("{}", mods::remove(&Target.Folder, Chosen.Words.get(1).ok_or("remove-mod <name>")?)?);
            Ok(())
        }
        "enable-mod" | "disable-mod" => {
            let Target = location(Chosen)?;
            let Identity = Chosen.Words.get(1).ok_or("enable-mod <identity>")?;
            let On = Chosen.Words[0] == "enable-mod";
            mods::setEnabled(&Target.Folder, Identity, On)?;
            println!("{Identity} is {}", if On { "on" } else { "off" });
            Ok(())
        }
        "launch-option" => {
            let Target = location(Chosen)?;
            let Changed = steam::addLaunchOption(Target.Kind.App, Target.Kind.Override)?;
            println!("launch option added for {Changed} Steam user(s)");
            Ok(())
        }
        "move-mod" => {
            let Target = location(Chosen)?;
            let Identity = Chosen.Words.get(1).ok_or("move-mod <identity> up|down")?;
            let Up = match Chosen.Words.get(2).map(String::as_str) {
                Some("up") => true,
                Some("down") => false,
                _ => return Err("move-mod <identity> up|down".to_string()),
            };
            mods::moveMod(&Target.Folder, Identity, Up)?;
            println!("moved {Identity} {}", if Up { "up" } else { "down" });
            Ok(())
        }
        "install-app" => {
            println!("{}", selfinstall::install(Chosen.has("desktop"))?);
            Ok(())
        }
        "uninstall-app" => {
            println!("{}", selfinstall::uninstall()?);
            Ok(())
        }
        "update-installer" => {
            let All = release::list()?;
            let Some(Wanted) = selfinstall::newer(&All) else {
                println!("the installer {} is the newest", selfinstall::version());
                return Ok(());
            };
            println!("updated {}", selfinstall::update(&Wanted, &report)?.display());
            Ok(())
        }
        "sciencify" => {
            let Wanted = release(Chosen)?;
            println!("{}", tools::installSciencify(&Wanted, &report)?);
            Ok(())
        }
        _ => {
            println!("{Usage}");
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    let Args: Vec<String> = env::args().skip(1).collect();
    if Args.is_empty() {
        return app::run();
    }
    attachConsole();
    match command(&Options::parse(Args)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Problem) => {
            eprintln!("error: {Problem}");
            ExitCode::FAILURE
        }
    }
}
