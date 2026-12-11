use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, RwLock};

pub struct Bundle {
    Data: Vec<u8>,
    Index: HashMap<String, (usize, usize)>,
}

static Bundles: RwLock<Vec<(String, Arc<Bundle>)>> = RwLock::new(Vec::new());

fn readU32(Data: &[u8], At: usize) -> Option<u32> {
    Data.get(At..At + 4).map(|Bytes| u32::from_le_bytes(Bytes.try_into().unwrap_or([0; 4])))
}

fn readU64(Data: &[u8], At: usize) -> Option<u64> {
    Data.get(At..At + 8).map(|Bytes| u64::from_le_bytes(Bytes.try_into().unwrap_or([0; 8])))
}

pub fn parse(Data: Vec<u8>) -> Result<Bundle, String> {
    if Data.get(0..8) != Some(b"SCIASSET".as_slice()) {
        return Err("not a .sciasset bundle".into());
    }
    let Count = readU32(&Data, 12).ok_or("truncated bundle")? as usize;
    let mut At = 16usize;
    let mut Index = HashMap::new();
    for _ in 0..Count {
        let Length = readU32(&Data, At).ok_or("truncated index")? as usize;
        At += 4;
        let Name = String::from_utf8_lossy(Data.get(At..At + Length).ok_or("truncated name")?).into_owned();
        At += Length + 8;
        let Offset = readU64(&Data, At).ok_or("truncated offset")? as usize;
        let Size = readU64(&Data, At + 8).ok_or("truncated size")? as usize;
        At += 16;
        if Offset + Size > Data.len() {
            return Err(format!("{Name} points past the end of the bundle"));
        }
        Index.insert(Name.to_ascii_lowercase(), (Offset, Size));
    }
    Ok(Bundle { Data, Index })
}

pub fn register(Owner: &str, File: &Path) -> Result<usize, String> {
    let Data = std::fs::read(File).map_err(|Problem| format!("{}: {Problem}", File.display()))?;
    let Parsed = parse(Data)?;
    let Count = Parsed.Index.len();
    if let Ok(mut List) = Bundles.write() {
        List.retain(|(Existing, _)| Existing != Owner);
        List.push((Owner.to_string(), Arc::new(Parsed)));
    }
    Ok(Count)
}

pub fn registerMemory(Owner: &str, Path: &str, Data: Vec<u8>) {
    let Key = Path.replace('\\', "/").trim_start_matches('/').to_ascii_lowercase();
    let Ok(mut List) = Bundles.write() else { return };
    let (mut Combined, mut Index) = match List.iter().position(|(Existing, _)| Existing == Owner) {
        Some(At) => {
            let (_, Old) = List.remove(At);
            (Old.Data.clone(), Old.Index.clone())
        }
        None => (Vec::new(), HashMap::new()),
    };
    Index.insert(Key, (Combined.len(), Data.len()));
    Combined.extend(Data);
    List.push((Owner.to_string(), Arc::new(Bundle { Data: Combined, Index })));
}

pub fn entry(Owner: &str, Path: &str) -> Option<Vec<u8>> {
    let List = Bundles.read().ok()?;
    let (_, Found) = List.iter().find(|(Existing, _)| Existing == Owner)?;
    let Key = Path.replace('\\', "/").trim_start_matches('/').to_ascii_lowercase();
    let (Offset, Size) = *Found.Index.get(&Key)?;
    Some(Found.Data[Offset..Offset + Size].to_vec())
}

pub fn paths(Owner: &str) -> Vec<String> {
    let Ok(List) = Bundles.read() else { return Vec::new() };
    let mut Found: Vec<String> = List.iter().filter(|(Existing, _)| Existing == Owner).flat_map(|(_, Item)| Item.Index.keys().cloned()).collect();
    Found.sort();
    Found
}

pub fn inflate(Data: &[u8]) -> Option<Vec<u8>> {
    miniz_oxide::inflate::decompress_to_vec_zlib(Data).ok()
}

pub struct CompiledImage {
    pub Width: u32,
    pub Height: u32,
    pub Bgra: Vec<u8>,
}

pub fn image(Data: &[u8]) -> Option<CompiledImage> {
    if Data.get(0..8)? != b"SCIIMG01" {
        return None;
    }
    let Width = readU32(Data, 8)?;
    let Height = readU32(Data, 12)?;
    let Bgra = inflate(Data.get(16..)?)?;
    if Bgra.len() != (Width * Height * 4) as usize {
        return None;
    }
    Some(CompiledImage { Width, Height, Bgra })
}
