use pdb::FallibleIterator;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

use science_log::debug as writeLog;

pub struct SymbolWant {
    pub Key: &'static str,
    pub Prefix: &'static str,
    pub Exact: &'static str,
    pub Required: bool,
}

pub fn loadSymbols(ExePath: &Path, Base: usize, Stamp: u32, Wants: &[SymbolWant], CacheDir: &Path) -> Result<HashMap<String, usize>, String> {
    let CachePath = CacheDir.join(format!("Symbols-{Stamp:08x}.txt"));
    let mut Rvas: HashMap<String, usize> = HashMap::new();
    if let Ok(Text) = fs::read_to_string(&CachePath) {
        for Line in Text.lines() {
            if let Some((Key, Value)) = Line.split_once('=')
                && Key != "checked"
                && let Ok(Rva) = usize::from_str_radix(Value.trim(), 16)
            {
                Rvas.insert(Key.trim().to_string(), Rva);
            }
        }
    }
    let Marker = format!("checked={}", Wants.iter().map(|Want| Want.Key).collect::<Vec<_>>().join(","));
    let Checked = fs::read_to_string(&CachePath).map(|Text| Text.contains(&Marker)).unwrap_or(false);
    if !Checked && !Wants.iter().all(|Want| Rvas.contains_key(Want.Key)) {
        Rvas = readPdb(&ExePath.with_extension("pdb"), Wants)?;
        let mut Text: String = Rvas.iter().map(|(Key, Rva)| format!("{Key}={Rva:x}\n")).collect();
        Text.push_str(&format!("{Marker}\n"));
        let _ = fs::write(&CachePath, Text);
    }
    for Want in Wants.iter().filter(|Want| !Want.Required && !Rvas.contains_key(Want.Key)) {
        writeLog(&format!("optional symbol not in this build: {}", Want.Key));
    }
    let Missing: Vec<&str> = Wants.iter().filter(|Want| Want.Required && !Rvas.contains_key(Want.Key)).map(|Want| Want.Key).collect();
    if !Missing.is_empty() {
        return Err(format!("symbols not found in the pdb: {}", Missing.join(", ")));
    }
    Ok(Rvas.into_iter().map(|(Key, Rva)| (Key, Base + Rva)).collect())
}

fn readPdb(PdbPath: &Path, Wants: &[SymbolWant]) -> Result<HashMap<String, usize>, String> {
    let Started = Instant::now();
    let PdbFile = fs::File::open(PdbPath).map_err(|Problem| format!("{}: {Problem}", PdbPath.display()))?;
    let mut Pdb = pdb::PDB::open(PdbFile).map_err(|Problem| format!("pdb: {Problem}"))?;
    let AddressMap = Pdb.address_map().map_err(|Problem| format!("pdb address map: {Problem}"))?;
    let Globals = Pdb.global_symbols().map_err(|Problem| format!("pdb symbols: {Problem}"))?;
    let mut Candidates: HashMap<&'static str, Vec<(String, usize)>> = HashMap::new();
    let mut Iterator = Globals.iter();
    while let Some(Symbol) = Iterator.next().map_err(|Problem| format!("pdb: {Problem}"))? {
        let Ok(pdb::SymbolData::Public(Public)) = Symbol.parse() else { continue };
        let Name = Public.name.to_string();
        for Want in Wants {
            if Name.starts_with(Want.Prefix)
                && let Some(Rva) = Public.offset.to_rva(&AddressMap)
            {
                Candidates.entry(Want.Key).or_default().push((Name.to_string(), Rva.0 as usize));
            }
        }
    }
    let mut Found: HashMap<String, usize> = HashMap::new();
    for Want in Wants {
        let List = Candidates.remove(Want.Key).unwrap_or_default();
        for (Name, Rva) in &List {
            writeLog(&format!("pdb candidate {}: {Name} at rva {Rva:#x}", Want.Key));
        }
        let Picked = List.iter().find(|(Name, _)| Name == Want.Exact).or_else(|| List.first());
        if let Some((Name, Rva)) = Picked {
            writeLog(&format!("pdb picked {}: {Name}", Want.Key));
            Found.insert(Want.Key.to_string(), *Rva);
        }
    }
    writeLog(&format!("pdb read in {:.1} s", Started.elapsed().as_secs_f64()));
    Ok(Found)
}

