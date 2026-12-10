#![allow(non_snake_case, non_upper_case_globals)]

const Exports: &[(&str, u32)] = &[
    ("DirectSoundCreate", 1),
    ("DirectSoundEnumerateA", 2),
    ("DirectSoundEnumerateW", 3),
    ("DllCanUnloadNow", 4),
    ("DllGetClassObject", 5),
    ("DirectSoundCaptureCreate", 6),
    ("DirectSoundCaptureEnumerateA", 7),
    ("DirectSoundCaptureEnumerateW", 8),
    ("GetDeviceID", 9),
    ("DirectSoundFullDuplexCreate", 10),
    ("DirectSoundCreate8", 11),
    ("DirectSoundCaptureCreate8", 12),
    ("DwmFlush", 13),
    ("DwmIsCompositionEnabled", 14),
    ("DwmGetCompositionTimingInfo", 15),
    ("DwmSetWindowAttribute", 16),
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }
    if std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default() == "msvc" {
        for (Name, Ordinal) in Exports {
            println!("cargo:rustc-cdylib-link-arg=/EXPORT:{Name},@{Ordinal}");
        }
        return;
    }
    let OutDir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let DefPath = OutDir.join("exports.def");
    let mut Text = String::from("EXPORTS\n");
    for (Name, Ordinal) in Exports {
        Text.push_str(&format!("    {Name} @{Ordinal}\n"));
    }
    std::fs::write(&DefPath, Text).expect("writing exports.def");
    println!("cargo:rustc-cdylib-link-arg={}", DefPath.display());
}
