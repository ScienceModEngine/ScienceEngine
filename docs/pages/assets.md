# Asset overrides

For every way to replace a game asset (textures, models, materials, sounds, data), see [Replacing game assets](replacing.md).

Mods can change the game's own assets: textures, models, animations, materials, sounds and blueprints. There are three ways, from simplest to most complete.

## Replacing a texture

To find a texture's path, see [Finding game assets](game-paths.md); for item, status and trait icons, see [Icons and images](icons.md).

A mod image can replace any game texture. Every material and widget that uses the texture then shows the mod's image instead:

```
fn register(Science: &Mod, Loading: &Loading) -> Result<(), String> {
    Science.replaceTexture("/Game/Textures/GUI/Icons/icon_discord", Image::Mod("images/my_icon.png"));
    Ok(())
}
```

The image comes from the mod's `assets` folder like any other mod image, so no game editor is needed. Register replacements in `Register` or `Start`. SCIENCE! swaps the texture's pixels as soon as the game loads it, or right away when it is already loaded. The new image may have a different size from the original.

## Changing an asset when it loads

`onAssetLoad` runs mod code each time a game asset is loaded, before the game uses it. Use it to adjust properties with the [engine API](engine.md): change a data table, a material parameter or a mesh setting.

```
Science.onAssetLoad("/Game/Blueprints/Widgets/MenuSystem/W_MainMenu_Initial.W_MainMenu_Initial_C", |Found| {
    science::info(&format!("{} loaded", Found.name()));
});
```

The path is the asset's package path, optionally followed by `.ObjectName`. It runs on the game thread, once for each loaded copy of the asset.

## Content packs

For models, animations and anything else, a mod ships cooked Unreal content: a `.pak` with its `.utoc` and `.ucas` files, made with the Abiotic Factor Mod Editor or Unreal Engine 5.4.

- An asset with the same path as a game asset replaces it.
- An asset with a new path is added and can be loaded by path.

Put the files in the mod's `content` folder:

```
my-mod/
  Science.toml
  content/
    MyMod-Windows.pak
    MyMod-Windows.utoc
    MyMod-Windows.ucas
```

Sciencify copies them into the build, the install and the package. `content = "content"` in `Science.toml` names the folder. SCIENCE! mounts each mod's content packs when the engine starts, before mods start, above the game's own content and in load order, so a later mod overrides an earlier one. Assets the game loaded before that point are not replaced; most game content, including maps, items and characters, loads later.

Content packs need the mod to be installed in its own folder (`SCIENCE/Mods/<mod>/`), which is what Sciencify does.
