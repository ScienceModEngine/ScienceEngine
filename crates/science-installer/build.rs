#![allow(non_snake_case)]

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=icon/science-icon.ico");
    println!("cargo:rerun-if-changed=icon/science-icon.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") || env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        return;
    }
    let Out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join("science-icon.o");
    let Tool = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let Ran = Command::new(Tool).current_dir("icon").args(["science-icon.rc", "-O", "coff", "-o"]).arg(&Out).status();
    match Ran {
        Ok(Status) if Status.success() => println!("cargo:rustc-link-arg-bins={}", Out.display()),
        _ => println!("cargo:warning={Tool} was not found; the installer has no file icon"),
    }
}
