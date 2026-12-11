use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::release::safePath;

const PackageMagic: &[u8; 8] = b"SCIMOD01";
const PackageFormat: u32 = 1;
const ManifestName: &str = "Science.toml";
const OrderName: &str = "LoadOrder.ini";
const OrderHeader: &str = "; SCIENCE! mod load order.
; Mods start from top to bottom. A mod always starts after the mods it depends on.
; Set a mod to off to keep it installed without loading it.
; New mods are added at the end when the game starts.
[LoadOrder]
";
const ArchiveLimit: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct About {
    pub Identity: String,
    pub Name: Option<String>,
    pub Version: Option<String>,
    pub Side: Option<String>,
    pub Crate: Option<String>,
    pub Depends: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Installed {
    pub Entry: String,
    pub About: Option<About>,
    pub Enabled: bool,
}

#[derive(Clone, Debug)]
pub struct Package {
    pub About: About,
    pub Target: String,
    pub Files: Vec<(String, Vec<u8>)>,
}

#[derive(Clone, Debug)]
pub struct Missing {
    pub Mod: String,
    pub Needs: String,
}

impl About {
    pub fn title(&self) -> String {
        self.Name.clone().filter(|Name| !Name.is_empty()).unwrap_or_else(|| self.Identity.clone())
    }

    pub fn forServer(&self) -> bool {
        !self.Side.as_deref().is_some_and(|Side| Side.eq_ignore_ascii_case("client"))
    }
}

impl Installed {
    pub fn title(&self) -> String {
        self.About.as_ref().map(About::title).unwrap_or_else(|| self.Entry.clone())
    }
}

pub fn modsFolder(Dir: &Path) -> PathBuf {
    Dir.join("SCIENCE").join("Mods")
}

fn orderPath(Dir: &Path) -> PathBuf {
    Dir.join("SCIENCE").join(OrderName)
}

fn listOf(Value: &str) -> Vec<String> {
    Value.trim().trim_start_matches('[').trim_end_matches(']').split(',').map(|Item| Item.trim().trim_matches('"').to_string()).filter(|Item| !Item.is_empty()).collect()
}

pub fn readAbout(Text: &str) -> Option<About> {
    let mut Found = About::default();
    for Line in Text.lines() {
        let Line = Line.trim();
        if Line.starts_with('#') {
            continue;
        }
        let Some((Key, Value)) = Line.split_once('=') else { continue };
        let Single = Value.trim().trim_matches('"').to_string();
        match Key.trim() {
            "identity" => Found.Identity = Single,
            "name" => Found.Name = Some(Single),
            "version" => Found.Version = Some(Single),
            "side" => Found.Side = Some(Single.to_ascii_lowercase()),
            "crate" => Found.Crate = Some(Single),
            "depends" => Found.Depends = listOf(Value),
            _ => {}
        }
    }
    (!Found.Identity.is_empty()).then_some(Found)
}

pub fn dependencyIdentity(Spec: &str) -> String {
    Spec.split(|Letter: char| Letter.is_whitespace() || matches!(Letter, '>' | '<' | '=' | '@' | '^' | '~')).next().unwrap_or("").to_string()
}

fn orderStates(Dir: &Path) -> Vec<(String, bool)> {
    fs::read_to_string(orderPath(Dir))
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|Line| !Line.is_empty() && !Line.starts_with(';') && !Line.starts_with('['))
        .map(|Line| match Line.split_once('=') {
            Some((Identity, State)) => (Identity.trim().to_string(), !State.trim().eq_ignore_ascii_case("off")),
            None => (Line.to_string(), true),
        })
        .collect()
}

