# Sounds: game, custom and replaced

This guide shows how a mod plays the game's sounds, gives game features a different sound, brings its own sounds and replaces a game sound everywhere. The calls are listed on [Sound](sound.md).

## Sound assets

Every sound in the game is an asset with a path, most of them under `/Game/Audio/`. A path is the folder, the asset's name, a dot and the name again: `/Game/Audio/UI/ui_error_generic.ui_error_generic`.

There are two kinds, and every `sound::` call takes either:

- A **sound wave** is one recording.
- A **sound cue** is a small graph that plays waves. It can pick one at random, vary pitch and volume a little each time, or loop. Cue names usually end in `_Cue`.

Both carry two settings that decide how they sound in game:

- **Attenuation**: how the sound fades with distance. A sound without it, played at a point, is heard at full volume wherever the player is.
- **Sound class**: which volume slider of the game's audio settings applies. The game's classes are in `/Game/Audio/`: `Abiotic_SFX`, `Abiotic_Music`, `Abiotic_Ambient` and a few more.

Some of the game's sounds:

| Path | Kind | What it is |
| --- | --- | --- |
| `/Game/Audio/UI/ui_error_generic.ui_error_generic` | wave | a short error beep, no attenuation |
| `/Game/Audio/UI/ui_error_generic_Cue.ui_error_generic_Cue` | cue | the same beep at half volume, fading with distance (`Att_DoorSound`) |
| `/Game/Audio/Deployables/break_furniture_Cue.break_furniture_Cue` | cue | `sound::BreakSound`: one of six crashes at random with a slightly varied pitch, heard close by (`Att_NearbySound`) |
| `/Game/Audio/Environment/Glass/glass_break_Cue.glass_break_Cue` | cue | `sound::GlassBreakSound`, the sound of the game's generic breakable |
| `/Game/Audio/UI/Crafting/crafting_finish_Cue.crafting_finish_Cue` | cue | `sound::CraftedSound` |
| `/Game/Audio/Guns/LMG/LMG_Fire_Cue.LMG_Fire_Cue` | cue | a machine gun shot with a gunshot attenuation |
| `/Game/Audio/Environment/Electricity/s_electricity_wire_loop_Cue.s_electricity_wire_loop_Cue` | cue | a buzzing wire that loops until stopped; `sound::duration` gives 10000 seconds for loops |
| `/Game/Audio/Music/Music_ABF_MainMenu.Music_ABF_MainMenu` | wave | the title screen music, looping, in `Abiotic_Music` |

## Finding a sound's path

- The constants in `science::sound`: `BreakSound`, `GlassBreakSound` and `CraftedSound`.
- Read it from where the game keeps it. Rows and actors hold their sounds in fields, and an object's `path()` gives the path to play:

```
Science.keybind("PistolSound", "F7", || {
    if let Some(Weapon) = items::row("pistol_security").and_then(|Row| Row.field("WeaponData"))
        && let Some(Fire) = Weapon.getObject("FireSound")
    {
        science::info(&format!("the pistol plays {}", Fire.path()));
    }
});
```

- Log the sounds that events carry. The game's random world sounds reach every player through `Broadcast_PlaySoundAtLocation` and `Broadcast_PlaySound2D` (`watch Broadcast_PlaySound` in the [console](console.md) shows when they run):

```
Science.extendEvent("*:Broadcast_PlaySound*", |Call| {
    if let Some(Address) = Call.param::<usize>("Sound").filter(|Address| *Address != 0) {
        science::info(&format!("{} played {}", Call.target(), Object(Address).path()));
    }
});
```

- Browse the game's packed content with an Unreal asset viewer. Looking is fine; never copy the game's files into a mod.

## Playing a game sound

| You want | Call |
| --- | --- |
| a sound at a point, heard by players nearby | `sound::play(Path, Location)` |
| a sound without a position: interface, music, stings | `sound::play2D(Path)` |
| a sound that follows an actor or component | `sound::attach(Path, Target, Socket)`; `Socket` may be empty |
| to change or stop it later | `sound::spawn` or `sound::spawn2D`, which return a `Sound`, like `attach` |

