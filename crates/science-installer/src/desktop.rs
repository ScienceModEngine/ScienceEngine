use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const Name: &str = "science-installer";
const Icon: &[u8] = include_bytes!("../icon/science-icon-256.png");

fn escape(Text: &str) -> String {
    Text.replace('\\', "\\\\").replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$")
}

fn dataDir() -> Option<PathBuf> {
    env::var_os("XDG_DATA_HOME").filter(|Value| !Value.is_empty()).map(PathBuf::from).or_else(|| env::var_os("HOME").filter(|Value| !Value.is_empty()).map(|Home| PathBuf::from(Home).join(".local").join("share")))
}

fn entryText(Exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=SCIENCE! Installer\nComment=Install SCIENCE! and mods for Abiotic Factor\nExec=\"{}\"\nIcon={Name}\nTerminal=false\nCategories=Game;Utility;\nStartupWMClass={Name}\n",
        escape(&Exe.to_string_lossy())
    )
}

fn menuEntry() -> Option<PathBuf> {
    Some(dataDir()?.join("applications").join(format!("{Name}.desktop")))
}

fn iconFile() -> Option<PathBuf> {
    Some(dataDir()?.join("icons").join("hicolor").join("256x256").join("apps").join(format!("{Name}.png")))
}

pub fn desktopFolder() -> Option<PathBuf> {
    let Named = Command::new("xdg-user-dir").arg("DESKTOP").output().ok().filter(|Output| Output.status.success()).map(|Output| PathBuf::from(String::from_utf8_lossy(&Output.stdout).trim()));
    Named.filter(|Folder| Folder.is_dir()).or_else(|| env::var_os("HOME").map(|Home| PathBuf::from(Home).join("Desktop")).filter(|Folder| Folder.is_dir()))
}

pub fn writeMenu(Exe: &Path) -> Result<PathBuf, String> {
    let (Some(Entry), Some(IconPath)) = (menuEntry(), iconFile()) else { return Err("no home folder".to_string()) };
    for Folder in [Entry.parent(), IconPath.parent()].into_iter().flatten() {
        fs::create_dir_all(Folder).map_err(|Problem| format!("{}: {Problem}", Folder.display()))?;
    }
    fs::write(&IconPath, Icon).map_err(|Problem| format!("{}: {Problem}", IconPath.display()))?;
    fs::write(&Entry, entryText(Exe)).map_err(|Problem| format!("{}: {Problem}", Entry.display()))?;
    Ok(Entry)
}

pub fn writeDesktop(Exe: &Path) -> Result<PathBuf, String> {
    let Folder = desktopFolder().ok_or("no desktop folder was found")?;
    let File = Folder.join(format!("{Name}.desktop"));
    fs::write(&File, entryText(Exe)).map_err(|Problem| format!("{}: {Problem}", File.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&File, fs::Permissions::from_mode(0o755));
    }
    let _ = Command::new("gio").args(["set"]).arg(&File).args(["metadata::trusted", "true"]).output();
    Ok(File)
}

pub fn removeAll() {
    for File in [menuEntry(), desktopFolder().map(|Folder| Folder.join(format!("{Name}.desktop")))].into_iter().flatten() {
        let _ = fs::remove_file(File);
    }
}

pub fn register(Installed: Option<PathBuf>) -> Option<String> {
    if cfg!(debug_assertions) || !cfg!(target_os = "linux") {
        return None;
    }
    let Exe = Installed.or_else(|| env::current_exe().ok())?;
    let Entry = menuEntry()?;
    let Wanted = entryText(&Exe);
    if fs::read_to_string(&Entry).ok().as_deref() == Some(Wanted.as_str()) && iconFile().and_then(|IconPath| fs::read(IconPath).ok()).as_deref() == Some(Icon) {
        return None;
    }
    writeMenu(&Exe).ok().map(|Entry| format!("added SCIENCE! Installer to your app menu ({})", Entry.display()))
}
