use crate::engine::{Object, gameState, gameplayStatics, world};
use crate::world::Transform;

pub const BreakSound: &str = "/Game/Audio/Deployables/break_furniture_Cue.break_furniture_Cue";
pub const GlassBreakSound: &str = "/Game/Audio/Environment/Glass/glass_break_Cue.glass_break_Cue";
pub const CraftedSound: &str = "/Game/Audio/UI/Crafting/crafting_finish_Cue.crafting_finish_Cue";
const SoundClass: &str = "/Script/Engine.SoundBase";
const ActorClass: &str = "/Script/Engine.Actor";
const KeepRelativeOffset: u8 = 0;
const LinearFade: u8 = 0;

pub fn asset(Path: &str) -> Option<Object> {
    Object::find(Path).or_else(|| Object::load(SoundClass, Path))
}

pub fn duration(Path: &str) -> f32 {
    asset(Path).and_then(|Found| Found.call("GetDuration", |_| {})).and_then(|mut Result| Result.get::<f32>("ReturnValue")).unwrap_or(0.0)
}

pub fn play(Path: &str, Location: [f64; 3]) -> bool {
    playWith(Path, Location, 1.0, 1.0)
}

pub fn playWith(Path: &str, Location: [f64; 3], Volume: f32, Pitch: f32) -> bool {
    let (Some(Library), Some(Context), Some(Found)) = (gameplayStatics(), world(), asset(Path)) else { return false };
    Library
        .call("PlaySoundAtLocation", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.setObject("Sound", Found);
            Arguments.set::<[f64; 3]>("Location", Location);
            Arguments.set::<f32>("VolumeMultiplier", Volume);
            Arguments.set::<f32>("PitchMultiplier", Pitch);
        })
        .is_some()
}

pub fn play2D(Path: &str) -> bool {
    play2DWith(Path, 1.0, 1.0)
}

pub fn play2DWith(Path: &str, Volume: f32, Pitch: f32) -> bool {
    let (Some(Library), Some(Context), Some(Found)) = (gameplayStatics(), world(), asset(Path)) else { return false };
    Library
        .call("PlaySound2D", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.setObject("Sound", Found);
            Arguments.set::<f32>("VolumeMultiplier", Volume);
            Arguments.set::<f32>("PitchMultiplier", Pitch);
            Arguments.setBool("bIsUISound", true);
        })
        .is_some()
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Sound(pub Object);

impl Sound {
    pub fn object(self) -> Object {
        self.0
    }

    pub fn stop(self) -> bool {
        self.0.call("Stop", |_| {}).is_some()
    }

    pub fn pause(self, Paused: bool) -> bool {
        self.0
            .call("SetPaused", |Arguments| {
                Arguments.setBool("bPause", Paused);
            })
            .is_some()
    }

    pub fn fadeIn(self, Seconds: f32, Level: f32) -> bool {
        self.0
            .call("FadeIn", |Arguments| {
                Arguments.set::<f32>("FadeInDuration", Seconds);
                Arguments.set::<f32>("FadeVolumeLevel", Level);
                Arguments.set::<u8>("FadeCurve", LinearFade);
            })
            .is_some()
    }

    pub fn fadeOut(self, Seconds: f32, Level: f32) -> bool {
        self.0
            .call("FadeOut", |Arguments| {
                Arguments.set::<f32>("FadeOutDuration", Seconds);
                Arguments.set::<f32>("FadeVolumeLevel", Level);
                Arguments.set::<u8>("FadeCurve", LinearFade);
            })
            .is_some()
    }

    pub fn setVolume(self, Volume: f32) -> bool {
        self.0
            .call("SetVolumeMultiplier", |Arguments| {
                Arguments.set::<f32>("NewVolumeMultiplier", Volume);
            })
            .is_some()
    }

    pub fn setPitch(self, Pitch: f32) -> bool {
        self.0
            .call("SetPitchMultiplier", |Arguments| {
                Arguments.set::<f32>("NewPitchMultiplier", Pitch);
            })
            .is_some()
    }

    pub fn isPlaying(self) -> bool {
        self.0.call("IsPlaying", |_| {}).and_then(|mut Result| Result.getBool("ReturnValue")).unwrap_or(false)
    }
}

pub fn spawn(Path: &str, Location: [f64; 3]) -> Option<Sound> {
    let (Library, Context, Found) = (gameplayStatics()?, world()?, asset(Path)?);
    Library
        .call("SpawnSoundAtLocation", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.setObject("Sound", Found);
            Arguments.set::<[f64; 3]>("Location", Location);
            Arguments.set::<f32>("VolumeMultiplier", 1.0);
            Arguments.set::<f32>("PitchMultiplier", 1.0);
            Arguments.setBool("bAutoDestroy", true);
        })?
        .getObject("ReturnValue")
        .map(Sound)
}

pub fn spawn2D(Path: &str) -> Option<Sound> {
    let (Library, Context, Found) = (gameplayStatics()?, world()?, asset(Path)?);
    Library
        .call("SpawnSound2D", |Arguments| {
            Arguments.setObject("WorldContextObject", Context);
            Arguments.setObject("Sound", Found);
            Arguments.set::<f32>("VolumeMultiplier", 1.0);
            Arguments.set::<f32>("PitchMultiplier", 1.0);
            Arguments.setBool("bPersistAcrossLevelTransition", false);
            Arguments.setBool("bAutoDestroy", true);
        })?
        .getObject("ReturnValue")
        .map(Sound)
}

pub fn attach(Path: &str, Target: Object, Socket: &str) -> Option<Sound> {
    let Found = asset(Path)?;
    let Component = if Target.isAPath(ActorClass) { Target.getObject("RootComponent")? } else { Target };
    gameplayStatics()?
        .call("SpawnSoundAttached", |Arguments| {
            Arguments.setObject("Sound", Found);
            Arguments.setObject("AttachToComponent", Component);
            Arguments.setName("AttachPointName", Socket);
            Arguments.set::<u8>("LocationType", KeepRelativeOffset);
            Arguments.setBool("bStopWhenAttachedToDestroyed", true);
            Arguments.set::<f32>("VolumeMultiplier", 1.0);
            Arguments.set::<f32>("PitchMultiplier", 1.0);
            Arguments.setBool("bAutoDestroy", true);
        })?
        .getObject("ReturnValue")
        .map(Sound)
}

pub fn broadcast(Path: &str, Location: [f64; 3]) -> bool {
    if !crate::net::isServer() {
        crate::warn("sound::broadcast runs on the server; on a client use sound::play");
        return false;
    }
    let (Some(State), Some(Found)) = (gameState(), asset(Path)) else { return false };
    State
        .call("Broadcast_SpawnParticleSystemAtLocation", |Arguments| {
            Arguments.setObject("SoundToPlay", Found);
            if let Some(mut Slot) = Arguments.value("Transform") {
                Transform::at(Location).write(&mut Slot);
            }
        })
        .is_some()
}
