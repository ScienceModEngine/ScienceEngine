use std::env;
use std::fs;
use std::path::PathBuf;

const Name: &str = "science-installer";
const Icon: &[u8] = include_bytes!("../icon/science-icon-256.png");

fn escape(Text: &str) -> String {
    Text.replace('\\', "\\\\").replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$")
}

pub fn register() -> Option<String> {
    if cfg!(debug_assertions) || !cfg!(target_os = "linux") {
        return None;
    }
    let Data = env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| env::var_os("HOME").map(|Home| PathBuf::from(Home).join(".local").join("share")))?;
    let Exe = env::current_exe().ok()?;
    let IconFile = Data.join("icons").join("hicolor").join("256x256").join("apps").join(format!("{Name}.png"));
    let Entry = Data.join("applications").join(format!("{Name}.desktop"));
    let Text = format!(
        "[Desktop Entry]\nType=Application\nName=SCIENCE! Installer\nComment=Install SCIENCE! and mods for Abiotic Factor\nExec=\"{}\"\nIcon={Name}\nTerminal=false\nCategories=Game;Utility;\nStartupWMClass={Name}\n",
        escape(&Exe.to_string_lossy())
    );
    if fs::read_to_string(&Entry).ok().as_deref() == Some(Text.as_str()) && fs::read(&IconFile).ok().as_deref() == Some(Icon) {
        return None;
    }
    fs::create_dir_all(IconFile.parent()?).ok()?;
    fs::create_dir_all(Entry.parent()?).ok()?;
    fs::write(&IconFile, Icon).ok()?;
    fs::write(&Entry, Text).ok()?;
    Some(format!("added SCIENCE! Installer to your app menu ({})", Entry.display()))
}
