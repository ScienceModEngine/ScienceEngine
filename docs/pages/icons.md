# Icons and images

Every icon the game shows is a texture: item icons in the inventory and the recipe list, status effect icons on the HUD, trait and PhD icons on the character screen. A mod can point any of them at one of the game's textures by its path, and some of them at its own PNG images. This page shows how each kind works and what is not possible yet.

Use the game's textures by path only. Never copy the game's image files into a mod.

| Icon | Game texture | Mod image |
| --- | --- | --- |
| Inventory and hotbar slots | `ItemDefinition::icon(Path)` | `iconImage(Path)` and `items::useIcon(Item, Path)` |
| Recipe list | the icon of the item it makes | `iconImage(Path)` |
| Status effects | `StatusDefinition::edit` on the `Icon` field | not yet, see below |
| Traits and PhDs | `TraitDefinition::icon(Path)` | not yet, see below |
| Mod UI | `Image::Game(Path)` | `Image::Mod(Path)` |
| One game texture, everywhere it is used | | `Science.replaceTexture(Target, Image::Mod(Path))` |

## Game textures and mod images

A game texture is named by its object path: the package path, a dot, then the object name, which is usually the last part of the package path again. Write the full path:

```
/Game/Textures/GUI/ItemIcons/itemicon_hammer.itemicon_hammer
```

Paths are written into rows as they are, without a check, so copy them exactly. The easiest way to get one right is to read it from a row that already shows the icon you want:

```
let ItemIcon = items::row("weapon_pipe").and_then(|Row| items::softPath(&Row, "InventoryIcon"));
let StatusIcon = status::row("Buff_WellFed").and_then(|Row| items::softPath(&Row, "Icon"));
```

A mod image is a PNG in the mod's `assets` folder, named by its path inside that folder, for example `icons/mallet.png` (see image files below). SCIENCE! turns it into a texture at run time, on players' machines only. That texture lives in memory, in `/Engine/Transient`, and has no file. The game's tables hold icons as paths that widgets load when they show them, and whether a widget finds a texture with no file depends on how it loads the path. So SCIENCE! does not count on the path where it matters most: it sets the image on those widgets itself.

## Item icons

An item's icon is the `InventoryIcon` field of its row in the item table. A new item made with `items::define(New, From)` keeps the icon of the item it copies until you change it. Item changes go in an `onTables` setup in a `Both` mod (see [items and recipes](items.md)).

### Game icons

```
items::define("mymod_mallet", "weapon_pipe")
    .map(|Item| Item.name("Mallet").icon("/Game/Textures/GUI/ItemIcons/itemicon_hammer.itemicon_hammer").register());
```

A game icon shows everywhere the item's icon is shown, with nothing else to do. The game's item icons are in `/Game/Textures/GUI/ItemIcons/`.

### Mod images

A mod image needs two calls:

```
use science::{Mod, items};

const MalletIcon: &str = "icons/mallet.png";

fn tables() {
    items::define("mymod_mallet", "weapon_pipe")
        .map(|Item| Item.name("Mallet").iconImage(MalletIcon).register());
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.onTables(tables);
    items::useIcon("mymod_mallet", MalletIcon);
    Ok(())
}
```

- `ItemDefinition::iconImage(Path)` builds a texture from the image, keeps it from the garbage collector and writes its path into `InventoryIcon`. Lists that look the path up in memory show it; the recipe list does.
- `items::useIcon(Item, Path)`, called once in `start`, does not depend on that path. Each time the game fills an inventory or hotbar slot (`W_InventoryItemSlot_C:UpdateSlot_UI`), SCIENCE! checks which item the slot holds and, for this item, sets the slot's icon to the image.

Each covers places the other does not, so use both. With only `useIcon`, the slots show the image but the recipe list shows the copied item's icon. With only `iconImage`, the slots depend on the path being found.

On a dedicated server no textures are built, so `iconImage` leaves the copied icon in the server's row. The server draws no icons, so this does no harm. If the image is not in the mod's bundle, the log says so and the row keeps the copied icon.

Other places that show item icons have not all been tested with mod images yet.

### Recipe list

The recipe list shows the icon of the item a recipe makes; a recipe has no icon of its own. Set the item's icon, and for a mod image use `iconImage` so the list shows it.

## Status effect icons

A status effect's icon is the `Icon` field of its row in `DT_BuffsDebuffs`, a path to a texture. The game's own status icons are in `/Game/Textures/GUI/` and its `Icons`, `SkillIcons` and `TraitIcons` folders. When a status appears on the HUD, the buff bar's icon widget (`W_HUD_BuffIcon`) loads the icon and draws it on a coloured circle. Two other fields of the row decide how it looks:

- `Severity` picks the circle: 0 positive (green), 1 minor (pale), 2 moderate (yellow), 3 severe (red).
- `BuffVisibility` decides where it shows: 0 on the HUD bar, 1 nowhere, 2 only in the inventory's health panel.

A status made with `status::define(New, From)` keeps the icon of the row it copies. `StatusDefinition` has no icon method; set the field with `edit`:

```
status::define("mymod_handy", "Buff_SteamPowered")
    .map(|Effect| Effect.name("Handy").edit(|Row| {
        Row.setAsset("Icon", "/Game/Textures/GUI/ItemIcons/itemicon_hammer.itemicon_hammer");
    }).register());
```

Any game texture works, an item icon too. Change the circle in the same `edit` with `Row.setNumber("Severity", 3.0)`. Like other table changes, this goes in an `onTables` setup in a `Both` mod (see [status effects](status.md)).

What does and does not work:

