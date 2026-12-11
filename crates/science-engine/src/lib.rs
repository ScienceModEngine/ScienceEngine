#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

mod symbols;
pub use symbols::{SymbolWant, findPdbPublics, loadSymbols, nearestPublic, searchPdb};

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
mod objects;
#[cfg(windows)]
mod raw;
#[cfg(windows)]
mod textures;
#[cfg(windows)]
mod reflect;
#[cfg(windows)]
mod tables;

#[cfg(windows)]
pub use addresses::{address, imageBase, lookupSymbol, start};
#[cfg(windows)]
pub use objects::{addToRoot, isA, isAlive, objectFlags, objectIndex, objectsOf, removeFromRoot, rootSetVerified};
#[cfg(windows)]
pub use tables::{Inner, RawArray, addRow, addedRows, arrayResize, copyStruct, findRow, innerOf, isComposite, removeOwner as removeTableOwner, removeRow, rowNames, rowStruct, setRerun as setTableRerun, tableLoaded, textOf};
#[cfg(windows)]
pub use raw::{
    ParamBlock, callFunction, callNamed, classByPath, currentWorld, createMaterialInstance, destroyStruct, findFunction, initializeStruct, setMaterialScalar, setMaterialTexture, setMaterialVector, writeString, writeText,
};
#[cfg(windows)]
pub use textures::{createTexture, platformData, setPlatformData, textureResource, transientTexture, unlinkStreaming, updateResource};
#[cfg(windows)]
pub use canvas::{Canvas, Color, engineClass, engineFont, findObject, fontClass, installDrawHook, loadObject};
#[cfg(windows)]
pub use detour::{installDetour, patchMemory};
#[cfg(windows)]
pub use gamethread::{drainGameThread, isInGameThread, runOnGameThread};
#[cfg(windows)]
pub use names::{FString, WideText, classOf, fnameToString, freeString, makeFName, nameOf, outerOf, pathOf, readString, replaceString, wide};
#[cfg(windows)]
pub use reflect::{FieldRaw, Property, childrenOf, fieldsRaw, findProperty, findPropertyDeep, innerStruct, paramsOf, propertiesOf, structSize, superOf};