pub fn list(Dir: &Path) -> Vec<Installed> {
    let States = orderStates(Dir);
    let Ok(Entries) = fs::read_dir(modsFolder(Dir)) else { return Vec::new() };
    let mut Found = Vec::new();
    for Item in Entries.flatten() {
        let ItemPath = Item.path();
        let Entry = Item.file_name().to_string_lossy().to_string();
        if Entry.ends_with(".science-new") {
            continue;
        }
        let About = if ItemPath.is_dir() {
            if !ItemPath.join(format!("{Entry}.dll")).is_file() {
                continue;
            }
            readAbout(&fs::read_to_string(ItemPath.join(ManifestName)).unwrap_or_default())
        } else if Entry.to_ascii_lowercase().ends_with(".dll") {
            None
        } else {
            continue;
        };
        let Enabled = About.as_ref().and_then(|Known| States.iter().find(|(Name, _)| *Name == Known.Identity).map(|(_, On)| *On)).unwrap_or(true);
        Found.push(Installed { Entry, About, Enabled });
    }
    Found.sort_by_key(|Item| Item.title().to_ascii_lowercase());
    Found
}

fn isEntry(Line: &str) -> bool {
    let Trimmed = Line.trim();
    !Trimmed.is_empty() && !Trimmed.starts_with(';') && !Trimmed.starts_with('[')
}

fn entryKey(Line: &str) -> String {
    Line.split('=').next().unwrap_or("").trim().to_string()
}

pub fn ordered(Dir: &Path) -> Vec<Installed> {
    let Order: Vec<String> = orderStates(Dir).into_iter().map(|(Identity, _)| Identity).collect();
    let mut Found = list(Dir);
    Found.sort_by_key(|Item| {
        let Position = Item.About.as_ref().and_then(|About| Order.iter().position(|Known| *Known == About.Identity)).unwrap_or(usize::MAX);
        (Position, Item.title().to_ascii_lowercase())
    });
    Found
}

pub fn moveMod(Dir: &Path, Identity: &str, Up: bool) -> Result<(), String> {
    let Installed: Vec<String> = ordered(Dir).into_iter().filter_map(|Item| Item.About.map(|About| About.Identity)).collect();
    let Existing = fs::read_to_string(orderPath(Dir)).unwrap_or_else(|_| OrderHeader.to_string());
    let mut Lines: Vec<String> = Existing.lines().map(str::to_string).collect();
    for Known in &Installed {
        if !Lines.iter().any(|Line| isEntry(Line) && entryKey(Line) == *Known) {
            Lines.push(format!("{Known}=on"));
        }
    }
    let Visible: Vec<usize> = (0..Lines.len()).filter(|Index| isEntry(&Lines[*Index]) && Installed.contains(&entryKey(&Lines[*Index]))).collect();
    let Position = Visible.iter().position(|Index| entryKey(&Lines[*Index]) == Identity).ok_or_else(|| format!("{Identity} is not in the load order"))?;
    let Other = if Up { Position.checked_sub(1) } else { Some(Position + 1).filter(|Next| *Next < Visible.len()) };
    let Some(Other) = Other else { return Ok(()) };
    Lines.swap(Visible[Position], Visible[Other]);
    fs::create_dir_all(Dir.join("SCIENCE")).map_err(|Problem| Problem.to_string())?;
    fs::write(orderPath(Dir), Lines.join("\n") + "\n").map_err(|Problem| format!("writing {OrderName}: {Problem}"))
}

pub fn setEnabled(Dir: &Path, Identity: &str, On: bool) -> Result<(), String> {
    let Existing = fs::read_to_string(orderPath(Dir)).unwrap_or_else(|_| OrderHeader.to_string());
    let Wanted = format!("{Identity}={}", if On { "on" } else { "off" });
    let mut Replaced = false;
    let mut Lines: Vec<String> = Existing
        .lines()
        .map(|Line| {
            let Key = Line.split('=').next().unwrap_or("").trim();
            if !Line.trim_start().starts_with(';') && Key == Identity {
                Replaced = true;
                Wanted.clone()
            } else {
                Line.to_string()
            }
        })
        .collect();
    if !Replaced {
        Lines.push(Wanted);
    }
    fs::create_dir_all(Dir.join("SCIENCE")).map_err(|Problem| Problem.to_string())?;
    fs::write(orderPath(Dir), Lines.join("\n") + "\n").map_err(|Problem| format!("writing {OrderName}: {Problem}"))
}

