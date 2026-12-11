# Camera

`science::camera` takes the player's view for cutscenes, frozen shots or a look at something, and gives it back. The camera is the player's own: run these calls on the player's machine. A server starts a cutscene by sending its players a [message](network.md) that their side answers.

```
use science::camera::{self, Hold, Key, Shot};

camera::takeControl(Hold::Cutscene, 0.6);
camera::play(&[
    Key { At: 0.0, Shot: Shot::looking([0.0, -600.0, 300.0], Target) },
    Key { At: 3.0, Shot: Shot::looking([600.0, 0.0, 250.0], Target).fov(70.0) },
], false, Some(|| {
    camera::release(1.0);
}));
```

## Taking and giving back the view

| Call | Does |
| --- | --- |
| `takeControl(Hold, Blend)` | Moves the view to a camera of its own, starting where the player looks, blending over `Blend` seconds |
| `freeze(Hold)` | The same with no blend: the view stops where it is while the game goes on |
| `setHold(Hold)` | Changes what is held while the camera is taken |
| `release(Blend)` | Blends back to the player and undoes everything `Hold` did |
| `isControlled()` | Whether a mod has the camera |

`Hold` says what the player loses while the camera is taken: `Movement`, `Looking` and `Hud` (the game's HUD is hidden and restored as it was). `Hold::Cutscene` holds all three, `Hold::LookOnly` only looking, `Hold::Nothing` none, so the player can walk while the view stays fixed.

## Moving the camera

| Call | Does |
| --- | --- |
| `cut(Shot)` | Jumps to a shot |
| `lookAt(Point)` | Turns to face a point |
| `glide(Shot, Seconds)` | Moves smoothly to a shot |
| `play(Keys, Looping, Done)` | Plays a path through keyframes; `Done` runs at the end |
| `stop()`, `isPlaying()` | Stops the path; whether one is playing |
| `current()` | Where the view is now (location, rotation, field of view) |

A `Shot` is a location, a rotation (pitch, yaw, roll in degrees) and a field of view (`fov`, default 90). `Shot::looking(From, Target)` aims the shot at a point; `camera::aim(From, Target)` gives that rotation. Keys are `Key { At, Shot }` with `At` in seconds from the start; the path runs through every key on a smooth curve, and turns and field of view ease between keys.

## Fades

`fade(From, To, Seconds, Color, Hold)` fades the screen between two opacities (0 clear, 1 covered) in a colour; with `Hold` it stays covered at the end. `clearFade()` removes it. A cut behind a black fade:

```
camera::fade(0.0, 1.0, 0.4, [0.0, 0.0, 0.0, 1.0], true);
camera::cut(Next);
camera::fade(1.0, 0.0, 0.6, [0.0, 0.0, 0.0, 1.0], false);
```

## Example

The debug plate's F10 key flies around its breakable cube for six seconds with the HUD hidden, fades out and gives the view back.
