# Files in your mod

A mod can carry its own files: images, fonts, shaders, models and any other data. They go in the mod's `assets` folder. [Sciencify](sciencify.md) compiles that folder into one file, `<mod>.sciasset`, next to the mod's DLL. When the game runs, the mod reads its files from that bundle by path.

## The assets folder

```
my-mod/
  Science.toml
  Cargo.toml
  src/lib.rs
  assets/
    images/icon.png
    fonts/title.ttf
    shaders/glow.hlsl
    models/crate.obj
    data/names.txt
  content/
    MyMod-Windows.pak
    MyMod-Windows.utoc
    MyMod-Windows.ucas
```

`assets = "assets"` in `Science.toml` names the folder. Every file in it and in its subfolders is packed, except the `README.txt` at the top that `sciencify new` writes. Keep working files such as `.psd`, `.blend` or `.kra` outside `assets`, or they are packed too.

## What Sciencify does with each file

`sciencify build`, `install` and `package` look at each file's extension:

| Extension | Becomes | Used with |
| --- | --- | --- |
| `.png` | Pixels ready for a texture, compressed | `Image::Mod`, `render::imageTexture`, `Texture::Mod`, `replaceTexture` |
| `.ttf`, `.otf` | Glyph atlases, one per size in `font_sizes` | `Font::Mod` |
| `.hlsl` | Shader source, kept as text (must be UTF-8). SCIENCE! compiles it when the mod loads | `panel.shader`, `panel.effect`, `ui::shaderTexture` |
| `.gltf`, `.glb` | An animated model: mesh, skin weights, skeleton and clips, compiled to a compact form (a `.gltf` may use `.bin` files next to it) | `skinned::spawn`, see [animated models](models.md#animated-models) |
| anything else | Kept as it is | `science::assetBytes`, `models::load` for `.obj` |

The build report counts them, for example `3 asset(s): 1 image(s), 1 font(s), 1 shader(s), 41.2 KB`. A PNG or font that can't be read, or a shader that isn't UTF-8, stops the build with the file's name and the reason.

Images: any PNG works (colour, grey, with or without alpha, palette). 16-bit channels are reduced to 8. Only PNG is converted: a `.jpg` is packed as plain bytes and can't be shown as an image.

Fonts: each size listed in `Science.toml` gets its own atlas.

```
font_sizes = "16, 24, 32, 48"
```

Sizes from 4 to 256 are accepted. Without the line, or with no valid size, Sciencify bakes 16, 24, 32, 48 and 64. The baked characters are printable ASCII and Latin-1 (accented letters such as é, ü and ñ); any other character, such as €, Cyrillic, Chinese or emoji, is drawn as `?`.

## The bundle format

A `.sciasset` file starts with the 8-byte tag `SCIASSET`, the format version (1) and the number of files, all little-endian. Then comes one index entry per file: the length and text of its path, a 64-bit FNV-1a hash of its stored bytes, its offset from the start of the file and its size. The file data follows. Images are stored as the tag `SCIIMG01`, the width, the height and zlib-compressed BGRA pixels. Fonts are stored as `SCIFNT01` and, for each size, its line metrics, a glyph table and a zlib-compressed atlas. A `.scimod` package uses the same layout with the tag `SCIMOD01`.

## Content packs

The `content` folder is not part of the bundle. It holds cooked Unreal content (a `.pak` with its `.utoc` and `.ucas`), made with the Abiotic Factor Mod Editor or Unreal Engine 5.4. Sciencify copies those files as they are into `dist/<mod>/content/`, the install and the package. Only files directly in the folder are copied, not subfolders. `content = "content"` in `Science.toml` names the folder. See [Asset overrides](assets.md) for what packs can do.

## Reading your files

Every call takes the file's path inside `assets`, such as `images/icon.png`.

### Images

```
use science::ui::{self, Image};

let Hud = ui::panel("hud").size(200.0, 200.0);
Hud.image("icon", Image::Mod("images/icon.png")).bounds(0.0, 0.0, 64.0, 64.0);
Hud.show();
```

`pixelated(true)` turns smoothing off for pixel art. See the [UI-Manager](ui.md).

To give an image to the game, for a material, a widget or anything else that takes a texture, use `render::imageTexture` or `Texture::Mod`:

```
use science::render::{self, Material, Texture};
use science::ui::Image;

let Logo = render::imageTexture(Image::Mod("images/logo.png")).ok_or("images/logo.png is missing")?;
let Screen = Material::find("/Engine/EngineMaterials/Widget3DPassThrough_Opaque.Widget3DPassThrough_Opaque").and_then(|Base| Base.instance());
if let Some(Screen) = Screen {
    Screen.texture("SlateUI", Texture::Object(Logo));
}
```

SCIENCE! builds each texture once and keeps it; later calls return the same texture. Textures can be made from `Start` on, on players' machines. On the dedicated server, which draws nothing, `imageTexture` returns `None`.

Items take a mod image by path: `ItemDefinition::iconImage(Path)` and `items::useIcon(Item, Path)` (see [Custom models](models.md)). `Science.replaceTexture(GamePath, Image::Mod(Path))` shows a mod image in place of a game texture (see [Asset overrides](assets.md)).

### Fonts

```
use science::ui::{self, Font};

let Banner = ui::panel("banner").size(600.0, 80.0);
Banner.text("title", "Containment breach").font(Font::Mod("fonts/title.ttf")).fontSize(32.0).bounds(0.0, 0.0, 600.0, 80.0);
Banner.show();
```

Text is drawn from the smallest baked size that is at least about as big as the text on screen, scaled down to fit. Text bigger than the largest baked size is scaled up and looks soft. Baked sizes are screen pixels, while `fontSize` is in UI units (pixels on a 1080 pixel tall screen): 32 units are 32 pixels at 1080p and about 43 at 1440p. Bake the sizes your text needs at the resolutions people play at.

### Shaders

```
use science::ui;

let Glow = ui::panel("glow").size(300.0, 300.0);
Glow.shader("glow", "shaders/glow.hlsl").bounds(0.0, 0.0, 300.0, 300.0);
Glow.show();
```

Every `.hlsl` file in the bundle is compiled while the mod registers, on players' machines only. See [Shaders](shaders.md) for writing them.

Each file is compiled on its own, so `#include` does not work. To share code between shaders, give the shared parts another extension, such as `.hlsli` (packed as plain bytes and not compiled), and join them in `Register`:

```
fn register(_Science: &Mod, Loading: &Loading) -> Result<(), String> {
    let Common = science::assetBytes("shaders/common.hlsli").ok_or("shaders/common.hlsli is missing")?;
    let Body = science::assetBytes("shaders/glow.hlsli").ok_or("shaders/glow.hlsli is missing")?;
    Loading.shader("glow", &format!("{}\n{}", String::from_utf8_lossy(&Common), String::from_utf8_lossy(&Body)));
    Ok(())
}
```

Then use the name instead of a path: `Glow.shader("glow", "glow")`.

### Models

```
use science::models::{self, ObjOptions};
use science::world::{self, Transform};

let Crate = models::load("models/crate.obj", ObjOptions::default(), None).ok_or("models/crate.obj is missing")?;
world::meshActor(&Crate.path(), Transform::at([0.0, 0.0, 300.0]));
```

Models are OBJ files. `models::load` builds the mesh once and returns the same mesh after that. Build models in an `onTables` setup or later. See [Custom models](models.md).

### Any file as bytes

```
let Names = science::assetBytes("data/names.txt").map(|Bytes| String::from_utf8_lossy(&Bytes).into_owned()).unwrap_or_default();
for Name in Names.lines() {
    science::info(Name);
}
```

`science::assetBytes(Path)` returns a copy of the file's bytes, or `None` when the path is not in the bundle. It works from `Register` on, on every side, including the dedicated server. For `.png`, `.ttf` and `.otf` files it returns the compiled form described above, not the original file.

## Paths and names

- Paths are relative to `assets` and use forward slashes: `images/icon.png`, not `assets/images/icon.png` or `images\icon.png`.
- Include the extension. It is how Sciencify knows what the file is.
- Lookups ignore case, so `Images/Icon.PNG` finds `images/icon.png`. Two files whose paths differ only in case clash; name them differently.
- Group files by kind (`images`, `icons`, `fonts`, `shaders`, `models`, `data`) and keep names lowercase with `_` or `-`.
- Keep paths in constants, such as `const KnifeIcon: &str = "icons/cube_knife.png";`, so a typo shows up in one place.
- A mod reads only its own bundle. Two mods can both have an `images/icon.png`.
- The game reads the bundle when the mod loads. After changing a file, run `sciencify install` again and restart the game.

## Sizes

- The whole bundle is loaded into memory when the mod loads and stays there. A raw file costs its full size.
- In the bundle, images and font atlases are compressed; other files are stored as they are. Compress big data files yourself.
- A loaded image takes 4 bytes per pixel: 1024 by 1024 pixels is 4 MB, 2048 by 2048 is 16 MB. Make images about the size they are drawn at.
- Every font size is another atlas 512 pixels wide. List the sizes you use, not every size.

## When a file is missing

A missing file never stops a mod from loading.

| Kind | What happens |
| --- | --- |
| Image | The log warns once that the image is not in the mod's `.sciasset` bundle. The element draws nothing, `render::imageTexture` returns `None`, and `replaceTexture` leaves the game's texture as it was. The same warning appears for a file that is in the bundle but is not a PNG |
| Font | The log warns once; text in that font draws nothing |
| Shader | The element draws nothing. A shader that does not compile is reported with its file, line and column |
| Model | `models::load` returns `None` |
| Other files | `science::assetBytes` returns `None` |

Without a `.sciasset` file next to the DLL, every lookup behaves as missing. A bundle that can't be read is reported in the log.

## Game files vs your files

- Game assets are used by path, from each player's own copy of the game: `Image::Game`, `Font::Game`, `Material::find`, `sound::play`, `effects::spawn`, item mesh and icon paths. Nothing is copied. [Finding game assets](game-paths.md) shows how to find the paths.
- Never put the game's files in `assets` or `content`: no textures, sounds, models or fonts taken from its packages, and no edited versions of them. They belong to Deep Field Games; a mod changes how the game uses them, it does not ship them.
- Your files are your own: made by you, or under a licence that lets you share them. Check a font's licence before you ship it.
- To change how a game asset looks, put your own file at its path with `replaceTexture` or a content pack.
