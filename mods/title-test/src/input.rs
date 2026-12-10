use science::{Action, KeybindSection, Mod};

pub fn setup(Science: &Mod) -> Result<(), String> {
    Science.extendAction(Action::Jump, |Call| {
        let Key = Call.key().map(|Key| Key.name()).unwrap_or("?");
        science::info(&format!("jump ran ({Key}, {})", if Call.pressed() { "pressed" } else { "released" }));
    });
    Science.keybind("SayHello", "F7", || science::info("hello from the title test mod"));
    Science.keybindIn(KeybindSection::Misc, "Wave", "F8", || science::info("the title test mod waves"));
    Science.info("input: F7 says hello, F8 waves, jumps are logged");
    Ok(())
}
