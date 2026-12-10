use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use science_engine::{addToRoot, callNamed, createTexture, engineClass, findObject, isAlive, loadObject, objectIndex, removeFromRoot};
use science_log::warn as writeWarn;

use crate::bundle;

#[derive(Clone)]
pub struct Texture {
    pub Object: usize,
    pub Width: u32,
    pub Height: u32,
}

struct Entry {
    Object: usize,
    Index: i32,
    Width: u32,
    Height: u32,
    Pixels: Option<Arc<Vec<u8>>>,
    Failed: bool,
}

static Textures: Mutex<Option<HashMap<String, Entry>>> = Mutex::new(None);

fn textureSize(Object: usize) -> (u32, u32) {
    let read = |Name: &str| callNamed(Object, Name, |_| {}).map(|mut Block| Block.getPointer("ReturnValue") as u32).unwrap_or(0);
    (read("Blueprint_GetSizeX"), read("Blueprint_GetSizeY"))
}

fn uniqueName(Key: &str) -> String {
    let Clean: String = Key.chars().map(|Letter| if Letter.is_ascii_alphanumeric() { Letter } else { '_' }).collect();
    format!("SCIENCE_{}", &Clean[Clean.len().saturating_sub(48)..])
}

fn live(Key: &str) -> Option<Texture> {
    let Guard = Textures.lock().ok()?;
    let Found = Guard.as_ref()?.get(Key)?;
    if Found.Object != 0 && isAlive(Found.Object, Found.Index) {
        return Some(Texture { Object: Found.Object, Width: Found.Width, Height: Found.Height });
    }
    None
}

fn store(Key: &str, Object: usize, Width: u32, Height: u32, Pixels: Option<Arc<Vec<u8>>>) -> Option<Texture> {
    let Index = objectIndex(Object).unwrap_or(-1);
    if let Ok(mut Guard) = Textures.lock() {
        Guard.get_or_insert_with(HashMap::new).insert(Key.to_string(), Entry { Object, Index, Width, Height, Pixels, Failed: Object == 0 });
    }
    if Object == 0 { None } else { Some(Texture { Object, Width, Height }) }
}

fn failedBefore(Key: &str) -> bool {
    Textures.lock().ok().and_then(|Guard| Guard.as_ref().and_then(|Map| Map.get(Key).map(|Found| Found.Failed))).unwrap_or(false)
}

fn cachedPixels(Key: &str) -> Option<(Arc<Vec<u8>>, u32, u32)> {
    let Guard = Textures.lock().ok()?;
    let Found = Guard.as_ref()?.get(Key)?;
    Found.Pixels.clone().map(|Pixels| (Pixels, Found.Width, Found.Height))
}

pub fn generated(Key: &str, Width: u32, Height: u32, Nearest: bool, Make: impl FnOnce() -> Vec<u8>) -> Option<Texture> {
    let CacheKey = format!("{Key}|{}", Nearest as u8);
    if let Some(Found) = live(&CacheKey) {
        return Some(Found);
    }
    let Pixels = cachedPixels(&CacheKey).map(|(Pixels, _, _)| Pixels).unwrap_or_else(|| Arc::new(Make()));
    let Object = createTexture(Width, Height, &Pixels, &uniqueName(&CacheKey), Nearest);
    store(&CacheKey, Object, Width, Height, Some(Pixels))
}

pub fn texture(Key: &str, Nearest: bool) -> Option<Texture> {
    if Key.is_empty() {
        return None;
    }
    let CacheKey = format!("{Key}|{}", Nearest as u8);
    if let Some(Found) = live(&CacheKey) {
        return Some(Found);
    }
    if failedBefore(&CacheKey) {
        return None;
    }
    if let Some((Pixels, Width, Height)) = cachedPixels(&CacheKey) {
        let Object = createTexture(Width, Height, &Pixels, &uniqueName(&CacheKey), Nearest);
        return store(&CacheKey, Object, Width, Height, Some(Pixels));
    }
    if let Some(Rest) = Key.strip_prefix("mod:") {
        let Some((Owner, Path)) = Rest.split_once(':') else { return store(&CacheKey, 0, 0, 0, None) };
        let Decoded = bundle::entry(Owner, Path).and_then(|Bytes| bundle::image(&Bytes));
        let Some(Image) = Decoded else {
            writeWarn(&format!("{Owner}: image {Path} is not in the mod's .sciasset bundle (build it with sciencify)"));
            return store(&CacheKey, 0, 0, 0, None);
        };
        let Pixels = Arc::new(Image.Bgra);
        let Object = createTexture(Image.Width, Image.Height, &Pixels, &uniqueName(&CacheKey), Nearest);
        return store(&CacheKey, Object, Image.Width, Image.Height, Some(Pixels));
    }
    let Class = engineClass("Texture2DClass");
    let mut Object = findObject(Class, Key);
    if Object == 0 {
        Object = loadObject(Class, Key);
    }
    if Object == 0 {
        writeWarn(&format!("image {Key} was not found"));
        return store(&CacheKey, 0, 0, 0, None);
    }
    addToRoot(Object);
    let (Width, Height) = textureSize(Object);
    store(&CacheKey, Object, Width.max(1), Height.max(1), None)
}

pub fn releaseOwner(Owner: &str) {
    let Prefix = format!("mod:{Owner}:");
    let Ok(mut Guard) = Textures.lock() else { return };
    let Some(Map) = Guard.as_mut() else { return };
    let Doomed: Vec<String> = Map.keys().filter(|Key| Key.starts_with(&Prefix)).cloned().collect();
    for Key in Doomed {
        if let Some(Found) = Map.remove(&Key)
            && Found.Object != 0
            && isAlive(Found.Object, Found.Index)
        {
            removeFromRoot(Found.Object);
        }
    }
}