pub fn remove(Dir: &Path, Entry: &str) -> Result<String, String> {
    if !safePath(Entry) || Entry.contains(['/', '\\']) {
        return Err(format!("{Entry} is not a mod name"));
    }
    let Target = modsFolder(Dir).join(Entry);
    let Removed = if Target.is_dir() { fs::remove_dir_all(&Target) } else { fs::remove_file(&Target) };
    Removed.map_err(|Problem| format!("removing {Entry} (close the game first): {Problem}"))?;
    Ok(format!("removed {Entry}"))
}

fn fnv(Bytes: &[u8]) -> u64 {
    let mut Value: u64 = 0xcbf2_9ce4_8422_2325;
    for Byte in Bytes {
        Value ^= *Byte as u64;
        Value = Value.wrapping_mul(0x0100_0000_01b3);
    }
    Value
}

fn take<const N: usize>(Bytes: &[u8], At: usize) -> Result<[u8; N], String> {
    Bytes.get(At..At + N).and_then(|Slice| Slice.try_into().ok()).ok_or_else(|| "the file is cut short".to_string())
}

fn u16At(Bytes: &[u8], At: usize) -> Result<usize, String> {
    Ok(u16::from_le_bytes(take::<2>(Bytes, At)?) as usize)
}

fn u32At(Bytes: &[u8], At: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(take::<4>(Bytes, At)?))
}

fn u64At(Bytes: &[u8], At: usize) -> Result<u64, String> {
    Ok(u64::from_le_bytes(take::<8>(Bytes, At)?))
}

fn unpack(Bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if Bytes.len() < 16 || &Bytes[..8] != PackageMagic {
        return Err("this is not a .scimod package".to_string());
    }
    let Format = u32At(Bytes, 8)?;
    if Format > PackageFormat {
        return Err(format!("this package uses format {Format}; get a newer installer"));
    }
    let Count = u32At(Bytes, 12)? as usize;
    let mut At = 16;
    let mut Files = Vec::new();
    for _ in 0..Count {
        let Length = u32At(Bytes, At)? as usize;
        At += 4;
        let Name = String::from_utf8(Bytes.get(At..At + Length).ok_or("the package is cut short")?.to_vec()).map_err(|_| "a file name in the package is not text")?;
        At += Length;
        let (Hash, Offset, Size) = (u64At(Bytes, At)?, u64At(Bytes, At + 8)? as usize, u64At(Bytes, At + 16)? as usize);
        At += 24;
        let Data = Bytes.get(Offset..Offset.saturating_add(Size)).ok_or("the package is cut short")?.to_vec();
        if !safePath(&Name) {
            return Err(format!("the package holds an unsafe path: {Name}"));
        }
        if fnv(&Data) != Hash {
            return Err(format!("{Name} in the package is damaged"));
        }
        Files.push((Name, Data));
    }
    Ok(Files)
}

