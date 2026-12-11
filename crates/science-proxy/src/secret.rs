use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use science::{Key, abi};
use science_datatype::PatchMode;
use science_key::{KeyCall, KeyState, patchKey};
use science_log::{CoreSource, debug as writeDebug};

const Sequence: [Key; 8] = [Key::Up, Key::Up, Key::Down, Key::Down, Key::Left, Key::Right, Key::Left, Key::Right];
const Gap: Duration = Duration::from_millis(1500);
const SoundAsync: u32 = 0x0001;
const SoundNoDefault: u32 = 0x0002;
const SoundMemory: u32 = 0x0004;

const PicturePath: &str = "secret/science-team.png";
const PictureRatio: f32 = 270.0 / 380.0;
const PictureHeight: f32 = 0.6;
const Center: f32 = 4.0;
const OnTop: f32 = 10000.0;
const Fade: f32 = 1.5;
const WaveHeader: usize = 44;
const FadeStep: Duration = Duration::from_millis(30);

static Clip: &[u8] = include_bytes!("../assets/science-team.wav");
static Picture: &[u8] = include_bytes!("../assets/science-cat.sciimg");
static Registered: AtomicBool = AtomicBool::new(false);
static Showing: AtomicU64 = AtomicU64::new(0);
static Recent: Mutex<Vec<(Key, Instant)>> = Mutex::new(Vec::new());

#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(Sound: *const u8, Module: usize, Flags: u32) -> i32;
}

fn clipSeconds() -> f32 {
    let Rate = Clip.get(28..32).map(|Bytes| u32::from_le_bytes([Bytes[0], Bytes[1], Bytes[2], Bytes[3]])).unwrap_or(0);
    if Rate == 0 { 7.7 } else { Clip.len().saturating_sub(WaveHeader) as f32 / Rate as f32 }
}

fn showPicture() {
    if !Registered.swap(true, Ordering::AcqRel) {
        science_ui::registerImage(CoreSource, PicturePath, Picture.to_vec());
    }
    let Previous = Showing.swap(0, Ordering::AcqRel);
    if Previous != 0 {
        science_ui::destroy(CoreSource, Previous);
    }
    let [_, ScreenHeight, _] = science_ui::screen();
    let Height = (ScreenHeight * PictureHeight).max(200.0);
    let Width = Height * PictureRatio;
    let Panel = science_ui::createPanel(CoreSource, "science-team");
    if Panel == 0 {
        return;
    }
    for (Property, Values) in [(abi::PropAnchor, vec![Center]), (abi::PropPosition, vec![0.0, 0.0]), (abi::PropSize, vec![Width, Height]), (abi::PropLayer, vec![OnTop]), (abi::PropAlpha, vec![1.0]), (abi::PropVisible, vec![1.0])] {
        science_ui::set(CoreSource, Panel, Property, &Values, "");
    }
    let Image = science_ui::createElement(CoreSource, Panel, abi::ElementImage, "picture");
    science_ui::set(CoreSource, Image, abi::PropPosition, &[0.0, 0.0], "");
    science_ui::set(CoreSource, Image, abi::PropSize, &[Width, Height], "");
    science_ui::set(CoreSource, Image, abi::PropRadius, &[18.0], "");
    science_ui::set(CoreSource, Image, abi::PropImage, &[], &format!("mod:{PicturePath}"));
    Showing.store(Panel, Ordering::Release);
    let Hold = (clipSeconds() - Fade).max(0.5);
    std::thread::spawn(move || {
        let Started = Instant::now();
        loop {
            std::thread::sleep(FadeStep);
            if Showing.load(Ordering::Acquire) != Panel {
                return;
            }
            let Elapsed = Started.elapsed().as_secs_f32();
            if Elapsed >= Hold + Fade {
                if Showing.compare_exchange(Panel, 0, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                    science_ui::destroy(CoreSource, Panel);
                }
                return;
            }
            let Alpha = if Elapsed < Hold { 1.0 } else { 1.0 - (Elapsed - Hold) / Fade };
            science_ui::set(CoreSource, Panel, abi::PropAlpha, &[Alpha.clamp(0.0, 1.0)], "");
        }
    });
}

fn play() {
    let Started = unsafe { PlaySoundW(Clip.as_ptr(), 0, SoundAsync | SoundNoDefault | SoundMemory) } != 0;
    showPicture();
    writeDebug(&format!("no, I'm with the science team (played {Started})"));
}

fn step(Pressed: Key) {
    let Ok(mut List) = Recent.lock() else { return };
    let Now = Instant::now();
    if List.last().is_some_and(|(_, When)| Now.duration_since(*When) > Gap) {
        List.clear();
    }
    List.push((Pressed, Now));
    if List.len() > Sequence.len() {
        List.remove(0);
    }
    if List.len() == Sequence.len() && List.iter().map(|(Found, _)| *Found).eq(Sequence.iter().copied()) {
        List.clear();
        play();
    }
}

pub fn start() {
    for Target in ["Up", "Down", "Left", "Right"] {
        patchKey(
            CoreSource,
            Target,
            PatchMode::Extend(Arc::new(|Call: &mut KeyCall| {
                if Call.State == KeyState::Pressed && !crate::ui::isOpen() {
                    step(Call.Key);
                }
            })),
        );
    }
}
