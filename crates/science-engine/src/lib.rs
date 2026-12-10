#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

mod symbols;
pub use symbols::{SymbolWant, findPdbPublics, loadSymbols, searchPdb};

#[cfg(windows)]
mod addresses;
#[cfg(windows)]
mod canvas;
#[cfg(windows)]
mod detour;
#[cfg(windows)]
mod gamethread;
#[cfg(windows)]
mod names;
#[cfg(windows)]
mod raw;
#[cfg(windows)]
mod reflect;

#[cfg(windows)]
pub use addresses::{address, imageBase, lookupSymbol, start};
#[cfg(windows)]
pub use raw::{callFunction, classByPath, destroyStruct, findFunction, initializeStruct, writeString, writeText};
#[cfg(windows)]
pub use canvas::{Canvas, Color, engineClass, engineFont, findObject, fontClass, installDrawHook, loadObject};
#[cfg(windows)]
pub use detour::installDetour;
#[cfg(windows)]
pub use gamethread::{drainGameThread, isInGameThread, runOnGameThread};
#[cfg(windows)]
pub use names::{FString, WideText, classOf, fnameToString, makeFName, nameOf, outerOf, wide};
#[cfg(windows)]
pub use reflect::{Property, findProperty, findPropertyDeep, innerStruct, paramsOf, propertiesOf, structSize};
