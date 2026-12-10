#![allow(non_snake_case)]

mod buttons;
mod engineprobe;
mod input;
mod library;
mod options;

science::scienceMod! {
    Identity: "science.title-test",
    Name: "Title Test",
    Side: Client,
    Depends: ["science.util-test >= 0.1"],
    Parts: [buttons, input, engineprobe, library, options],
}
