use std::cmp::Ordering;
use std::path::{Component, Path};

use serde_json::Value;
use sha2::{Digest, Sha256};

pub const Repository: &str = "ScienceModEngine/ScienceEngine";
pub const ManifestAsset: &str = "science-manifest.json";
pub const LoaderAsset: &str = "science-loader.dll";
const ManifestFormat: u64 = 1;
const Agent: &str = concat!("science-installer/", env!("CARGO_PKG_VERSION"));
const TextLimit: u64 = 16 * 1024 * 1024;
const DownloadLimit: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Asset {
    pub Name: String,
    pub Url: String,
    pub Size: u64,
    pub Digest: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub Tag: String,
    pub Page: String,
    pub Published: String,
    pub Prerelease: bool,
    pub Assets: Vec<Asset>,
}

#[derive(Clone, Debug)]
pub struct Placement {
    pub Asset: String,
    pub Game: Option<String>,
    pub Server: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ToolFile {
    pub Name: String,
    pub Asset: String,
    pub Platform: String,
    pub File: String,
}

#[derive(Clone, Debug, Default)]
pub struct Manifest {
    pub Files: Vec<Placement>,
    pub Tools: Vec<ToolFile>,
}

pub fn platform() -> &'static str {
    if cfg!(windows) { "windows" } else { "linux" }
}

fn explain(Problem: ureq::Error) -> String {
    match Problem {
        ureq::Error::StatusCode(404) => "GitHub has no release there yet".to_string(),
        ureq::Error::StatusCode(403) | ureq::Error::StatusCode(429) => "GitHub is limiting requests from this network; try again in a few minutes".to_string(),
        ureq::Error::StatusCode(Code) => format!("GitHub answered with status {Code}"),
        Other => format!("could not reach GitHub: {Other}"),
    }
}

fn fetch(Url: &str, Limit: u64) -> Result<Vec<u8>, String> {
    let mut Response = ureq::get(Url).header("User-Agent", Agent).header("Accept", "application/vnd.github+json").call().map_err(explain)?;
    Response.body_mut().with_config().limit(Limit).read_to_vec().map_err(explain)
}