- A game texture path in `Icon` works like the game's own rows.
- A mod image as a status icon is not supported yet. `StatusDefinition` has no `iconImage`, and SCIENCE! has no run-time patch for the buff bar like `useIcon` is for slots. The buff bar loads its icon in the background, and whether that load finds a texture with no file has not been tested.
- What works today: point the status at a game texture and replace that texture with your image using `replaceTexture` (below). This changes the texture everywhere the game uses it, so pick one the game uses in few places. Or draw your own indicator with the [UI-Manager](ui.md).

## Trait and PhD icons

The character screen shows the `TraitIcon` field of a trait's row in `DT_Traits`, or a PhD's row in `DT_PhDs`. `TraitDefinition::icon(Path)` sets it to a game texture:

```
character::defineTrait("mymod_trait_nightshift", "Trait_Strong")
    .map(|Trait| Trait.name("Night Shift").icon("/Game/Textures/GUI/TraitIcons/traiticon_nightowl.traiticon_nightowl").register());
```

The game's trait icons are in `/Game/Textures/GUI/TraitIcons/`. A trait's effect is a separate status row with its own `Icon`, used wherever that status shows (see [players](players.md) for traits).

There is no mod image version for traits yet, and no run-time patch for the character screen. Passing the path of a texture made with `render::imageTexture` has not been tested. For now use a game texture, or replace one with `replaceTexture`.

## Images in mod UI

The [UI-Manager](ui.md) draws both kinds directly, with no table in between, so mod images always work there:

```
use science::ui::{self, Image};

let Badge = ui::panel("badge").size(136.0, 64.0);
Badge.image("mallet", Image::Mod("icons/mallet.png")).bounds(0.0, 0.0, 64.0, 64.0);
Badge.image("hammer", Image::Game("/Game/Textures/GUI/ItemIcons/itemicon_hammer.itemicon_hammer")).bounds(72.0, 0.0, 64.0, 64.0);
Badge.show();
```

- `coords(Left, Top, Right, Bottom)` draws part of an image (sprite sheets), `pixelated(true)` turns smoothing off for pixel art, `color(Color)` tints it.
- Material elements take images with `textureParam(Name, Image)`, shader elements with `texture(Index, Image)`, and materials on models in the world with `MaterialInstance::texture(Name, Texture::Mod(Path))` (see [shaders](shaders.md)).
- `render::imageTexture(Image)` gives the texture object itself, for game functions that take a texture, such as a widget's `SetBrushFromTexture`; this is what `useIcon` does. It gives `None` on a dedicated server and during the loader phase. SCIENCE! keeps the texture alive and builds it again if the engine frees it, so call `imageTexture` each time you need it instead of storing the object.

## Replacing a game texture

`Science.replaceTexture(Target, Image::Mod(Path))` swaps the pixels of one game texture for a mod image. Every widget and material that uses the texture then shows the image, wherever the game draws it: slots, the buff bar, the character screen, the world.

```
use science::Mod;
use science::ui::Image;

fn start(Science: &Mod) -> Result<(), String> {
    Science.replaceTexture("/Game/Textures/GUI/ItemIcons/itemicon_hammer", Image::Mod("icons/hammer.png"));
    Ok(())
}
```

- Call it in `Register` or `Start`. SCIENCE! swaps the texture when the game loads it, or right away when it is already loaded, and again each time the game loads it anew.
- The replacement must be a mod image: `Image::Game` is refused with a warning in the log. The target must be a 2D texture.
- The image may have a different size from the original.
- It runs on players' machines only; on a dedicated server it does nothing.

See [asset overrides](assets.md) for the other ways to change the game's assets.

## Image files

Put images in the mod's `assets` folder, in any subfolder. [Sciencify](sciencify.md) compiles every `.png` file into the mod's `.sciasset` bundle when it builds the mod. In code an image is named by its path inside `assets`, with forward slashes and the extension: `icons/mallet.png`. Letter case does not matter.

- Only PNG files become images. Sciencify stores files with other extensions (JPEG, BMP, TGA, DDS) as plain bytes: the mod can read them with `science::assetBytes`, but using one as an image fails with a warning in the log. Convert them to PNG.
- Every kind of PNG is accepted: colour, grey or palette, with or without alpha, 8 or 16 bits per channel. Images are stored as 8-bit colour with alpha, so 16-bit images lose their extra precision. Only the first frame of an animated PNG is used.
- A PNG that cannot be read stops the build with its file name and the reason.
- There is no size limit and no power-of-two rule.

### Sizes

The texture SCIENCE! builds from an image has one level of detail (no mipmaps), so an image drawn much smaller than it is can look rough. It is kept in memory uncompressed, 4 bytes a pixel: 256 KB for a 256 by 256 icon. Make icons square and close to the size they are drawn at:

| Use | Size |
| --- | --- |
| Item icons | 256 by 256 pixels, the size of the game's own item icons |
| Status, trait and PhD icons (through `replaceTexture`) | square, 128 to 256 pixels |
| UI images | about the size they are drawn at, in UI units |

`useIcon` puts the image in the slot's icon without matching the image's own size, so use a square image, like the game's icons.

### Transparency

The alpha channel is kept. Draw icons on a transparent background, so the slot, the circle behind a status icon or your panel shows through. A PNG without alpha is fully opaque.

Images are smoothed when they are drawn bigger or smaller (UI images with `pixelated(true)` are not), and smoothing mixes the colour of fully transparent pixels into the edges. If an icon gets a dark or light rim, give its transparent pixels the colour of the nearby edge; many image editors call this alpha bleeding.
