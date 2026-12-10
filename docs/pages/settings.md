# Game settings

Mods can add sliders and checkboxes to the game's own settings pages. Values are kept in console variables and saved in `SCIENCE/ModSettings.ini`.

```
use science::{Setting, SettingsPage};

Science.addSetting(
    Setting::slider(SettingsPage::Audio, "ChimeVolume", "Chime volume")
        .range(0.0, 100.0)
        .initial(40.0)
        .step(5.0)
        .description("Volume of the chime."),
);

Science.addSetting(
    Setting::checkbox(SettingsPage::Gameplay, "Greeting", "Greeting")
        .on(true)
        .section("Gameplay"),
);
```

| Builder | Sets |
| --- | --- |
| `Setting::slider(Page, Name, Label)` | A slider. Defaults: range 0 to 100, initial 50, step 1 |
| `Setting::checkbox(Page, Name, Label)` | A checkbox. Default off |
| `.range(Min, Max)`, `.initial(Value)`, `.step(Value)` | Slider limits and start value |
| `.on(Bool)` | Checkbox start value |
| `.description(Text)` | The text the game shows for the setting |
| `.section(Text)` | The heading. An existing heading on that page (for example `Gameplay` or `Audio`) adds to it; other text makes a new one. Default: the mod's name |

Pages: `SettingsPage::Audio`, `Gameplay`, `Video`, `Controls`, `Accessibility`. Names are letters, digits and `_`.

## Reading values

```
let Volume = science::setting("ChimeVolume");
let Greeting = science::settingOn("Greeting");

Science.onSetting("ChimeVolume", |Value| {
    science::info(&format!("chime volume is now {Value}"));
});
```

A checkbox reads as 0 or 1. `onSetting` runs on the game thread shortly after the player changes the value.

The console variable is named `Mod.<identity>.<name>`. Changes made in the menu are saved when the game applies them and come back on the next start.
