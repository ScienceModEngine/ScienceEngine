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
    Register: register,
}

fn register(Science: &science::Mod, Loading: &science::Loading) -> Result<(), String> {
    for Step in ["checking the loader phase", "pretending to compile shaders", "pretending to register a map"] {
        Loading.step(Step);
        for Tick in 0..=10 {
            Loading.progress(Tick as f32 / 10.0);
            std::thread::sleep(std::time::Duration::from_millis(90));
        }
    }
    Science.info("registered during the loader phase");
    Ok(())
}