`play2D` marks the sound as an interface sound, so it keeps playing while the game is paused. An attached sound stops when its actor is destroyed. A sound from `spawn2D` stops when the map changes.

The calls return `false` or `None` when the path does not load or no map is loaded. At mod `Start` there is no map yet, so play sounds from game events, keys or patches.

A `Sound` controls a sound while it plays:

```
let Hum = sound::attach("/Game/Audio/Environment/Electricity/s_electricity_wire_loop_Cue.s_electricity_wire_loop_Cue", Target, "");
if let Some(Hum) = Hum {
    Hum.setPitch(1.5);
    Hum.fadeOut(3.0, 0.0);
}
```

- `stop()` ends it at once. `fadeOut(Seconds, Level)` lowers it to `Level` over `Seconds`, then stops it.
- `fadeIn(Seconds, Level)` plays it from the start, rising to `Level`.
- `setVolume` and `setPitch` are multipliers (1.0 leaves it as it is) and apply at once.
- `pause(true)` holds it and `pause(false)` resumes it. `isPlaying()` tells whether it plays.

Spawned sounds remove themselves when they end, after `stop` and after a finished `fadeOut`. A `Sound` points straight at the game's object, so stop using it then: a handle used after its sound is gone can crash the game. Keep handles for sounds you end yourself, such as loops and music, and use `play` for one-shot sounds.

A sound played at a point fades with the attenuation of its asset; the calls have no attenuation of their own. Pick a sound with the range you need.

## Which machine plays it

A sound plays only on the machine that starts it, for the player of that machine. A dedicated server has no audio, so a sound played there is heard by nobody. What to call depends on where your code runs:

| Your code runs | For example | So that players hear it |
| --- | --- | --- |
| on one player's game | keybinds, the UI, any `Client` mod | play it there; only that player hears it |
| on every machine | NPC `onSpawn` and `onDeath`, `OnRep_` events | play it there; each player hears it once |
| on the server | `guns::onFire`, NPC `onDamage`, `onJoin`, `onSave` | `sound::broadcast`, or a message to every player |

`net::mode()` and `net::isServer()` tell where code runs ([Networking](network.md)). In singleplayer and on a host, the server is also a player's game, so `broadcast` and messages reach that player too.

### From the server with `sound::broadcast`

```
guns::onFire(Science, |Fire| {
    sound::broadcast(sound::GlassBreakSound, Fire.Shooter.position());
});
```

`broadcast` uses the game's own multicast on the game state (the one `effects::broadcast` uses), so every player hears the sound at that point. The game carries it, so for the game's own sounds players do not need the mod: a `Server` mod can do this. It works only on the server; on a player's game it logs a warning and returns `false`. `effects::broadcast(Path, Location, Some(Sound))` plays a sound with an effect.

### From the server with a message

For a sound without a position, one that needs a `Sound` handle, or one only some players should hear, send a [message](network.md) and play the sound on each player's game, in a `Both` mod:

```
let Saved = Science.channel("saved");
Saved.onClient(|_| {
    sound::play2D(sound::CraftedSound);
});
Science.onSave(move |_| {
    Saved.toEveryone(b"saved");
});
```

`toClient(Player, Data)` reaches one player. To play the sound at a point, put the position in the message bytes.

### On every machine

Some hooks already run on the server and on every player's game. Play the sound there with `sound::play`; no broadcast is needed:

```
Entity::of("Pest")
    .onDeath(|Pest| {
        sound::play(sound::GlassBreakSound, Pest.location());
    })
    .register();
```

### The mod's side

- `Client`: plays and changes sounds for its own player only.
- `Server`: can broadcast the game's own sounds; players do not need the mod.
- `Both`: needed when a sound comes from the mod's content pack (every player needs the pack), or when the server and the players must agree, as with a gun's fire sound.

## Giving game features a different sound

Most game sounds are played from a field: a row of a data table or a property of an actor. Point the field at another sound and the game plays that one, with its own timing and its own network handling.

### In rows

A gun's shot is the `FireSound` field of its item row's `WeaponData`. `guns::fireSound` sets it:

