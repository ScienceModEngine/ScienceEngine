# UI-Manager

Mods draw their own UI with `science::ui`. A UI is made of panels. Each panel holds elements: rectangles, images, text and materials. Panels can be opened and closed at any time, and every element can be moved, resized, recoloured or rotated while it is shown.

```
use science::ui::{self, Align, Anchor, Color, Font, Image, UiEvent};

let Hud = ui::panel("hud").anchor(Anchor::TopRight).position(-40.0, 40.0).size(320.0, 140.0);
Hud.rect("background").bounds(0.0, 0.0, 320.0, 140.0).color(Color::hex(0x0B0F14).alpha(0.9)).radius(12.0);
Hud.image("icon", Image::Mod("images/icon.png")).bounds(16.0, 16.0, 48.0, 48.0);
Hud.text("title", "Radiation").bounds(80.0, 16.0, 220.0, 28.0).font(Font::Mod("fonts/title.ttf")).fontSize(24.0);
Hud.show();
```

## Units and scaling

Positions and sizes are in UI units: one unit is one pixel on a 1080 pixel tall screen, so a UI looks the same at every resolution. `panel.scale(Value)` scales a whole panel. `ui::screen()` returns the screen width and height in units and the current scale.

A panel's position is relative to its anchor: `TopLeft`, `Top`, `TopRight`, `Left`, `Center`, `Right`, `BottomLeft`, `Bottom`, `BottomRight`. An element's position is relative to its panel.

## Panels

| Call | Does |
| --- | --- |
| `ui::panel(Name)` | Creates a hidden panel |
| `show()`, `hide()`, `toggle()`, `visible(Bool)`, `isVisible()` | Opens and closes it |
| `anchor(Anchor)`, `position(X, Y)`, `size(Width, Height)` | Places it |
| `scale(Value)`, `alpha(Value)`, `layer(Number)` | Size, fade and draw order. Higher layers draw on top |
| `cursor(true)` | Shows the mouse cursor while the panel is open, so players can use it in game. Mouse look and clicks that miss the UI are blocked meanwhile |
| `destroy()` | Removes the panel and its elements |

## Elements

| Create | Draws |
| --- | --- |
| `panel.rect(Name)` | A rectangle |
| `panel.image(Name, Image)` | An image |
| `panel.text(Name, Text)` | Text |
| `panel.material(Name, Path)` | A game or engine material |
| `panel.shader(Name, Shader)` | The mod's own GPU shader, see [Shaders](shaders.md) |
| `panel.effect(Name, Shader)` | A full-screen shader effect, see [Shaders](shaders.md) |

All elements: `position`, `size`, `bounds`, `color`, `rotation`, `visible`, `show`, `hide`, `destroy`.

| Rectangles | |
| --- | --- |
| `radius(Value)` | Rounded corners |
| `border(Width, Color)` | An outline |
| `gradient(Start, End, Vertical)` | A two-colour gradient (square corners) |
| `shadow(Color, Blur, OffsetX, OffsetY)` | A soft drop shadow |

| Images | |
| --- | --- |
| `image(Image::Mod(Path))` | An image from the mod's compiled assets |
| `image(Image::Game(Path))` | Any game or engine texture by object path |
| `coords(Left, Top, Right, Bottom)` | Part of the image, from 0 to 1. Useful for sprite sheets |
| `pixelated(true)` | No smoothing, for pixel art |
| `color(Color)` | Tints the image |

| Text | |
| --- | --- |
| `text(Text)` | The text. `\n` starts a new line |
| `font(Font)` | `Font::Roboto`, `Font::Mono`, `Font::Game(Path)` or `Font::Mod(Path)` |
| `fontSize(Value)` | Size in units |
| `align(Horizontal, Vertical)` | `Align::Start`, `Center` or `End` inside the element |
| `textShadow(Color, X, Y)`, `outline(Color, Width)` | Shadow and outline |
| `textSize()` | The measured size of the text, after it has been drawn once |

## Interaction

```
let Button = Hud.rect("button").bounds(16.0, 90.0, 120.0, 36.0).radius(8.0);
Button.on(move |Event| match Event {
    UiEvent::HoverStart => { Button.color(Color::hex(0x2A3540)); }
    UiEvent::HoverEnd => { Button.color(Color::hex(0x161D24)); }
    UiEvent::Click(0) => science::info("clicked"),
    _ => {}
});
```

`on` makes an element interactive. Events: `HoverStart`, `HoverEnd`, `Press(Button)`, `Release(Button)`, `Click(Button)`, with buttons 0 left, 1 right, 2 middle. Only the topmost interactive element under the cursor receives events, and its clicks do not reach the game. `onClick` is a shortcut for left clicks. `isHovered()` reads the hover state.

## Mod images and fonts

Put PNG images and TTF or OTF fonts in the mod's `assets` folder. [Sciencify](sciencify.md) compiles them into the mod's `.sciasset` bundle: images are stored compressed and ready to upload, fonts are baked into glyph atlases at the sizes listed in `Science.toml`:

```
font_sizes = "16, 24, 32, 48"
```

Text is drawn from the nearest baked size, so list the sizes the mod uses. Refer to assets by their path inside `assets`, for example `Image::Mod("images/icon.png")` or `Font::Mod("fonts/title.ttf")`.

## Materials

`panel.material(Name, Path)` draws an existing game or engine material. `scalar(Name, Value)`, `vector(Name, Color)` and `textureParam(Name, Image)` set its parameters through a dynamic material instance. Only materials made for the screen canvas can be drawn. UI-domain materials (the kind used by the game's menus) are refused with a warning in the log, because drawing them on the canvas crashes the game.

For effects of your own, use a [shader](shaders.md) element instead: mods write their own pixel shaders in HLSL.

## Removing UI

`panel.destroy()` and `element.destroy()` remove UI and free its callbacks. `ui::clear()` removes everything the mod created. When a mod fails to load, its UI and its compiled images are removed.

## SCIENCE! uses it too

The console, the load error popups and the "mods are disabled" note are drawn with the UI-Manager, on layers 1000 and above, so they stay above mod UI.
