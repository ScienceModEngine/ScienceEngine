#![allow(non_snake_case)]

fn main() {
    println!("cargo:rerun-if-changed=Science.toml");
    let Text = std::fs::read_to_string("Science.toml").unwrap_or_default();
    for Line in Text.lines() {
        let Some((Key, Value)) = Line.split_once('=') else { continue };
        let Value = Value.trim().trim_matches('"');
        match Key.trim() {
            "identity" => println!("cargo:rustc-env=SCIENCE_IDENTITY={Value}"),
            "name" => println!("cargo:rustc-env=SCIENCE_NAME={Value}"),
            _ => {}
        }
    }
}