fn unzip(Bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let Search = Bytes.len().saturating_sub(65_557);
    let End = (Search..Bytes.len().saturating_sub(21)).rev().find(|At| Bytes[*At..].starts_with(&[0x50, 0x4b, 0x05, 0x06])).ok_or("this is not a zip file")?;
    let Count = u16At(Bytes, End + 10)?;
    let mut At = u32At(Bytes, End + 16)? as usize;
    let mut Files = Vec::new();
    for _ in 0..Count {
        if u32At(Bytes, At)? != 0x0201_4b50 {
            return Err("the zip file's directory is damaged".to_string());
        }
        let (Flags, Method) = (u16At(Bytes, At + 8)?, u16At(Bytes, At + 10)?);
        let (Packed, Size) = (u32At(Bytes, At + 20)?, u32At(Bytes, At + 24)?);
        let (NameLength, ExtraLength, CommentLength) = (u16At(Bytes, At + 28)?, u16At(Bytes, At + 30)?, u16At(Bytes, At + 32)?);
        let Local = u32At(Bytes, At + 42)? as usize;
        let Name = String::from_utf8_lossy(Bytes.get(At + 46..At + 46 + NameLength).ok_or("the zip file is cut short")?).replace('\\', "/");
        At += 46 + NameLength + ExtraLength + CommentLength;
        if Name.ends_with('/') {
            continue;
        }
        if Packed == u32::MAX || Size == u32::MAX {
            return Err("zip files over 4 GB are not supported".to_string());
        }
        if Flags & 1 != 0 {
            return Err(format!("{Name} in the zip file is encrypted"));
        }
        if !safePath(&Name) {
            return Err(format!("the zip file holds an unsafe path: {Name}"));
        }
        let Start = Local + 30 + u16At(Bytes, Local + 26)? + u16At(Bytes, Local + 28)?;
        let Raw = Bytes.get(Start..Start + Packed as usize).ok_or("the zip file is cut short")?;
        let Data = match Method {
            0 => Raw.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(Raw, Size as usize).map_err(|_| format!("{Name} in the zip file is damaged"))?,
            Other => return Err(format!("{Name} uses zip method {Other}; repack it with normal (deflate) compression")),
        };
        Files.push((Name, Data));
    }
    Ok(Files)
}

