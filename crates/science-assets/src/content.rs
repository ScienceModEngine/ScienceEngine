use std::path::Path;

use science_engine::{address, wide};
use science_log::{debug as writeDebug, info as writeLog, warn as writeWarn};

type ManagerFn = unsafe extern "system" fn() -> usize;
type FindFn = unsafe extern "system" fn(usize, *const u16) -> usize;
type MountFn = unsafe extern "system" fn(usize, *const u16, u32, *const u16, bool, usize) -> bool;

fn pakFileSystem() -> Option<usize> {
    let (Manager, Find) = (address("PlatformFileManager"), address("FindPlatformFile"));
    if Manager == 0 || Find == 0 {
        return None;
    }
    let Name = wide("PakFile");
    let Found = unsafe {
        let Get: ManagerFn = std::mem::transmute(Manager);
        let Lookup: FindFn = std::mem::transmute(Find);
        Lookup(Get(), Name.as_ptr())
    };
    (Found != 0).then_some(Found)
}

pub fn mount(Owner: &str, Folder: &Path, Order: u32) -> usize {
    let Ok(Entries) = std::fs::read_dir(Folder) else { return 0 };
    let mut Paks: Vec<_> = Entries.flatten().map(|Entry| Entry.path()).filter(|File| File.extension().map(|Extension| Extension.eq_ignore_ascii_case("pak")).unwrap_or(false)).collect();
    if Paks.is_empty() {
        return 0;
    }
    Paks.sort();
    let (Some(System), Mount) = (pakFileSystem(), address("PakMount")) else {
        writeWarn(&format!("{Owner}: content packs need the game's pak file system, which was not found"));
        return 0;
    };
    if Mount == 0 {
        writeWarn(&format!("{Owner}: content packs cannot be mounted in this build"));
        return 0;
    }
    let Call: MountFn = unsafe { std::mem::transmute(Mount) };
    let mut Mounted = 0;
    for Pak in Paks {
        let Text = Pak.to_string_lossy().replace('\\', "/");
        let Path = wide(&Text);
        if unsafe { Call(System, Path.as_ptr(), Order, std::ptr::null(), true, 0) } {
            writeDebug(&format!("{Owner}: mounted {} at order {Order}", Pak.file_name().map(|Name| Name.to_string_lossy().into_owned()).unwrap_or_default()));
            Mounted += 1;
        } else {
            writeWarn(&format!("{Owner}: the game could not mount {Text}"));
        }
    }
    if Mounted > 0 {
        writeLog(&format!("{Owner}: {Mounted} content pack(s) mounted"));
    }
    Mounted
}
