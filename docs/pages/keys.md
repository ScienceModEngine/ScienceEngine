# Keys and keybinds

SCIENCE! reads keyboard and mouse input from the game window before the game does. Mods can add keybinds, patch raw keys, and patch game actions.

Key names are Unreal key names: `A`, `F7`, `SpaceBar`, `LeftShift`, `Tilde`, `LeftMouseButton`, `MouseScrollUp`. The `Key` enum lists them.

## Keybinds

```
Science.keybind("SayHello", "F7", || science::info("hello"));
Science.keybind("Teleport", "Ctrl+Shift+T", || { ... });
Science.keybindIn(KeybindSection::Movement, "Dash", "LeftAlt", || { ... });
Science.keybindIn("Building tools", "Rotate", "R", || { ... });
```

The second value of `keybind` is the default chord.

### Sections and names

Keybinds show in the game's keybind settings. `keybind` puts them in a section named after the mod. `keybindIn` chooses the section:

| Section | Where it goes |
| --- | --- |
| `KeybindSection::Movement`, `Actions`, `Hotbar`, `Misc`, `Menus`, `UI`, `Vehicle` | Added to that existing game section, after its own keys |
| Any text | A new section with that heading. Keybinds with the same text share it |

The name shown in the menu comes from the keybind name: `SayHello` shows as "Say Hello". Names can also contain spaces.

### Changing keybinds

Every keybind appears in the game's own keybind settings (see above; the loader's own keybind is in a `SCIENCE!` section). Change it there like any other key. The game stores the change with its other key settings.

Keybinds can also be changed in `SCIENCE/Keybinds.ini` or with the `bind` console command. Entries are named `<mod identity>.<name>`. `None` leaves a keybind unbound.

```
[Keybinds]
SCIENCE!.OpenConsole=Tilde
science.title-test.SayHello=F7
```

The ini value is the keybind's default inside the game. A key set in the game's menu takes priority over it.

A keybind takes the key: the game does not see a key press that triggered a keybind. A chord fires when its key is pressed while its modifiers are held. Extra modifiers do not block it.

## Raw key patches

Key patches use the same modes as [events](events.md).

```
Science.removeKey(Key::F10);

Science.overrideKey(Key::Q, |Call| {
    if Call.pressed() {
        Call.setKey(Key::E);
    }
    Call.callOriginal();
});

Science.onKey(|Call| {
    science::info(&format!("{:?} {}", Call.key(), if Call.pressed() { "down" } else { "up" }));
});
```

`setKey` changes which key the game receives when `callOriginal()` runs. It works between keyboard keys.

## Game actions

The game binds named actions such as `Jump`, `Fire` and `InteractA` to keys. The player character receives them as events, so they are patched like events. The `Action` enum lists every action.

```
Science.removeAction(Action::Jump);

Science.extendAction(Action::Fire, |Call| {
    science::info(&format!("fire with {:?}", Call.key()));
});

Science.overrideAction(Action::InteractA, |Call| {
    if Call.pressed() {
        Call.callOriginal();
    }
});

Science.onAction(|Call| {
    science::info(&format!("{:?}", Call.action()));
});
```

`Call.key()` is the key that triggered the action. `Call.pressed()` is true while that key is down. `Call.setKey(Key)` changes the key reported to the game's handler.

## Seeing input

Run `keys on` in the console to log every key press and game action.
