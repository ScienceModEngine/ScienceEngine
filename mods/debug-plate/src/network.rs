use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use science::net::{self, Channel, Data};
use science::player::Player;
use science::Mod;

const PressKey: &str = "debug-plate-pings";

static Lane: OnceLock<Channel> = OnceLock::new();
static Sent: Mutex<Option<HashMap<String, (Instant, u32, u32)>>> = Mutex::new(None);

fn count(Store: &Data, Key: &str) -> u32 {
    let Next = Store.getText(Key).and_then(|Text| Text.parse::<u32>().ok()).unwrap_or(0) + 1;
    Store.setText(Key, &Next.to_string());
    Next
}

pub fn ping(Presser: Player) {
    let Some(Target) = Presser.client() else {
        science::warn(&format!("debug plate: {} has no connection to ping", Presser.name()));
        return;
    };
    let Mine = count(&Target.data(), PressKey);
    let World = count(&net::world(), PressKey);
    if Presser.isLocal() {
        crate::notice(&format!("you host this world, so there is no round trip; your pings {Mine}, world pings {World} (saved)"));
        return;
    }
    if let Ok(mut Map) = Sent.lock() {
        Map.get_or_insert_with(HashMap::new).insert(Target.id(), (Instant::now(), Mine, World));
    }
    if let Some(Found) = Lane.get() {
        Found.toClient(Target, b"ping");
    }
}

pub fn start(Science: &Mod) {
    let _ = Lane.set(Science.channel("network"));
    let Back = Science.channel("network");
    Science.channel("network").onClient(move |Message| {
        if Message == b"ping" {
            Back.toServer(b"pong");
        } else {
            crate::notice(&String::from_utf8_lossy(Message));
        }
    });
    Science.channel("network").onServer(|Target, Message| {
        if Message != b"pong" {
            return;
        }
        let Waiting = Sent.lock().ok().and_then(|mut Map| Map.as_mut()?.remove(&Target.id()));
        let Some((Started, Mine, World)) = Waiting else { return };
        let Said = format!("round trip {:.1} ms; your pings {Mine}, world pings {World} (saved)", Started.elapsed().as_secs_f64() * 1000.0);
        science::info(&format!("debug plate: {} {Said}", Target.name()));
        if let Some(Found) = Lane.get() {
            Found.toClient(Target, Said.as_bytes());
        }
    });
}
