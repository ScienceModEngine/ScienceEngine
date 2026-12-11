use std::sync::atomic::{AtomicUsize, Ordering};

use science_engine::{address, engineClass, installDetour, loadObject};

const OptionsTable: &str = "/Game/Blueprints/DataTables/DT_SandboxOptions.DT_SandboxOptions";

type MergeFn = unsafe extern "system" fn(usize, usize, usize) -> usize;

static MergeTrampoline: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn mergeDetour(Result: usize, Loaded: usize, Ruleset: usize) -> usize {
    loadObject(engineClass("DataTableClass"), OptionsTable);
    let Ran = crate::mods::flushTableSetups();
    if Ran > 0 {
        science_log::debug(&format!("sandbox: ran {Ran} table setup(s) before the world's sandbox settings were read"));
    }
    let Original: MergeFn = unsafe { std::mem::transmute(MergeTrampoline.load(Ordering::Acquire)) };
    unsafe { Original(Result, Loaded, Ruleset) }
}

pub fn start() {
    let Target = address("SandboxMerge");
    if Target == 0 {
        science_log::debug("sandbox: the settings merge was not found; mod sandbox settings may lose saved values at world start");
        return;
    }
    match unsafe { installDetour(Target, mergeDetour as *const () as usize, &MergeTrampoline) } {
        Ok(()) => science_log::debug("sandbox: settings merge hooked"),
        Err(Problem) => science_log::warn(&format!("sandbox: {Problem}")),
    }
}
