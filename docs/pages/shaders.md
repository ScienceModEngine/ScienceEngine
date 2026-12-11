# Shaders

Mods can draw UI with their own GPU pixel shaders, written in HLSL. A shader element is part of a UI-Manager panel like a rectangle or an image: it moves, scales, rotates, fades and layers with the rest of the panel, and text drawn after it appears on top.

## Writing a shader

Put the shader in the mod's `assets` folder, for example `assets/shaders/plasma.hlsl`. A shader is one function named `main` that returns the color of each pixel:

```
float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    float Wave = sin(UV.x * 12.0 + Time * 2.0) * 0.5 + 0.5;
    return float4(Wave, UV.y, 1.0 - Wave, 1.0) * Params[0];
}
```

`UV` runs from 0 to 1 across the element, from the top left. These values are always available:

| Name | Holds |
| --- | --- |
| `Time` | Seconds since the game started |
| `Size` | The element's size in screen pixels |
| `Screen` | The element's top-left corner on the screen, in pixels |
| `View` | The size of the whole screen in pixels |
| `Mouse` | The cursor position inside the element, in pixels; negative when there is no cursor |
| `Opacity` | The element's fade; applied to the returned alpha for you |
| `Params[0]` to `Params[7]` | Eight `float4` values the mod sets |
| `Image0` to `Image3` | Four textures the mod sets; empty slots read as transparent black |
| `Scene` | The finished frame, in full-screen effects |
| `Smooth`, `Sharp` | Samplers: smooth filtering, or nearest pixel for pixel art |
| `ScreenUV(UV)` | Turns `UV` into a position across the whole screen, for sampling `Scene` |

The returned alpha is used: transparent pixels show what is behind the element.

## Using a shader

```
let Glow = Panel.shader("glow", "shaders/plasma.hlsl").bounds(20.0, 20.0, 280.0, 280.0);
Glow.param(0, [1.0, 0.8, 0.4, 1.0]);
Glow.paramColor(1, Color::hex(0x5CF29A));
```

`texture(Index, Image)` puts a mod image or a game texture in `Image0` to `Image3`, and `noTexture(Index)` empties a slot:

```
Panel.shader("warp", "shaders/warp.hlsl").texture(0, Image::Mod("images/logo.png"));
```

```
float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    float2 Wobble = float2(sin(UV.y * 12.0 + Time * 3.0), 0.0) * 0.03;
    return Image0.Sample(Smooth, UV + Wobble);
}
```

`shader(Path)` switches an element to another shader. `param(Index, Values)` and `paramColor(Index, Color)` set `Params[Index]`. `color`, `rotation`, `visible` and the panel's alpha work as on images.

## Full-screen effects

An effect runs a shader over the finished frame: color grading, a CRT look, blur, distortion, night vision. It reads the frame from `Scene` and blends its result over it by the returned alpha.

```
let Screen = ui::panel("crt");
Screen.effect("crt", "shaders/crt.hlsl").param(0, [1.0, 0.0, 0.0, 0.0]);
Screen.show();
```

```
float4 main(float2 UV : TEXCOORD0) : SV_Target
{
    float3 Color = Scene.Sample(Smooth, ScreenUV(UV)).rgb;
    float Lines = 0.85 + 0.15 * sin(ScreenUV(UV).y * View.y * 1.5708);
    return float4(Color * Lines, 1.0);
}
```

An effect covers the whole screen. Give it `bounds` to limit it to an area. It is on while its panel is shown, so `show`, `hide` and `toggle` on the panel turn it on and off, and the panel's alpha fades it. Several effects run in panel layer order, each one seeing the result of the one before.

Effects are applied to the final image just before the game shows it, so they also cover the game's own HUD and menus, and SCIENCE!'s UI.

## Shaders on game models

A shader texture runs a mod shader into a texture that is not drawn on screen. Put it on a material and apply the material to any model in the world:

```
use science::render::{Material, Texture};

let Plasma = ui::shaderTexture("plasma", "shaders/plasma.hlsl", 256, 256);
let Glow = Material::find("/Engine/EngineMaterials/Widget3DPassThrough_Opaque").and_then(|Base| Base.instance());
if let Some(Glow) = Glow {
    Glow.texture("SlateUI", Texture::Shader(Plasma));
    for Actor in science::engine::actorsOf("/Script/Engine.StaticMeshActor") {
        Glow.applyTo(Actor, 0);
    }
}
```

| Call | Does |
| --- | --- |
| `ui::shaderTexture(Name, Shader, Width, Height)` | A texture redrawn by the shader every frame; `param` and `texture` work as on shader elements |
| `Material::find(Path)` | Any game or engine material, loaded if needed |
| `material.instance()` | A copy whose parameters the mod can change |
| `scalar(Name, Value)`, `vector(Name, Color)`, `texture(Name, Texture)` | Set parameters. `Texture` is `Game(path)`, `Mod(path)`, `Shader(element)` or an engine object |
| `applyTo(Target, Slot)` | Puts the material on a mesh component, or on every mesh of an actor |
| `engine::actorsOf(ClassPath)` | All actors of a class in the current world |

The game's own materials are its shaders, so this is also how a mod uses the game's built-in looks on its UI or in the world. Material parameter names come from the material; the engine's `Widget3DPassThrough` materials take a texture named `SlateUI`.

## Shaders from code

A mod can also build shader source in code and register it by name in its `Register` stage:

```
fn register(Science: &Mod, Loading: &Loading) -> Result<(), String> {
    Loading.shader("stripes", STRIPES_SOURCE);
    Ok(())
}
```

Use the name in place of a path: `Panel.shader("banner", "stripes")`.

## Compiling

Shaders are compiled during the [loader phase](loading.md), while each mod registers. The loader screen shows each file as it compiles. SCIENCE! uses the HLSL compiler that comes with Windows and with Proton (`d3dcompiler_47`), for shader model 5.0, so no extra tools are needed. Compiled shaders are kept in `SCIENCE/ShaderCache`, so later starts skip the work.

A shader with an error is reported in the log with the file, line and column. The mod still loads; elements that use the broken shader draw nothing.

Sciencify packs `.hlsl` files into the mod's bundle and counts them in its build report.

## How it works

Each shader element gets its own render target. Every frame, SCIENCE! draws the shader into it on the game's own D3D12 queue, then the UI-Manager draws the result like an image. Effects hook the game's present step: SCIENCE! copies the frame, runs each effect over it, and lets the game show the result. This needs the game's default D3D12 renderer. When the game runs with another renderer, shader elements draw nothing and the log says why.

## Planned