pub fn searchPdb(PdbPath: &Path, Words: &[String]) -> Result<Vec<(String, usize)>, String> {
    let PdbFile = fs::File::open(PdbPath).map_err(|Problem| format!("{}: {Problem}", PdbPath.display()))?;
    let mut Pdb = pdb::PDB::open(PdbFile).map_err(|Problem| format!("pdb: {Problem}"))?;
    let AddressMap = Pdb.address_map().map_err(|Problem| format!("pdb address map: {Problem}"))?;
    let Globals = Pdb.global_symbols().map_err(|Problem| format!("pdb symbols: {Problem}"))?;
    let mut Found = Vec::new();
    let mut Iterator = Globals.iter();
    while let Some(Symbol) = Iterator.next().map_err(|Problem| format!("pdb: {Problem}"))? {
        let Ok(pdb::SymbolData::Public(Public)) = Symbol.parse() else { continue };
        let Name = Public.name.to_string();
        if Words.iter().all(|Word| Name.contains(Word.as_str()))
            && let Some(Rva) = Public.offset.to_rva(&AddressMap)
        {
            Found.push((Name.to_string(), Rva.0 as usize));
        }
    }
    Ok(Found)
}

pub fn findPdbPublics(PdbPath: &Path, Prefix: &str) -> Result<Vec<(String, usize)>, String> {
    let PdbFile = fs::File::open(PdbPath).map_err(|Problem| format!("{}: {Problem}", PdbPath.display()))?;
    let mut Pdb = pdb::PDB::open(PdbFile).map_err(|Problem| format!("pdb: {Problem}"))?;
    let AddressMap = Pdb.address_map().map_err(|Problem| format!("pdb address map: {Problem}"))?;
    let Globals = Pdb.global_symbols().map_err(|Problem| format!("pdb symbols: {Problem}"))?;
    let mut Found = Vec::new();
    let mut Iterator = Globals.iter();
    while let Some(Symbol) = Iterator.next().map_err(|Problem| format!("pdb: {Problem}"))? {
        let Ok(pdb::SymbolData::Public(Public)) = Symbol.parse() else { continue };
        let Name = Public.name.to_string();
        if Name.starts_with(Prefix)
            && let Some(Rva) = Public.offset.to_rva(&AddressMap)
        {
            Found.push((Name.to_string(), Rva.0 as usize));
        }
    }
    Ok(Found)
}

pub fn nearestPublic(PdbPath: &Path, Rvas: &[usize]) -> Result<Vec<(usize, String, usize)>, String> {
    let PdbFile = fs::File::open(PdbPath).map_err(|Problem| format!("{}: {Problem}", PdbPath.display()))?;
    let mut Pdb = pdb::PDB::open(PdbFile).map_err(|Problem| format!("pdb: {Problem}"))?;
    let AddressMap = Pdb.address_map().map_err(|Problem| format!("pdb address map: {Problem}"))?;
    let Globals = Pdb.global_symbols().map_err(|Problem| format!("pdb symbols: {Problem}"))?;
    let mut Best: Vec<(usize, String, usize)> = Rvas.iter().map(|Rva| (*Rva, String::new(), 0usize)).collect();
    let mut Iterator = Globals.iter();
    while let Some(Symbol) = Iterator.next().map_err(|Problem| format!("pdb: {Problem}"))? {
        let Ok(pdb::SymbolData::Public(Public)) = Symbol.parse() else { continue };
        let Some(Start) = Public.offset.to_rva(&AddressMap).map(|Rva| Rva.0 as usize) else { continue };
        for Slot in Best.iter_mut() {
            if Start <= Slot.0 && (Slot.1.is_empty() || Start > Slot.2) {
                Slot.1 = Public.name.to_string().to_string();
                Slot.2 = Start;
            }
        }
    }
    Ok(Best)
}
