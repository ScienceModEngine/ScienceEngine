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
| `Mouse` | The cursor position inside the element, in pixels; negative when there is no cursor |
| `Params[0]` to `Params[7]` | Eight `float4` values the mod sets |

The returned alpha is used: transparent pixels show what is behind the element.

## Using a shader

```
let Glow = Panel.shader("glow", "shaders/plasma.hlsl").bounds(20.0, 20.0, 280.0, 280.0);
Glow.param(0, [1.0, 0.8, 0.4, 1.0]);
Glow.paramColor(1, Color::hex(0x5CF29A));
```

`shader(Path)` switches an element to another shader. `param(Index, Values)` and `paramColor(Index, Color)` set `Params[Index]`. `color`, `rotation`, `visible` and the panel's alpha work as on images.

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

Each shader element gets its own render target. Every frame, SCIENCE! draws the shader into it on the game's own D3D12 queue, then the UI-Manager draws the result like an image. This needs the game's default D3D12 renderer. When the game runs with another renderer, shader elements draw nothing and the log says why.

## Planned

- Textures as shader inputs (mod images and game textures).
- Full-screen effects over the game view.
- Using a shader's output on materials and in the world.
