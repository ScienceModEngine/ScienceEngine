use std::cmp::Ordering;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::desktop;
use crate::release::{self, Asset, Release};

const Version: &str = env!("CARGO_PKG_VERSION");
const WindowsAsset: &str = "science-installer.exe";
const LinuxAsset: &str = "science-installer-linux";
const ShortcutScript: &str = "$w = New-Object -ComObject WScript.Shell
$places = @([Environment]::GetFolderPath('Programs'))
if ($env:SCIENCE_DESKTOP -eq '1') { $places += [Environment]::GetFolderPath('Desktop') }
foreach ($p in $places) {
  $link = Join-Path $p 'SCIENCE! Installer.lnk'
  if ($env:SCIENCE_REMOVE -eq '1') { Remove-Item -LiteralPath $link -ErrorAction SilentlyContinue; continue }
  $s = $w.CreateShortcut($link)
  $s.TargetPath = $env:SCIENCE_EXE
  $s.WorkingDirectory = Split-Path $env:SCIENCE_EXE
  $s.IconLocation = \"$($env:SCIENCE_EXE),0\"
  $s.Description = 'Install SCIENCE! and mods for Abiotic Factor'
  $s.Save()
}";

pub fn version() -> &'static str {
    Version
}

pub fn installedExe() -> PathBuf {
    if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Programs").join("SCIENCE Installer").join("science-installer.exe")
    } else {
        env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join(".local").join("share").join(desktop::Name).join(desktop::Name)
    }
}

pub fn isInstalled() -> bool {
    installedExe().is_file()
}

fn same(Left: &PathBuf, Right: &PathBuf) -> bool {
    match (fs::canonicalize(Left), fs::canonicalize(Right)) {
        (Ok(A), Ok(B)) => A == B,
        _ => false,
    }
}

pub fn runningInstalled() -> bool {
    env::current_exe().map(|Running| same(&Running, &installedExe())).unwrap_or(false)
}

#[cfg(windows)]
fn quiet(Command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    Command.creation_flags(0x08000000)
}

#[cfg(not(windows))]
fn quiet(Command: &mut Command) -> &mut Command {
    Command
}

fn windowsShortcuts(Exe: &PathBuf, Desktop: bool, Remove: bool) -> Result<(), String> {
    let Ran = quiet(
        Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", ShortcutScript])
            .env("SCIENCE_EXE", Exe)
            .env("SCIENCE_DESKTOP", if Desktop { "1" } else { "0" })
            .env("SCIENCE_REMOVE", if Remove { "1" } else { "0" }),
    )
    .output()
    .map_err(|Problem| format!("could not run PowerShell: {Problem}"))?;
    if Ran.status.success() { Ok(()) } else { Err(format!("making the shortcuts failed: {}", String::from_utf8_lossy(&Ran.stderr).trim())) }
}

fn makeRunnable(_File: &PathBuf) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(_File, fs::Permissions::from_mode(0o755));
    }
}

fn placeBytes(Target: &PathBuf, Bytes: &[u8]) -> Result<(), String> {
    if let Some(Folder) = Target.parent() {
        fs::create_dir_all(Folder).map_err(|Problem| format!("{}: {Problem}", Folder.display()))?;
    }
    let Staging = Target.with_extension("science-new");
    fs::write(&Staging, Bytes).map_err(|Problem| format!("{}: {Problem}", Staging.display()))?;
    makeRunnable(&Staging);
    if Target.exists() && env::current_exe().map(|Running| same(&Running, Target)).unwrap_or(false) {
        let Old = Target.with_extension("old");
        let _ = fs::remove_file(&Old);
        fs::rename(Target, &Old).map_err(|Problem| format!("moving the running installer aside: {Problem}"))?;
    }
    fs::rename(&Staging, Target).map_err(|Problem| {
        let _ = fs::remove_file(&Staging);
        format!("placing {}: {Problem}", Target.display())
    })
}

pub fn install(Desktop: bool) -> Result<String, String> {
    let Target = installedExe();
    if !runningInstalled() {
        let Bytes = fs::read(env::current_exe().map_err(|Problem| Problem.to_string())?).map_err(|Problem| format!("reading this installer: {Problem}"))?;
        placeBytes(&Target, &Bytes)?;
    }
    if cfg!(windows) {
        windowsShortcuts(&Target, Desktop, false)?;
        return Ok(format!("installed at {} and added to the Start menu{}", Target.display(), if Desktop { " and the desktop" } else { "" }));
    }
    desktop::writeMenu(&Target)?;
    if Desktop {
        desktop::writeDesktop(&Target)?;
    }
    Ok(format!("installed at {} and added to your app menu{}", Target.display(), if Desktop { " and the desktop" } else { "" }))
}

pub fn uninstall() -> Result<String, String> {
    let Target = installedExe();
    if cfg!(windows) {
        windowsShortcuts(&Target, true, true)?;
    } else {
        desktop::removeAll();
    }
    if runningInstalled() {
        let Old = Target.with_extension("old");
        let _ = fs::remove_file(&Old);
        let _ = fs::rename(&Target, &Old);
        return Ok("the shortcuts are removed; the installer's own file goes once you close it".to_string());
    }
    if Target.exists() {
        fs::remove_file(&Target).map_err(|Problem| format!("removing {}: {Problem}", Target.display()))?;
    }
    Ok("the installer app and its shortcuts are removed".to_string())
}

pub fn cleanup() {
    if let Ok(Running) = env::current_exe() {
        let _ = fs::remove_file(Running.with_extension("old"));
    }
}

fn assetFor(Wanted: &Release) -> Option<&Asset> {
    Wanted.asset(if cfg!(windows) { WindowsAsset } else { LinuxAsset })
}

pub fn newer(List: &[Release]) -> Option<Release> {
    let Newest = release::newest(List)?;
    (release::compare(Newest.version(), Version) == Ordering::Greater && assetFor(Newest).is_some()).then(|| Newest.clone())
}

pub fn update(Wanted: &Release, report: &dyn Fn(String)) -> Result<PathBuf, String> {
    let Found = assetFor(Wanted).ok_or_else(|| format!("release {} has no installer for this system", Wanted.Tag))?;
    report(format!("downloading the installer {} ({:.1} MB)", Wanted.Tag, Found.Size as f64 / 1_048_576.0));
    let Bytes = release::download(Found)?;
    let Target = if isInstalled() { installedExe() } else { env::current_exe().map_err(|Problem| Problem.to_string())? };
    placeBytes(&Target, &Bytes)?;
    Ok(Target)
}

pub fn relaunch(Exe: &PathBuf) -> bool {
    Command::new(Exe).spawn().is_ok()
}
