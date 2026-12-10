#![cfg(windows)]
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

mod paint;
mod window;

use std::sync::Mutex;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Waiting,
    Running,
    Done,
    Failed,
    Skipped,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub Text: String,
    pub Note: String,
    pub State: Mark,
}

impl Line {
    pub fn new(Text: &str, Note: &str, State: Mark) -> Line {
        Line { Text: Text.to_string(), Note: Note.to_string(), State }
    }
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub Version: String,
    pub Detail: String,
    pub Steps: Vec<Line>,
    pub Mods: Vec<Line>,
    pub Task: String,
    pub Count: String,
    pub Overall: Option<f32>,
    pub Work: String,
    pub WorkProgress: Option<f32>,
}

pub type LogTail = fn() -> Vec<String>;

static Current: Mutex<Option<View>> = Mutex::new(None);
static Thread: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

pub fn open(Initial: View, OnUserClose: fn(), Tail: LogTail) -> bool {
    match Current.lock() {
        Ok(mut Slot) if Slot.is_none() => *Slot = Some(Initial),
        _ => return false,
    }
    let (Sender, Receiver) = channel();
    let Spawned = std::thread::Builder::new().name("SCIENCE! loader screen".into()).spawn(move || window::run(Sender, OnUserClose, Tail));
    let Opened = match Spawned {
        Ok(Handle) => {
            if let Ok(mut Slot) = Thread.lock() {
                *Slot = Some(Handle);
            }
            Receiver.recv_timeout(Duration::from_secs(5)).unwrap_or(false)
        }
        Err(_) => false,
    };
    if !Opened {
        close();
    }
    Opened
}

pub fn update(Change: impl FnOnce(&mut View)) {
    if let Ok(mut Slot) = Current.lock()
        && let Some(Shown) = Slot.as_mut()
    {
        Change(Shown);
    }
}

pub fn isOpen() -> bool {
    Current.lock().map(|Slot| Slot.is_some()).unwrap_or(false)
}

pub fn close() {
    let Posted = window::requestClose();
    let Handle = Thread.lock().ok().and_then(|mut Slot| Slot.take());
    if let Some(Running) = Handle
        && (Posted || Running.is_finished())
    {
        let _ = Running.join();
    }
    if let Ok(mut Slot) = Current.lock() {
        *Slot = None;
    }
}

pub(crate) fn snapshot() -> Option<View> {
    Current.lock().ok().and_then(|Slot| Slot.clone())
}
