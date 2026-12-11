#![allow(non_snake_case)]

use science::ui::Image;
use science::{Loading, Mod};

science::scienceMod! {
    Identity: env!("SCIENCE_IDENTITY"),
    Name: env!("SCIENCE_NAME"),
    Side: Client,
    Register: register,
}

fn register(Science: &Mod, Loading: &Loading) -> Result<(), String> {
    Loading.step("registering asset overrides");
    Science.replaceTexture("/Game/Textures/GUI/Icons/icon_discord", Image::Mod("images/override.png"));
    Science.replaceTexture("/Game/Textures/GUI/Icons/icon_youtube", Image::Mod("images/override.png"));
    Science.onAssetLoad("/Game/Blueprints/Widgets/MenuSystem/W_MainMenu_Initial.W_MainMenu_Initial_C", |Found| {
        science::info(&format!("asset test: {} loaded ({})", Found.name(), Found.className()));
    });
    Ok(())
}