```
Science.onTables(|| {
    guns::edit("pistol_security").map(|Gun| Gun.fireSound("/Game/Audio/Guns/LMG/LMG_Fire_Cue.LMG_Fire_Cue").register());
});
```

The shooter hears the `FireSound` of the row on their own game. Other players hear the sound the server sends with the shot, from the server's row. Make the change in a `Both` mod so they are the same.

Other sound fields are set with `setAsset(Field, Path)` on the row inside `edit`, `weapon` or `equipment` ([Items](items.md)), for example `InventoryPlaceSound` in an item's `EquipmentData`. `setAsset` fills both direct and soft references. Row changes belong in `onTables` ([Data tables](tables.md)): the game reloads its tables from disk, and the setup runs again each time.

### On actors

The game's breakables (`Abiotic_GenericDestructible_BP`) play their `BreakSFX` property when they break; the default is `glass_break_Cue`. They play it from `OnRep_Broken`, which runs on the server and on every player's game, so an override can change the sound first:

```
Science.overrideEvent("Abiotic_GenericDestructible_BP_C:OnRep_Broken", |Call| {
    if let (Some(Breakable), Some(Crash)) = (Call.object(), sound::asset(sound::BreakSound)) {
        Breakable.set::<usize>("BreakSFX", Crash.address());
    }
    Call.callOriginal();
});
```

Properties like `BreakSFX` are not replicated, and each machine plays the break itself, so the change must run on each machine: a `Both` mod, or a `Client` mod if only your own game should change. The `debug-plate` test mod (`mods/debug-plate`) sets its cube's `BreakSFX` when the cube is spawned on the server and in `ReceiveBeginPlay` on each player's game. `BreakSFX` can also be set in the closure of `world::spawnWith`.

### In events that carry a sound

Some events pass the sound as a parameter. The game's random world sounds (distant roars, rumbles and screams) arrive on each player's game as `Abiotic_Survival_GameState_C:Broadcast_PlaySoundAtLocation(Sound, Location, LoudAmbientSound)`. An override swaps the sound before the game plays it:

```
Science.overrideEvent("Abiotic_Survival_GameState_C:Broadcast_PlaySoundAtLocation", |Call| {
    if let Some(Crash) = sound::asset(sound::BreakSound) {
        Call.setParam::<usize>("Sound", Crash.address());
    }
    Call.callOriginal();
});
```

`Science.removeEvent` on the same target silences them. The parameter's type matters: `Broadcast_PlaySound2D` takes only sound cues. `params <event>` in the console lists an event's parameters.

## Your own sound files

### Plain files: not yet

SCIENCE! cannot play a `.wav` or `.ogg` file yet. Sciencify packs every file of a mod's `assets` folder into its bundle, so an audio file there is shipped unchanged, but nothing reads it: the `sound::` calls take the path of a sound asset the engine can load, not a file. Custom sounds from plain files are [planned](index.md).

### Cooked sounds in a content pack

What works today is a [content pack](assets.md) with sound assets cooked by Unreal Engine 5.4, the game's engine version.

1. Make an Unreal Engine 5.4 project named `AbioticFactor`, like the game, so the cooked paths match. Import your `.wav` files into a folder of your own, for example `Content/Mods/MyMod/Sounds/`. In game that is `/Game/Mods/MyMod/Sounds/`; the game has no `Mods` folder, so your paths cannot clash with its own.
2. Make a sound cue where you want variation or a loop. For sounds played at a point, set the Attenuation Settings to an attenuation asset of your own, or the sound is heard at full volume everywhere. Use mono recordings for sounds in the world.
3. Cook and package for Windows. The game uses IoStore, so you need the `.pak`, `.utoc` and `.ucas` that hold only your assets; a chunk of their own (a Primary Asset Label) is the usual way. Put the three files in the mod's `content` folder.
4. Play the sounds by path, like the game's:

```
sound::play("/Game/Mods/MyMod/Sounds/Alarm_Cue.Alarm_Cue", Location);
```

### Sound class and volume

