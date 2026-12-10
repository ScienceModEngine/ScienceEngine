use std::fs;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Manifest {
    pub Identity: String,
    pub Name: String,
    pub Version: String,
    pub Side: String,
    pub Crate: String,
    pub Assets: String,
    pub FontSizes: String,
}

pub const FileName: &str = "Science.toml";

fn unquote(Value: &str) -> String {
    Value.trim().trim_matches('"').to_string()
}

pub fn validIdentity(Identity: &str) -> bool {
    !Identity.is_empty()
        && Identity.len() <= 64
        && Identity.chars().all(|Letter| Letter.is_ascii_lowercase() || Letter.is_ascii_digit() || matches!(Letter, '.' | '_' | '-'))
}

pub fn read(Folder: &Path) -> Result<Manifest, String> {
    let PathFound = Folder.join(FileName);
    let Text = fs::read_to_string(&PathFound).map_err(|Problem| format!("{}: {Problem} (run sciencify new, or add a Science.toml)", PathFound.display()))?;
    let mut Found = Manifest { Identity: String::new(), Name: String::new(), Version: "0.1.0".into(), Side: "client".into(), Crate: String::new(), Assets: "assets".into(), FontSizes: String::new() };
    for Line in Text.lines().map(str::trim) {
        if Line.starts_with('#') || Line.starts_with('[') || Line.is_empty() {
            continue;
        }
        let Some((Key, Value)) = Line.split_once('=') else { continue };
        let Value = unquote(Value);
        match Key.trim() {
            "identity" => Found.Identity = Value,
            "name" => Found.Name = Value,
            "version" => Found.Version = Value,
            "side" => Found.Side = Value.to_ascii_lowercase(),
            "crate" => Found.Crate = Value,
            "assets" => Found.Assets = Value,
            "font_sizes" => Found.FontSizes = Value,
            _ => {}
        }
    }
    check(&Found)?;
    Ok(Found)
}

pub fn check(Found: &Manifest) -> Result<(), String> {
    if !validIdentity(&Found.Identity) {
        return Err(format!("identity \"{}\" is invalid: use 1-64 lowercase letters, digits, '.', '_' or '-' (for example author.modname)", Found.Identity));
    }
    if Found.Name.trim().is_empty() {
        return Err("name is empty".into());
    }
    if !matches!(Found.Side.as_str(), "client" | "server" | "both") {
        return Err(format!("side \"{}\" must be client, server or both", Found.Side));
    }
    if Found.Crate.trim().is_empty() {
        return Err("crate is empty".into());
    }
    Ok(())
}

pub fn render(Found: &Manifest) -> String {
    format!(
        "[mod]\nidentity = \"{}\"\nname = \"{}\"\nside = \"{}\"\ncrate = \"{}\"\nassets = \"{}\"\nfont_sizes = \"16, 24, 32, 48, 64\"\n",
        Found.Identity, Found.Name, Found.Side, Found.Crate, Found.Assets
    )
}
