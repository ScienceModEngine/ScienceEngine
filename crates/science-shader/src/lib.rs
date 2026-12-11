#![cfg(windows)]
#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc, clippy::too_many_arguments)]

mod compile;
mod effects;
mod gpu;
mod targets;

pub use compile::{Prelude, available, register, removeOwner};
pub use gpu::{ConstantCount, TextureSlots};
pub use targets::{Effect, draw, flush, problem, release, setEffects};

pub fn has(Key: &str) -> bool {
    compile::pixel(Key).is_some()
}