fn gather(Root: &Path, Folder: &Path, Out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    for Item in fs::read_dir(Folder).map_err(|Problem| format!("{}: {Problem}", Folder.display()))?.flatten() {
        let ItemPath = Item.path();
        if ItemPath.is_dir() {
            gather(Root, &ItemPath, Out)?;
        } else {
            let Relative = ItemPath.strip_prefix(Root).unwrap_or(&ItemPath).to_string_lossy().replace('\\', "/");
            Out.push((Relative, fs::read(&ItemPath).map_err(|Problem| format!("{}: {Problem}", ItemPath.display()))?));
        }
    }
    Ok(())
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

fn extractWithTool(Archive: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let Scratch = std::env::temp_dir().join(format!("science-installer-{}", std::process::id()));
    let _ = fs::remove_dir_all(&Scratch);
    fs::create_dir_all(&Scratch).map_err(|Problem| Problem.to_string())?;
    let Into = Scratch.to_string_lossy().to_string();
    let From = Archive.to_string_lossy().to_string();
    let Tools: Vec<(&str, Vec<String>)> = vec![
        ("tar", vec!["-xf".into(), From.clone(), "-C".into(), Into.clone()]),
        ("bsdtar", vec!["-xf".into(), From.clone(), "-C".into(), Into.clone()]),
        ("unrar", vec!["x".into(), "-o+".into(), "-inul".into(), From.clone(), format!("{Into}/")]),
        ("7z", vec!["x".into(), "-y".into(), format!("-o{Into}"), From.clone()]),
        ("7za", vec!["x".into(), "-y".into(), format!("-o{Into}"), From.clone()]),
    ];
    let mut Worked = false;
    for (Tool, Arguments) in Tools {
        let Ran = quiet(Command::new(Tool).args(&Arguments)).output();
        if Ran.as_ref().is_ok_and(|Output| Output.status.success()) && fs::read_dir(&Scratch).map(|mut Entries| Entries.next().is_some()).unwrap_or(false) {
            Worked = true;
            break;
        }
        let _ = fs::remove_dir_all(&Scratch);
        let _ = fs::create_dir_all(&Scratch);
    }
    let mut Files = Vec::new();
    let Read = if Worked { gather(&Scratch, &Scratch, &mut Files) } else { Err(String::new()) };
    let _ = fs::remove_dir_all(&Scratch);
    match Read {
        Ok(()) => Ok(Files),
        Err(Problem) if Worked => Err(Problem),
        Err(_) => Err(format!("{} could not be opened: install 7-Zip or unrar, or unpack it yourself and add the folder", Archive.display())),
    }
}

fn packagesIn(Files: Vec<(String, Vec<u8>)>, Problems: &mut Vec<String>) -> Vec<Package> {
    let mut Found = Vec::new();
    let mut Roots: Vec<String> = Files.iter().filter(|(Name, _)| Name == ManifestName || Name.ends_with(&format!("/{ManifestName}"))).map(|(Name, _)| Name[..Name.len() - ManifestName.len()].to_string()).collect();
    Roots.sort_by_key(|Root| Root.len());
    let mut Taken: Vec<String> = Vec::new();
    for Root in Roots {
        if Taken.iter().any(|Known| Root.starts_with(Known.as_str())) {
            continue;
        }
        let Inside: Vec<(String, Vec<u8>)> = Files.iter().filter(|(Name, _)| Name.starts_with(&Root)).map(|(Name, Bytes)| (Name[Root.len()..].to_string(), Bytes.clone())).collect();
        match packageOf(Inside, &Root) {
            Ok(Made) => {
                Taken.push(Root);
                Found.push(Made);
            }
            Err(Problem) => Problems.push(Problem),
        }
    }
    for (Name, Bytes) in &Files {
        if Name.to_ascii_lowercase().ends_with(".scimod") && !Taken.iter().any(|Known| Name.starts_with(Known.as_str())) {
            match unpack(Bytes).and_then(|Inner| packageOf(Inner, Name)) {
                Ok(Made) => Found.push(Made),
                Err(Problem) => Problems.push(format!("{Name}: {Problem}")),
            }
        }
    }
    Found
}

fn packageOf(Files: Vec<(String, Vec<u8>)>, Label: &str) -> Result<Package, String> {
    let Label = if Label.is_empty() { "the mod" } else { Label.trim_end_matches('/') };
    let Manifest = Files.iter().find(|(Name, _)| Name == ManifestName).ok_or_else(|| format!("{Label} has no {ManifestName}; every mod needs one (sciencify package makes it)"))?;
    let About = readAbout(&String::from_utf8_lossy(&Manifest.1)).ok_or_else(|| format!("{Label}: {ManifestName} has no identity"))?;
    let Library = Files.iter().map(|(Name, _)| Name).find(|Name| !Name.contains('/') && Name.to_ascii_lowercase().ends_with(".dll")).cloned();
    let Target = About.Crate.clone().or_else(|| Library.as_ref().map(|Name| Name[..Name.len() - 4].to_string())).ok_or_else(|| format!("{Label} has no mod DLL"))?;
    if !Files.iter().any(|(Name, _)| Name.eq_ignore_ascii_case(&format!("{Target}.dll"))) {
        return Err(format!("{Label} has no {Target}.dll"));
    }
    if !safePath(&Target) || Target.contains(['/', '\\']) {
        return Err(format!("{Label}: {Target} is not a usable mod name"));
    }
    Ok(Package { About, Target, Files })
}

pub fn open(Source: &Path) -> Result<(Vec<Package>, Vec<String>), String> {
    let Lower = Source.to_string_lossy().to_ascii_lowercase();
    let Files = if Source.is_dir() {
        let mut Found = Vec::new();
        gather(Source, Source, &mut Found)?;
        Found
    } else {
        let Size = fs::metadata(Source).map_err(|Problem| format!("{}: {Problem}", Source.display()))?.len();
        if Size > ArchiveLimit {
            return Err(format!("{} is too large", Source.display()));
        }
        if Lower.ends_with(".dll") {
            return Err(format!("{} is a bare DLL: mods are installed with their Science.toml (a .scimod package, a zip, or the folder sciencify makes)", Source.display()));
        }
        if Lower.ends_with(".scimod") {
            let Name = Source.file_name().map(|Found| Found.to_string_lossy().to_string()).unwrap_or_default();
            let Inner = unpack(&fs::read(Source).map_err(|Problem| format!("{}: {Problem}", Source.display()))?)?;
            return packageOf(Inner, &Name).map(|Made| (vec![Made], Vec::new()));
        }
        if Lower.ends_with(".zip") {
            unzip(&fs::read(Source).map_err(|Problem| format!("{}: {Problem}", Source.display()))?)?
        } else if Lower.ends_with(".rar") || Lower.ends_with(".7z") || Lower.ends_with(".tar") || Lower.ends_with(".gz") || Lower.ends_with(".xz") {
            extractWithTool(Source)?
        } else {
            return Err(format!("{} is not a mod: use a .scimod, .zip, .rar or .7z file, or a mod folder", Source.display()));
        }
    };
    let mut Problems = Vec::new();
    let Found = packagesIn(Files, &mut Problems);
    if Found.is_empty() {
        return Err(Problems.first().cloned().unwrap_or_else(|| format!("no mod (a folder with {ManifestName} and its DLL) in {}", Source.display())));
    }
    Ok((Found, Problems))
}

pub fn missing(Dir: &Path, Incoming: &[Package]) -> Vec<Missing> {
    let mut Known: Vec<String> = list(Dir).into_iter().filter_map(|Item| Item.About.map(|About| About.Identity)).collect();
    Known.extend(Incoming.iter().map(|Item| Item.About.Identity.clone()));
    let mut Found = Vec::new();
    for Item in Incoming {
        for Spec in &Item.About.Depends {
            if !Known.iter().any(|Identity| Identity.eq_ignore_ascii_case(&dependencyIdentity(Spec))) {
                Found.push(Missing { Mod: Item.About.title(), Needs: Spec.clone() });
            }
        }
    }
    Found
}

pub fn unmet(Dir: &Path) -> Vec<Missing> {
    let Installed = list(Dir);
    let Known: Vec<String> = Installed.iter().filter_map(|Item| Item.About.as_ref().map(|About| About.Identity.clone())).collect();
    let mut Found = Vec::new();
    for Item in &Installed {
        let Some(About) = &Item.About else { continue };
        for Spec in &About.Depends {
            if !Known.iter().any(|Identity| Identity.eq_ignore_ascii_case(&dependencyIdentity(Spec))) {
                Found.push(Missing { Mod: About.title(), Needs: Spec.clone() });
            }
        }
    }
    Found
}

pub fn install(Dir: &Path, Found: &Package) -> Result<String, String> {
    let Folder = modsFolder(Dir);
    fs::create_dir_all(&Folder).map_err(|Problem| format!("{}: {Problem}", Folder.display()))?;
    let Staging = Folder.join(format!("{}.science-new", Found.Target));
    let _ = fs::remove_dir_all(&Staging);
    for (Name, Bytes) in &Found.Files {
        let Destination = Staging.join(Name);
        if let Some(Parent) = Destination.parent() {
            fs::create_dir_all(Parent).map_err(|Problem| format!("{}: {Problem}", Parent.display()))?;
        }
        fs::write(&Destination, Bytes).map_err(|Problem| format!("{}: {Problem}", Destination.display()))?;
    }
    let Final = Folder.join(&Found.Target);
    if Final.exists() {
        let Cleared = if Final.is_dir() { fs::remove_dir_all(&Final) } else { fs::remove_file(&Final) };
        if let Err(Problem) = Cleared {
            let _ = fs::remove_dir_all(&Staging);
            return Err(format!("replacing {} (close the game first): {Problem}", Found.Target));
        }
    }
    let Bare = Folder.join(format!("{}.dll", Found.Target));
    if Bare.is_file() {
        let _ = fs::remove_file(&Bare);
    }
    fs::rename(&Staging, &Final).map_err(|Problem| format!("placing {}: {Problem}", Found.Target))?;
    Ok(format!("installed {} {}", Found.About.title(), Found.About.Version.clone().unwrap_or_default()).trim_end().to_string())
}
