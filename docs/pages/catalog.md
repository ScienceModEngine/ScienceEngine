# Catalog

The catalog is a set of enums in the `science` crate with ready-made targets. Each value can be passed wherever a target is expected.

## Title screen buttons

`TitleButton` covers the buttons on the first title screen menu.

| Value | Button |
| --- | --- |
| `Play` | Play |
| `Settings` | Settings |
| `Mods` | Mods |
| `Credits` | Credits |
| `Feedback` | Leave feedback |
| `ReportBug` | Report a bug |
| `Tutorial` | Tutorial |
| `Quit` | Quit |
| `Discord`, `Instagram`, `Reddit`, `TikTok`, `Twitter`, `Youtube` | Social links |

```
Science.removeEvent(TitleButton::Quit);
Science.overrideEvent(TitleButton::Play, |Call| { ... });
```

`TitleButton::Quit.target()` returns the pattern behind a value.

## Actions

`Action` has one value per input action in the game's input settings, for example `Jump`, `Fire`, `AltFire`, `InteractA`, `InteractB`, `Inventory`, `Crouch`, `Sprint`, `Flashlight`, `HotbarSlot1` to `HotbarSlot10`, `ReloadWeapon` and `TextChat`. `Action::All` lists them. See [Keys and keybinds](keys.md).

## Keybind sections

`KeybindSection` names the sections of the game's keybind settings: `Movement`, `Actions`, `Hotbar`, `Misc`, `Menus`, `UI`, `Vehicle`. Pass one to `keybindIn` to add a keybind to that section. See [Keys and keybinds](keys.md).

## Keys

`Key` has one value per supported key, named as in Unreal. `Key::fromName("F7")` converts from text. `Key::All` lists them.

## Adding to the catalog

Find the event with `watch` in the console, then add a value and its pattern to `crates/science/src/game.rs`. Use `*` for the numbered part of generated names (`K2Node_ComponentBoundEvent_3` becomes `K2Node_ComponentBoundEvent_*`) so the pattern survives game updates.
