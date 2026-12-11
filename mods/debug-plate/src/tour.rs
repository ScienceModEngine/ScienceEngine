use std::time::Duration;

use science::camera::{self, Hold, Key, Shot};

use crate::cube;

pub fn cameraTour() {
    if camera::isControlled() {
        let Released = camera::release(1.0);
        science::info(&format!("debug plate: camera tour stopped, control back {Released}"));
        return;
    }
    let Focus = cube::cubes().first().map(|Found| Found.location()).unwrap_or_else(cube::spot);
    let Keys: Vec<Key> = (0..=8)
        .map(|Index| {
            let Turn = Index as f64 / 8.0 * std::f64::consts::TAU;
            let Spot = [Focus[0] + Turn.cos() * 700.0, Focus[1] + Turn.sin() * 700.0, Focus[2] + 250.0 - Index as f64 * 15.0];
            Key { At: Index as f64 * 0.75, Shot: Shot::looking(Spot, Focus).fov(70.0 + Index as f32 * 2.0) }
        })
        .collect();
    let Taken = camera::takeControl(Hold::Cutscene, 0.6);
    let Started = camera::play(
        &Keys,
        false,
        Some(|| {
            camera::fade(0.0, 1.0, 0.4, [0.0, 0.0, 0.0, 1.0], true);
            science::engine::runLater(Duration::from_millis(450), || {
                let Released = camera::release(0.0);
                camera::fade(1.0, 0.0, 0.6, [0.0, 0.0, 0.0, 1.0], false);
                science::info(&format!("debug plate: camera tour finished, control back {Released}, still held {}", camera::isControlled()));
            });
        }),
    );
    science::info(&format!("debug plate: camera tour around {Focus:?}: control {Taken}, playing {Started}, view {:?}", camera::current().map(|Found| Found.Location)));
}
