#![allow(non_snake_case)]

use science::ui::{self, Align, Anchor, Color, Font};
use science::{Loading, Mod};

const STRIPES: &str = "float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    float Stripe = step(0.5, frac((UV.x * Size.x + UV.y * Size.y) / 24.0 + Time * 0.5));
    return float4(lerp(float3(1.0, 0.78, 0.34), float3(0.08, 0.08, 0.08), Stripe), 1.0);
}
";

science::scienceMod! {
    Identity: env!("SCIENCE_IDENTITY"),
    Name: env!("SCIENCE_NAME"),
    Side: Client,
    Register: register,
    Start: start,
}

fn register(_Science: &Mod, Loading: &Loading) -> Result<(), String> {
    Loading.step("compiling the stripes shader");
    if !Loading.shader("stripes", STRIPES) {
        return Err("the stripes shader did not compile".into());
    }
    Ok(())
}

fn start(Science: &Mod) -> Result<(), String> {
    let Root = ui::panel("shaders").anchor(Anchor::Center).position(0.0, 0.0).size(940.0, 420.0);
    Root.rect("card").bounds(0.0, 0.0, 940.0, 420.0).color(Color::hex(0x0B0F14).alpha(0.94)).radius(16.0).border(2.0, Color::hex(0x5CF29A).alpha(0.6));
    Root.shader("stripes", "stripes").bounds(20.0, 20.0, 900.0, 36.0);
    Root.text("banner", "SHADER TEST").bounds(20.0, 20.0, 900.0, 36.0).font(Font::Roboto).fontSize(26.0).color(Color::White).outline(Color::Black, 1.5).align(Align::Center, Align::Center);
    Root.shader("plasma", "shaders/plasma.hlsl").bounds(20.0, 76.0, 280.0, 280.0).param(0, [1.0, 1.0, 1.0, 1.0]);
    Root.text("plasma-label", "plasma").bounds(20.0, 320.0, 280.0, 36.0).font(Font::Mono).fontSize(22.0).color(Color::White).textShadow(Color::Black, 2.0, 2.0).align(Align::Center, Align::Center);
    Root.shader("ripple", "shaders/ripple.hlsl").bounds(330.0, 76.0, 280.0, 280.0);
    Root.shader("tinted", "shaders/plasma.hlsl").bounds(640.0, 76.0, 280.0, 280.0).param(0, [0.4, 1.0, 0.6, 0.85]).rotation(8.0);
    Root.text("hint", "F6 toggles this panel").bounds(20.0, 372.0, 900.0, 30.0).font(Font::Mono).fontSize(18.0).color(Color::hex(0x6F7B88));
    Root.show();
    Science.keybind("ToggleShaders", "F6", move || {
        Root.toggle();
    });
    Ok(())
}
