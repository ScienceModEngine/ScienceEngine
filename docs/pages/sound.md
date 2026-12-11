# Sound

`science::sound` plays the game's sounds: sound cues and waves by path, most of them in `/Game/Audio/`.

For a walkthrough (which machine plays a sound, changing game sounds, sounds from content packs), see [Sounds: game, custom and replaced](custom-sounds.md).

```
use science::sound;

sound::play(sound::BreakSound, [0.0, 0.0, 100.0]);
sound::play2D("/Game/Audio/UI/Crafting/crafting_finish_Cue.crafting_finish_Cue");
```

Sounds play on the machine that starts them. To let every player hear one, play it on every machine or call `sound::broadcast` on the server. A dedicated server has no audio.

## Playing

| Call | Does |
| --- | --- |
| `sound::play(Path, Location)` | a sound at a point in the world |
| `sound::playWith(Path, Location, Volume, Pitch)` | the same with volume and pitch multipliers |
| `sound::play2D(Path)`, `play2DWith` | a sound without a position, like the game's menu sounds |
| `sound::spawn(Path, Location)`, `spawn2D(Path)` | the same, returning a `Sound` that can be controlled |
| `sound::attach(Path, Target, Socket)` | a sound that follows an actor or component |
| `sound::broadcast(Path, Location)` | server: every player hears it |
| `sound::duration(Path)` | the length in seconds |

A `Sound` has `stop`, `pause`, `fadeIn(Seconds, Level)`, `fadeOut(Seconds, Level)`, `setVolume`, `setPitch` and `isPlaying`.

Known sounds: `sound::BreakSound` (props breaking), `sound::GlassBreakSound` (the generic breakable), `sound::CraftedSound` (crafting done).

Sounds the game plays at a point fade with distance through their own attenuation settings; a sound without them plays at full volume wherever the player is.
