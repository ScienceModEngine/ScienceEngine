use science::Mod;
use science::engine::{self, Object};

fn engineVersion() -> Option<String> {
    let Library = Object::find("/Script/Engine.Default__KismetSystemLibrary")?;
    let mut Result = Library.call("GetEngineVersion", |_| {})?;
    Result.getString("ReturnValue")
}

fn probe() {
    match engineVersion() {
        Some(Version) => science::info(&format!("engine probe: GetEngineVersion returned {Version}")),
        None => science::warn("engine probe: GetEngineVersion could not be called"),
    }
    if let Some(Settings) = Object::find("/Script/Engine.Default__InputSettings") {
        let DoubleClick = Settings.get::<f32>("DoubleClickTime");
        let AltEnter = Settings.getBool("bAltEnterTogglesFullscreen");
        science::info(&format!("engine probe: InputSettings DoubleClickTime {DoubleClick:?}, bAltEnterTogglesFullscreen {AltEnter:?}, class {}", Settings.className()));
    }
}

pub fn setup(Science: &Mod) -> Result<(), String> {
    match engine::symbol("UGameplayStatics::GetPlayerController") {
        Some(Address) => Science.info(&format!("engine probe: UGameplayStatics::GetPlayerController is at {:#x} (image base {:#x})", Address, engine::imageBase())),
        None => Science.warn("engine probe: symbol lookup failed"),
    }
    engine::runOnGameThread(probe);
    Science.keybind("EngineProbe", "F9", probe);
    Ok(())
}
