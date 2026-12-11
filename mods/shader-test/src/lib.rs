#![allow(non_snake_case)]

use science::render::{Material, Texture};
use science::ui::{self, Align, Anchor, Color, Font, Image};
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
    Root.text("hint", "F6 toggles this panel, F7 the CRT effect").bounds(20.0, 372.0, 900.0, 30.0).font(Font::Mono).fontSize(18.0).color(Color::hex(0x6F7B88));
    Root.show();
    let Sprite = ui::panel("sprite").anchor(Anchor::Left).position(80.0, 0.0).size(256.0, 256.0);
    Sprite.shader("warp", "shaders/warp.hlsl").bounds(0.0, 0.0, 256.0, 256.0).texture(0, Image::Game("/Game/Textures/GUI/T_UI_PixelScientist_Run.T_UI_PixelScientist_Run"));
    Sprite.show();
    let Screen = ui::panel("crt").layer(-10);
    Screen.effect("crt", "shaders/crt.hlsl").param(0, [1.0, 0.0, 0.0, 0.0]);
    Science.keybind("ToggleShaders", "F6", move || {
        Root.toggle();
        Sprite.toggle();
    });
    Science.keybind("ToggleCrt", "F7", move || {
        Screen.toggle();
    });
    let Painted = ui::shaderTexture("model-plasma", "shaders/plasma.hlsl", 256, 256).param(0, [1.0, 1.0, 1.0, 1.0]);
    Science.onMapLoad(move |Map| {
        if Map != "MainMenu" {
            return;
        }
        let Some(Instance) = Material::find("/Engine/EngineMaterials/Widget3DPassThrough_Opaque").and_then(|Base| Base.instance()) else {
            science::warn("shader test: no material instance");
            return;
        };
        let Made = Painted.textureObject();
        science::info(&format!("shader test: instance {} ({}), shader texture {:?}", Instance.object().name(), Instance.object().className(), Made.map(|Found| (Found.name(), Found.className()))));
        Instance.texture("SlateUI", Texture::Shader(Painted)).vector("TintColorAndOpacity", Color::White);
        let Back = Instance.object().call("K2_GetTextureParameterValue", |Arguments| {
            Arguments.setName("ParameterName", "SlateUI");
        }).and_then(|mut Result| Result.getObject("ReturnValue"));
        science::info(&format!("shader test: SlateUI reads back {:?}", Back.map(|Found| Found.name())));
        let Actors = science::engine::actorsOf("/Script/Engine.StaticMeshActor");
        let Applied = Actors.iter().filter(|Actor| Instance.applyTo(**Actor, 0)).count();
        science::info(&format!("shader test: painted {Applied} of {} static mesh actor(s) with a shader texture", Actors.len()));
        pressAnyKey();
    });
    Ok(())
}

#[link(name = "user32")]
unsafe extern "system" {
    fn FindWindowW(Class: *const u16, Title: *const u16) -> *mut std::ffi::c_void;
    fn PostMessageW(Window: *mut std::ffi::c_void, Message: u32, WParam: usize, LParam: isize) -> i32;
}

fn pressAnyKey() {
    let Class: Vec<u16> = "UnrealWindow\0".encode_utf16().collect();
    unsafe {
        let Window = FindWindowW(Class.as_ptr(), std::ptr::null());
        if !Window.is_null() {
            PostMessageW(Window, 0x0100, 0x20, 0x0039_0001);
            PostMessageW(Window, 0x0101, 0x20, 0xC039_0001u32 as isize);
        }
    }
}
