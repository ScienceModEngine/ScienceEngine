# Sandbox settings

`science::sandbox` adds world settings to the game's sandbox page and reads them back. A setting a mod registers is shown next to the game's own, saved in the world's `SandboxSettings.ini` by the game, and sent to every player in the world.

```
use science::sandbox::{self, Setting};

fn setup() {
    Setting::number("DebugPlateCubeHealth", "Debug Cube Health", 300, 10, 5000)
        .describe("How much damage the breakable cube takes before it breaks.")
        .section("Debug Plate")
        .register();
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.onTables(setup);
    Ok(())
}

let Health = sandbox::getInt("DebugPlateCubeHealth");
```

Register settings in an `onTables` setup ([data tables](tables.md)): the settings are rows of the game's `DT_SandboxOptions` table, which the game reloads from disk when a map loads. Register them in a `Both` mod, so the server knows the setting when it reads the world's file and players see it on the page.

## Kinds

| Call | Shown as | Stored as |
| --- | --- | --- |
| `Setting::toggle(Key, Name, Default)` | a checkbox | `True` / `False` |
| `Setting::number(Key, Name, Default, Min, Max)` | a slider of whole numbers | a whole number |
| `Setting::slider(Key, Name, Default, Min, Max, Step)` | a slider with decimals | a decimal number |
| `Setting::choice(Key, Name, Default, Labels)` | a drop-down list | the index of the choice, from 0 |
| `Setting::valueChoice(Key, Name, Default, [(Label, Value)])` | a drop-down list | the chosen value |

The key is the setting's name in `SandboxSettings.ini`; make it unique, for example by starting it with the mod's name. Then:

- `describe(Text)`: the text shown when the setting is selected.
- `section(Heading)`: the heading it is listed under. The default is `Mods`; `World`, `Player` and `Enemy` are the game's own headings.
- `ruleset(Ruleset)`: how much changing it from the default modifies the game (`Normal`, `NonStandard`, `ExtremelyModified`, `Modded`), which the game shows for the world. The default is `Normal`.

## Reading and changing values

| Call | Does |
| --- | --- |
| `sandbox::get(Key)` | the world's value as text, or the setting's default when no world is loaded |
| `sandbox::getBool`, `getInt`, `getFloat` | the same, converted |
| `sandbox::values()` | every value the world holds, as `(Key, Value)` pairs |
| `sandbox::set(Key, Value)`, `setBool`, `setInt`, `setFloat` | server: changes the value for this session and sends it to the players |
| `sandbox::keys()`, `exists(Key)`, `option(Key)`, `defaultOf(Key)` | the settings the game knows, including the game's own |

These work for the game's own settings too, for example `sandbox::getInt("BaseInventorySize")`.

`set` changes the running world only. The game saves the file when the settings are changed on the sandbox page. Parts of the game read some settings only when a player spawns, so a changed value may only apply after that.

When a world starts, the game merges the saved file with the settings it knows. SCIENCE! runs mod table setups just before that merge, so a mod's saved values are kept even when the table was reloaded during the map load.
