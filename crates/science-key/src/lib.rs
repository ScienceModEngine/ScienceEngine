#![cfg(windows)]
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

mod actions;
mod gamemenu;
mod keybinds;
mod keymap;
mod typing;
mod window;

pub use actions::{ActionCall, inputLogging, setInputLogging, startActions};
pub use gamemenu::{gameFrame, startGameMenu};
pub use keybinds::{Chord, Keybind, addKeybind, keybindList, rebind, setConfigFolder};
pub use science::Key;
pub use window::{Captured, KeyCall, KeyState, PointerEvent, PointerHandler, cursorPosition, findGameWindow, installWindowHook, isDown, keyPatches, mouseCaptured, patchKey, setCapture, setMouseCapture, setPointerHandler, unpatchKey, unpatchKeysWhere};
