use science::{Mod, Setting, SettingsPage};

pub fn setup(Science: &Mod) -> Result<(), String> {
    Science.addSetting(
        Setting::slider(SettingsPage::Audio, "Chime", "Title test chime volume")
            .range(0.0, 100.0)
            .initial(40.0)
            .step(5.0)
            .description("Volume of the title test chime. Added by the SCIENCE! test mod."),
    );
    Science.addSetting(Setting::checkbox(SettingsPage::Gameplay, "Greeting", "Title test greeting").on(true).description("Say hello when the title screen opens.").section("Gameplay"));
    Science.onSetting("Chime", |Value| science::info(&format!("options: chime volume is now {Value}")));
    Science.onSetting("Greeting", |Value| science::info(&format!("options: greeting is now {}", if Value >= 0.5 { "on" } else { "off" })));
    Science.info(&format!("options: chime {}, greeting {}", science::setting("Chime"), science::settingOn("Greeting")));
    Ok(())
}
