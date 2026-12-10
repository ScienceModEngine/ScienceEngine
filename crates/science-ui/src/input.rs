use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use science::abi::{self, UiHandler};
use science_engine::{address, callNamed, classByPath, classOf, findObject, findPropertyDeep};
use science_key::{PointerEvent, cursorPosition, setMouseCapture};
use science_log::withSource;

use crate::{Model, Opaque, State};

type GetPlayerControllerFn = unsafe extern "system" fn(usize, i32) -> usize;

static CursorOn: AtomicBool = AtomicBool::new(false);
static ChangedCursor: AtomicBool = AtomicBool::new(false);

struct Pending {
    Owner: String,
    Target: u64,
    Event: u32,
    Value: f32,
    Handlers: Vec<(UiHandler, Arc<Opaque>)>,
}

pub fn cursorActive() -> bool {
    CursorOn.load(Ordering::Relaxed)
}

fn screenPixels() -> (f32, f32) {
    let [Width, Height, Unit] = crate::render::screenUnits();
    (Width * Unit, Height * Unit)
}

fn topmost(Found: &Model, X: f32, Y: f32) -> Option<u64> {
    let mut Panels: Vec<_> = Found.Panels.iter().filter(|Panel| Panel.Visible && Panel.Alpha > 0.0).collect();
    Panels.sort_by_key(|Panel| std::cmp::Reverse((Panel.Layer, Panel.Order)));
    for Panel in Panels {
        let Hit = Found.Elements.iter().rev().find(|Item| {
            let [Left, Top, Width, Height] = Item.ScreenRect;
            Item.Panel == Panel.Id && Item.Visible && Item.Interactive && X >= Left && X <= Left + Width && Y >= Top && Y <= Top + Height
        });
        if let Some(Item) = Hit {
            return Some(Item.Id);
        }
    }
    None
}

fn dispatch(Events: Vec<Pending>) {
    for Event in Events {
        for (Run, Data) in &Event.Handlers {
            withSource(&Event.Owner, || unsafe { Run(Data.0, Event.Target, Event.Event, Event.Value) });
        }
    }
}

fn pending(Item: &crate::Element, Event: u32, Value: f32) -> Pending {
    Pending { Owner: Item.Owner.clone(), Target: Item.Id, Event, Value, Handlers: Item.Handlers.clone() }
}

pub fn pointer(Event: &PointerEvent) -> bool {
    let (Width, Height) = screenPixels();
    let (X, Y) = (Event.X * Width, Event.Y * Height);
    let Button = Event.Button.min(2) as usize;
    let mut Events = Vec::new();
    let Consumed = match State.lock() {
        Ok(mut Found) => {
            let Hit = topmost(&Found, X, Y);
            if Event.Down {
                match Hit.and_then(|Id| Found.Elements.iter_mut().find(|Item| Item.Id == Id)) {
                    Some(Item) => {
                        Item.Pressed[Button] = true;
                        Events.push(pending(Item, abi::EventPress, Button as f32));
                        true
                    }
                    None => false,
                }
            } else {
                match Found.Elements.iter_mut().find(|Item| Item.Pressed[Button]) {
                    Some(Item) => {
                        Item.Pressed[Button] = false;
                        Events.push(pending(Item, abi::EventRelease, Button as f32));
                        if Hit == Some(Item.Id) {
                            Events.push(pending(Item, abi::EventClick, Button as f32));
                        }
                        true
                    }
                    None => false,
                }
            }
        }
        Err(_) => false,
    };
    dispatch(Events);
    Consumed
}

fn setCursor(Client: usize, On: bool) -> bool {
    let Getter = address("GetPlayerController");
    if Getter == 0 || Client == 0 {
        return false;
    }
    let Controller = unsafe {
        let Call: GetPlayerControllerFn = std::mem::transmute(Getter);
        Call(Client, 0)
    };
    if Controller == 0 {
        return false;
    }
    let Some(Show) = findPropertyDeep(unsafe { classOf(Controller) }, "bShowMouseCursor") else { return false };
    let Slot = (Controller + Show.Offset) as *mut u8;
    let Library = findObject(classByPath(""), "/Script/UMG.Default__WidgetBlueprintLibrary");
    if On {
        let Already = unsafe { *Slot } & Show.BitMask != 0;
        if !Already {
            unsafe { *Slot |= Show.BitMask };
            callNamed(Library, "SetInputMode_GameAndUIEx", |Block| {
                Block.setPointer("PlayerController", Controller);
                Block.setByte("InMouseLockMode", 0);
            });
            setMouseCapture(true);
        }
        ChangedCursor.store(!Already, Ordering::Relaxed);
    } else if ChangedCursor.swap(false, Ordering::Relaxed) {
        unsafe { *Slot &= !Show.BitMask };
        callNamed(Library, "SetInputMode_GameOnly", |Block| Block.setPointer("PlayerController", Controller));
        setMouseCapture(false);
    }
    true
}

pub fn cursorPixels(Width: f32, Height: f32) -> Option<(f32, f32)> {
    cursorPosition().map(|(PointX, PointY)| (PointX * Width, PointY * Height))
}

pub fn afterFrame(Client: usize, Width: f32, Height: f32, WantsCursor: bool) {
    let Point = cursorPosition().map(|(PointX, PointY)| (PointX * Width, PointY * Height));
    let mut Events = Vec::new();
    if let Ok(mut Found) = State.lock() {
        let Hit = Point.and_then(|(PointX, PointY)| topmost(&Found, PointX, PointY));
        for Item in Found.Elements.iter_mut() {
            let Now = Hit == Some(Item.Id);
            if Now != Item.Hovered {
                Item.Hovered = Now;
                Events.push(pending(Item, if Now { abi::EventHoverStart } else { abi::EventHoverEnd }, 0.0));
            }
        }
    }
    dispatch(Events);
    if WantsCursor != CursorOn.load(Ordering::Relaxed) && setCursor(Client, WantsCursor) {
        CursorOn.store(WantsCursor, Ordering::Relaxed);
    }
}
