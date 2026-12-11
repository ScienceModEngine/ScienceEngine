#![cfg(windows)]
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

mod content;
mod overrides;

pub use content::mount;
pub use overrides::{LoadHandler, onLoad, removeOwner, replaceTexture, start, sweep};
