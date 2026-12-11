use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::release::{self, Release};

pub const SciencifyName: &str = "sciencify";

#[cfg(windows)]
fn quiet(Command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    Command.creation_flags(0x08000000)
}

#[cfg(not(windows))]
fn quiet(Command: &mut Command) -> &mut Command {
    Command
}

fn home() -> Option<PathBuf> {
    env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

pub fn folder() -> PathBuf {
    let Cargo = env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| home().map(|Home| Home.join(".cargo"))).map(|Base| Base.join("bin"));
    if let Some(Found) = Cargo.filter(|Found| Found.is_dir()) {
        return Found;
    }
    if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("SCIENCE").join("bin")
    } else {
        home().unwrap_or_else(|| PathBuf::from(".")).join(".local").join("bin")
    }
}

fn executable() -> PathBuf {
    folder().join(if cfg!(windows) { "sciencify.exe" } else { "sciencify" })
}

fn output(Program: &str, Arguments: &[&str]) -> Option<String> {
    let Ran = quiet(Command::new(Program).args(Arguments)).output().ok()?;
    Ran.status.success().then(|| String::from_utf8_lossy(&Ran.stdout).trim().to_string())
}

pub fn installedSciencify() -> Option<(PathBuf, String)> {
    let Local = executable();
    if Local.is_file() {
        return Some((Local.clone(), output(&Local.to_string_lossy(), &["version"]).unwrap_or_else(|| "unknown version".to_string())));
    }
    output(SciencifyName, &["version"]).map(|Version| (PathBuf::from(SciencifyName), Version))
}

pub struct Setup {
    pub Cargo: Option<String>,
    pub WindowsTarget: bool,
    pub Linker: bool,
    pub OnPath: bool,
}

pub fn setup() -> Setup {
    let Cargo = output("cargo", &["--version"]);
    let WindowsTarget = cfg!(windows) || output("rustup", &["target", "list", "--installed"]).is_some_and(|List| List.lines().any(|Line| Line.trim() == "x86_64-pc-windows-gnu"));
    let Linker = cfg!(windows) || output("x86_64-w64-mingw32-gcc", &["--version"]).is_some();
    let Separator = if cfg!(windows) { ';' } else { ':' };
    let Wanted = fs::canonicalize(folder()).unwrap_or_else(|_| folder());
    let OnPath = env::var("PATH").unwrap_or_default().split(Separator).any(|Entry| fs::canonicalize(Entry).map(|Real| Real == Wanted).unwrap_or(false));
    Setup { Cargo, WindowsTarget, Linker, OnPath }
}

pub fn installSciencify(Wanted: &Release, report: &dyn Fn(String)) -> Result<String, String> {
    let (Asset, File) = Wanted.tool(SciencifyName)?;
    report(format!("downloading {} ({:.1} MB)", Asset.Name, Asset.Size as f64 / 1_048_576.0));
    let Bytes = release::download(&Asset)?;
    let Folder = folder();
    fs::create_dir_all(&Folder).map_err(|Problem| format!("{}: {Problem}", Folder.display()))?;
    let Target = Folder.join(&File);
    let Staging = Folder.join(format!("{File}.science-new"));
    fs::write(&Staging, &Bytes).map_err(|Problem| format!("{}: {Problem}", Staging.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&Staging, fs::Permissions::from_mode(0o755)).map_err(|Problem| Problem.to_string())?;
    }
    fs::rename(&Staging, &Target).map_err(|Problem| {
        let _ = fs::remove_file(&Staging);
        format!("replacing {} (is it running?): {Problem}", Target.display())
    })?;
    Ok(format!("Sciencify {} is installed at {}", Wanted.version(), Target.display()))
}

pub fn removeSciencify() -> Result<String, String> {
    let Target = executable();
    if !Target.is_file() {
        return Ok("Sciencify was not installed by this installer".to_string());
    }
    fs::remove_file(&Target).map_err(|Problem| format!("removing {}: {Problem}", Target.display()))?;
    Ok(format!("removed {}", Target.display()))
}
