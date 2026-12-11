# Interactable structures

`science::interact` puts things in the world that players use with the interact key, like the game's own buttons: the prompt shows the structure's name, it outlines when looked at, and pressing it runs your code on the server.

```
use science::interact;
use science::world::Transform;

interact::define("mymod.alarm", "Alarm button")
    .model("models/alarm.obj")
    .onPress(|Who, Alarm| {
        science::info(&format!("{} pressed {:?}", Who.name(), Alarm.location()));
    })
    .register();

interact::place("mymod.alarm", Transform::at([0.0, 0.0, 100.0]).rotated(0.0, 90.0, 0.0));
```

Call `define(...).register()` in `start` on every machine (a `Both` mod), and `place` on the server. Placed structures appear for every player, also those who join later.

| Call | Does |
| --- | --- |
| `interact::define(Key, Name)` | a new kind of structure; `Name` is the prompt title |
| `.model(Path)` | its model: a model file in the mod ([custom models](models.md)) or a game or engine mesh path; without it, the game's wall button |
| `.material(Path)`, `.scale(Scale)`, `.light(On)` | its material, size, and whether the button light glows |
| `.onPress(\|Player, Structure\| ...)` | what pressing it does, on the server; presses closer than 0.4 s apart count once |
| `interact::place(Key, Transform)` | puts one in the world (server); the front of the model faces the transform's +X |
| `interact::placed(Key)`, `remove(Structure)`, `removeAll(Key)` | the placed ones of a kind, and taking them away |
| `interact::keyOf(Actor)`, `press(Player, Structure)` | which kind an actor is, and pressing one from code |

Structures are hosted by the game's own button class (`Button_Generic_C`), so the game's interaction, prompt, outline and range all work as usual. They are not saved with the world: place them again when the map loads (`onMapLoad` on the server).

The debug plate's test consoles are interactable structures (`mods/debug-plate/src/buttons.rs`).