fn text(Item: &Value, Key: &str) -> String {
    Item.get(Key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn assetOf(Item: &Value) -> Asset {
    Asset {
        Name: text(Item, "name"),
        Url: text(Item, "browser_download_url"),
        Size: Item.get("size").and_then(Value::as_u64).unwrap_or(0),
        Digest: Item.get("digest").and_then(Value::as_str).map(str::to_string),
    }
}

fn releaseOf(Item: &Value) -> Release {
    Release {
        Tag: text(Item, "tag_name"),
        Page: text(Item, "html_url"),
        Published: text(Item, "published_at").chars().take(10).collect(),
        Prerelease: Item.get("prerelease").and_then(Value::as_bool).unwrap_or(false),
        Assets: Item.get("assets").and_then(Value::as_array).map(|List| List.iter().map(assetOf).collect()).unwrap_or_default(),
    }
}

pub fn list() -> Result<Vec<Release>, String> {
    let Bytes = fetch(&format!("https://api.github.com/repos/{Repository}/releases?per_page=30"), TextLimit)?;
    let Parsed: Value = serde_json::from_slice(&Bytes).map_err(|Problem| format!("GitHub sent something unexpected: {Problem}"))?;
    let Releases: Vec<Release> = Parsed
        .as_array()
        .map(|List| List.iter().filter(|Item| !Item.get("draft").and_then(Value::as_bool).unwrap_or(false)).map(releaseOf).collect())
        .unwrap_or_default();
    let mut Usable: Vec<Release> = Releases.into_iter().filter(|Found| Found.asset(ManifestAsset).is_some() || Found.asset(LoaderAsset).is_some()).collect();
    Usable.sort_by(|Left, Right| compare(Right.version(), Left.version()));
    if Usable.is_empty() {
        return Err("there is no SCIENCE! release on GitHub yet".to_string());
    }
    Ok(Usable)
}

pub fn newest(List: &[Release]) -> Option<&Release> {
    List.iter().find(|Found| !Found.Prerelease).or_else(|| List.first())
}

pub fn sha256(Bytes: &[u8]) -> String {
    Sha256::digest(Bytes).iter().map(|Byte| format!("{Byte:02x}")).collect()
}

pub fn download(Found: &Asset) -> Result<Vec<u8>, String> {
    let Bytes = fetch(&Found.Url, DownloadLimit)?;
    if Found.Size != 0 && Bytes.len() as u64 != Found.Size {
        return Err(format!("{} arrived incomplete ({} of {} bytes)", Found.Name, Bytes.len(), Found.Size));
    }
    if let Some(Expected) = Found.Digest.as_deref().and_then(|Digest| Digest.strip_prefix("sha256:"))
        && !Expected.eq_ignore_ascii_case(&sha256(&Bytes))
    {
        return Err(format!("{} does not match its checksum; nothing was changed", Found.Name));
    }
    Ok(Bytes)
}

pub fn safePath(Relative: &str) -> bool {
    let Candidate = Path::new(Relative);
    !Relative.is_empty() && Candidate.components().all(|Part| matches!(Part, Component::Normal(_)))
}

fn toolOf(Item: &Value) -> Option<ToolFile> {
    let Field = |Key: &str| Item.get(Key).and_then(Value::as_str).map(str::to_string);
    let File = Field("file").filter(|Name| safePath(Name) && !Name.contains(['/', '\\']))?;
    Some(ToolFile { Name: Field("name")?, Asset: Field("asset")?, Platform: Field("platform")?, File })
}

fn placementOf(Item: &Value) -> Option<Placement> {
    let Destination = |Key: &str| Item.get(Key).and_then(Value::as_str).map(str::to_string).filter(|Path| safePath(Path));
    Some(Placement { Asset: Item.get("asset")?.as_str()?.to_string(), Game: Destination("game"), Server: Destination("server") })
}

impl Release {
    pub fn version(&self) -> &str {
        self.Tag.trim_start_matches(['v', 'V'])
    }

    pub fn asset(&self, Name: &str) -> Option<&Asset> {
        self.Assets.iter().find(|Found| Found.Name.eq_ignore_ascii_case(Name))
    }

    pub fn manifest(&self) -> Result<Manifest, String> {
        let Some(Listing) = self.asset(ManifestAsset) else {
            return Ok(Manifest {
                Files: vec![Placement { Asset: LoaderAsset.to_string(), Game: Some("dwmapi.dll".to_string()), Server: Some("dsound.dll".to_string()) }],
                Tools: vec![
                    ToolFile { Name: "sciencify".into(), Asset: "sciencify-windows.exe".into(), Platform: "windows".into(), File: "sciencify.exe".into() },
                    ToolFile { Name: "sciencify".into(), Asset: "sciencify-linux".into(), Platform: "linux".into(), File: "sciencify".into() },
                ],
            });
        };
        let Parsed: Value = serde_json::from_slice(&download(Listing)?).map_err(|Problem| format!("{ManifestAsset} is not readable: {Problem}"))?;
        let Format = Parsed.get("format").and_then(Value::as_u64).unwrap_or(1);
        if Format > ManifestFormat {
            return Err(format!("release {} needs a newer installer; download it from {}", self.Tag, self.Page));
        }
        let Files: Vec<Placement> = Parsed.get("files").and_then(Value::as_array).map(|List| List.iter().filter_map(placementOf).collect()).unwrap_or_default();
        let Tools: Vec<ToolFile> = Parsed.get("tools").and_then(Value::as_array).map(|List| List.iter().filter_map(toolOf).collect()).unwrap_or_default();
        if Files.is_empty() {
            return Err(format!("{ManifestAsset} of {} lists no files", self.Tag));
        }
        Ok(Manifest { Files, Tools })
    }

    pub fn tool(&self, Name: &str) -> Result<(Asset, String), String> {
        let Listed = self.manifest()?;
        let Wanted = Listed.Tools.iter().find(|Item| Item.Name.eq_ignore_ascii_case(Name) && Item.Platform == platform()).ok_or_else(|| format!("release {} has no {Name} for {}", self.Tag, platform()))?;
        let Found = self.asset(&Wanted.Asset).ok_or_else(|| format!("release {} is missing {}", self.Tag, Wanted.Asset))?;
        Ok((Found.clone(), Wanted.File.clone()))
    }
}

pub fn compare(Left: &str, Right: &str) -> Ordering {
    let parts = |Text: &str| -> Vec<u64> { Text.trim_start_matches(['v', 'V']).split(['.', '-', '+']).map(|Part| Part.parse::<u64>().unwrap_or(0)).collect() };
    let (A, B) = (parts(Left), parts(Right));
    for Index in 0..A.len().max(B.len()) {
        let Order = A.get(Index).copied().unwrap_or(0).cmp(&B.get(Index).copied().unwrap_or(0));
        if Order != Ordering::Equal {
            return Order;
        }
    }
    Ordering::Equal
}
