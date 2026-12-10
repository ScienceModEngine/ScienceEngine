use science::{Mod, TitleButton};

pub fn setup(Science: &Mod) -> Result<(), String> {
    Science.removeEvent(TitleButton::Quit);
    Science.info("buttons: quit switched off");
    Ok(())
}