The game's volume sliders work through its sound classes. A sound without a class does not follow them, not even the master volume. Do not put a copy of a game sound class in your pack: at the same path it would replace the game's own. Set the class when your sound loads instead:

```
Science.onAssetLoad("/Game/Mods/MyMod/Sounds/Alarm_Cue.Alarm_Cue", |Found| {
    if let Some(Effects) = Object::load("/Script/Engine.SoundClass", "/Game/Audio/Abiotic_SFX.Abiotic_SFX") {
        Found.set::<usize>("SoundClassObject", Effects.address());
    }
});
```

Use `/Game/Audio/Abiotic_Music.Abiotic_Music` for music and `/Game/Audio/Abiotic_Ambient.Abiotic_Ambient` for ambience.

### Every player needs the pack

A game can only play sounds it has, so a sound from your pack needs the mod on every player's game: make it a `Both` mod. The server needs the pack too when it names the sound, in `sound::broadcast` or in a row field (`setAsset` loads the sound), and the join check makes sure everyone has the same version. Content packs mount only when the mod is installed in its own folder (`SCIENCE/Mods/<mod>/`), which is what Sciencify does.

## Replacing a game sound everywhere

### A content pack at the same path

An asset in a content pack with the same path as a game asset replaces it, so everything that plays that sound plays yours: rows, actors, animations, sounds placed in maps and music. It also reaches sounds no field or event exposes.

- Keep the path, the name and the kind: a cue replaces a cue, a wave replaces a wave. The places that hold a sound may expect its kind; `Broadcast_PlaySound2D`, for one, only takes cues.
- To change one recording inside a cue (one of the six crashes of `break_furniture_Cue`), replace that wave. To change the whole sound, replace the cue.
- Packs are mounted when the engine starts, before mods start. Anything the game loaded before that keeps the original; the game's sounds load later.
- Sounds are only heard, so a `Client` mod is enough: players with the mod hear the new sound, the others hear the game's.

### Patching the place that plays it

Without a content pack, change the sound where the game takes it from, as shown above: row fields, actor properties and event parameters. This works with the game's sounds and with your pack's, and reaches only the places you change.

### What does not work

- A plain `.wav` or `.ogg` file cannot replace a game sound, and `replaceTexture` has no sound counterpart. Both are planned.
- The engine functions that start sounds (`PlaySoundAtLocation`, `PlaySound2D`, `SpawnSoundAttached`, an audio component's `SetSound`) are C++ functions that blueprints call directly, so [event patches](events.md) do not see them. There is no single place that catches every sound the game plays.
- A field changed on one machine does not change for the other players: each game plays from its own copy.

## Troubleshooting

- **The call returns `false` or `None`.** The path did not load. Check that it ends with the name twice (`.../Alarm_Cue.Alarm_Cue`), and test it with `sound::asset(Path).is_some()`.
- **A sound from your pack does not load.** Look for `content pack(s) mounted` with your mod's identity in `SCIENCE.log`. A pack mounts only when the mod is in its own folder, and it must be cooked with Unreal Engine 5.4.
- **It returns `false` at start.** No map is loaded at mod `Start`. Play sounds from game events.
- **Nobody hears it.** It was played on a dedicated server, which has no audio. Use `sound::broadcast` or a message. `sound::broadcast` called on a player's game only logs a warning.
- **Only one player hears it.** It was played on that player's game. Play it on every machine, or from the server.
- **It is heard at the same volume everywhere.** The sound has no attenuation. Pick one that has, or give yours one in the pack.
- **It is silent a few metres away.** Its attenuation is short (`Att_NearbySound`, or `Att_VerySmallSound` on the buzzing wire). Play it closer, or pick a sound that carries further.
- **It ignores the volume sliders.** It has no game sound class; see Sound class and volume above.
- **It is quiet.** It follows its class's slider: `s_electricity_wire_loop_Cue` is in `Abiotic_SFX_Humming`, so the humming volume applies.
- **It cuts out when many sounds play.** The game mixes at most 32 sounds at once and drops the least important ones.
- **The game crashed after a sound ended.** A `Sound` handle was used after its sound was gone. Stop using a handle once its sound ends.
