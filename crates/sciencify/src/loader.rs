use std::fs;
use std::path::Path;

use serde_json::Value;
use sha2::{Digest, Sha256};

const Repository: &str = "ScienceModEngine/ScienceEngine";
const LoaderAsset: &str = "science-loader.dll";
const ManifestAsset: &str = "science-manifest.json";
const Mark: &[u8] = b"SCIENCE! v";
const Agent: &str = concat!("sciencify/", env!("CARGO_PKG_VERSION"));
const TextLimit: u64 = 16 * 1024 * 1024;
const FileLimit: u64 = 512 * 1024 * 1024;

fn fetch(Url: &str, Limit: u64) -> Result<Vec<u8>, String> {
    let mut Response = ureq::get(Url).header("User-Agent", Agent).header("Accept", "application/vnd.github+json").call().map_err(|Problem| match Problem {
        ureq::Error::StatusCode(404) => "GitHub has no SCIENCE! release yet".to_string(),
        ureq::Error::StatusCode(403) | ureq::Error::StatusCode(429) => "GitHub is limiting requests from this network; try again in a few minutes".to_string(),
        Other => format!("could not reach GitHub: {Other}"),
    })?;
    Response.body_mut().with_config().limit(Limit).read_to_vec().map_err(|Problem| format!("downloading {Url}: {Problem}"))
}

fn sha256(Bytes: &[u8]) -> String {
    Sha256::digest(Bytes).iter().map(|Byte| format!("{Byte:02x}")).collect()
}

fn asset<'a>(Release: &'a Value, Name: &str) -> Option<&'a Value> {
    Release.get("assets")?.as_array()?.iter().find(|Item| Item.get("name").and_then(Value::as_str).is_some_and(|Found| Found.eq_ignore_ascii_case(Name)))
}

fn download(Item: &Value) -> Result<Vec<u8>, String> {
    let Url = Item.get("browser_download_url").and_then(Value::as_str).ok_or("the release lists a file without a link")?;
    let Bytes = fetch(Url, FileLimit)?;
    let Size = Item.get("size").and_then(Value::as_u64).unwrap_or(0);
    if Size != 0 && Bytes.len() as u64 != Size {
        return Err(format!("{Url} arrived incomplete"));
    }
    if let Some(Expected) = Item.get("digest").and_then(Value::as_str).and_then(|Digest| Digest.strip_prefix("sha256:"))
        && !Expected.eq_ignore_ascii_case(&sha256(&Bytes))
    {
        return Err(format!("{Url} does not match its checksum; nothing was changed"));
    }
    Ok(Bytes)
}

pub fn isOurs(File: &Path) -> bool {
    fs::read(File).map(|Bytes| Bytes.windows(Mark.len()).any(|Window| Window == Mark)).unwrap_or(false)
}

pub fn proxyName(Server: bool) -> &'static str {
    if Server { "dsound.dll" } else { "dwmapi.dll" }
}

pub fn installedVersion(Dir: &Path) -> Option<String> {
    if !isOurs(&Dir.join(proxyName(false))) && !isOurs(&Dir.join(proxyName(true))) {
        return None;
    }
    let Text = fs::read_to_string(Dir.join("SCIENCE").join("Installed.txt")).unwrap_or_default();
    Some(Text.lines().find_map(|Line| Line.strip_prefix("version=")).map(|Found| Found.trim().to_string()).unwrap_or_else(|| "(unknown version)".to_string()))
}

fn destination(Release: &Value, Server: bool) -> Result<String, String> {
    let Default = proxyName(Server).to_string();
    let Some(Listing) = asset(Release, ManifestAsset) else { return Ok(Default) };
    let Parsed: Value = serde_json::from_slice(&download(Listing)?).map_err(|Problem| format!("{ManifestAsset}: {Problem}"))?;
    let Key = if Server { "server" } else { "game" };
    let Found = Parsed
        .get("files")
        .and_then(Value::as_array)
        .and_then(|List| List.iter().find(|Item| Item.get("asset").and_then(Value::as_str) == Some(LoaderAsset)))
        .and_then(|Item| Item.get(Key))
        .and_then(Value::as_str)
        .map(str::to_string);
    Ok(Found.filter(|Name| !Name.is_empty() && !Name.contains(['/', '\\']) && !Name.contains("..")).unwrap_or(Default))
}

pub fn setup(Dir: &Path, Server: bool, Force: bool) -> Result<String, String> {
    let Proxy = Dir.join(proxyName(Server));
    if Proxy.exists() && !isOurs(&Proxy) {
        return Err(format!("{} belongs to another program; SCIENCE! will not replace it", Proxy.display()));
    }
    let Release: Value = serde_json::from_slice(&fetch(&format!("https://api.github.com/repos/{Repository}/releases/latest"), TextLimit)?).map_err(|Problem| format!("GitHub sent something unexpected: {Problem}"))?;
    let Version = Release.get("tag_name").and_then(Value::as_str).unwrap_or("").trim_start_matches(['v', 'V']).to_string();
    if !Force && Proxy.exists() && installedVersion(Dir).as_deref() == Some(Version.as_str()) {
        return Ok(format!("SCIENCE! {Version} is installed and up to date"));
    }
    let Loader = asset(&Release, LoaderAsset).ok_or_else(|| format!("the newest release has no {LoaderAsset}"))?;
    let Name = destination(&Release, Server)?;
    println!("downloading SCIENCE! {Version}");
    let Bytes = download(Loader)?;
    if !Bytes.starts_with(b"MZ") || !Bytes.windows(Mark.len()).any(|Window| Window == Mark) {
        return Err(format!("{LoaderAsset} is not the SCIENCE! loader; nothing was changed"));
    }
    let Target = Dir.join(&Name);
    let Staging = Dir.join(format!("{Name}.science-new"));
    fs::write(&Staging, &Bytes).map_err(|Problem| format!("{}: {Problem}", Staging.display()))?;
    fs::rename(&Staging, &Target).map_err(|Problem| {
        let _ = fs::remove_file(&Staging);
        format!("replacing {} (close the game first): {Problem}", Target.display())
    })?;
    let Folder = Dir.join("SCIENCE");
    fs::create_dir_all(Folder.join("Mods")).map_err(|Problem| format!("{}: {Problem}", Folder.display()))?;
    fs::write(Folder.join("Installed.txt"), format!("# written by sciencify\nversion={Version}\nfile={Name}\n")).map_err(|Problem| format!("writing the install record: {Problem}"))?;
    Ok(format!("installed SCIENCE! {Version} as {}", Target.display()))
}

pub fn launchNote(Server: bool) -> Option<String> {
    if cfg!(windows) {
        return None;
    }
    let Override = if Server { "dsound" } else { "dwmapi" };
    Some(format!(
        "on Linux the {} needs the launch option WINEDLLOVERRIDES=\"{Override}=n,b\" %command% (the SCIENCE! installer can add it to Steam for you)",
        if Server { "server" } else { "game" }
    ))
}
