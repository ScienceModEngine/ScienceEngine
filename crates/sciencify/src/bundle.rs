use std::fs;
use std::path::{Path, PathBuf};

pub const AssetMagic: &[u8; 8] = b"SCIASSET";
pub const PackageMagic: &[u8; 8] = b"SCIMOD01";
pub const FormatVersion: u32 = 1;

pub struct Entry {
    pub Path: String,
    pub Hash: u64,
    pub Bytes: Vec<u8>,
}

pub fn hash(Bytes: &[u8]) -> u64 {
    let mut Value: u64 = 0xcbf2_9ce4_8422_2325;
    for Byte in Bytes {
        Value ^= *Byte as u64;
        Value = Value.wrapping_mul(0x0100_0000_01b3);
    }
    Value
}

fn collect(Root: &Path, Folder: &Path, Out: &mut Vec<PathBuf>) {
    let Ok(Entries) = fs::read_dir(Folder) else { return };
    for Item in Entries.flatten() {
        let Found = Item.path();
        if Found.is_dir() {
            collect(Root, &Found, Out);
        } else {
            Out.push(Found);
        }
    }
}

pub fn gather(Root: &Path) -> Result<Vec<Entry>, String> {
    let mut Files = Vec::new();
    if Root.is_dir() {
        collect(Root, Root, &mut Files);
    }
    Files.sort();
    Files
        .into_iter()
        .map(|File| {
            let Bytes = fs::read(&File).map_err(|Problem| format!("{}: {Problem}", File.display()))?;
            let Relative = File.strip_prefix(Root).unwrap_or(&File).to_string_lossy().replace('\\', "/");
            Ok(Entry { Path: Relative, Hash: hash(&Bytes), Bytes })
        })
        .collect()
}

pub fn write(Target: &Path, Magic: &[u8; 8], Entries: &[Entry]) -> Result<(), String> {
    let mut Header: Vec<u8> = Vec::new();
    Header.extend_from_slice(Magic);
    Header.extend_from_slice(&FormatVersion.to_le_bytes());
    Header.extend_from_slice(&(Entries.len() as u32).to_le_bytes());
    let IndexSize: usize = Entries.iter().map(|Item| 4 + Item.Path.len() + 8 + 8 + 8).sum();
    let mut Offset = (Header.len() + IndexSize) as u64;
    for Item in Entries {
        Header.extend_from_slice(&(Item.Path.len() as u32).to_le_bytes());
        Header.extend_from_slice(Item.Path.as_bytes());
        Header.extend_from_slice(&Item.Hash.to_le_bytes());
        Header.extend_from_slice(&Offset.to_le_bytes());
        Header.extend_from_slice(&(Item.Bytes.len() as u64).to_le_bytes());
        Offset += Item.Bytes.len() as u64;
    }
    for Item in Entries {
        Header.extend_from_slice(&Item.Bytes);
    }
    fs::write(Target, Header).map_err(|Problem| format!("{}: {Problem}", Target.display()))
}
