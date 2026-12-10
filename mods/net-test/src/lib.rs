#![allow(non_snake_case, non_upper_case_globals)]

use std::sync::atomic::{AtomicBool, Ordering};

use science::net;
use science::{Mod, scienceMod};

static Joining: AtomicBool = AtomicBool::new(false);

scienceMod! {
    Identity: "science.net-test",
    Name: "Net Test",
    Side: Both,
    Start: start,
}

fn count(Data: &net::Data, Key: &str) -> u32 {
    let Next = Data.getText(Key).and_then(|Text| Text.parse::<u32>().ok()).unwrap_or(0) + 1;
    Data.setText(Key, &Next.to_string());
    Next
}

fn joinFile() -> Option<String> {
    let Folder = std::env::current_exe().ok()?.parent()?.join("SCIENCE");
    let Text = std::fs::read_to_string(Folder.join("net-test-join.txt")).ok()?;
    Some(Text.trim().to_string()).filter(|Address| !Address.is_empty())
}

fn start(Science: &Mod) -> Result<(), String> {
    let Ping = Science.channel("ping");
    let Reply = Science.channel("ping");
    Ping.onServer(move |Client, Data| {
        let Pings = count(&Client.data(), "pings");
        let Total = count(&net::world(), "pings");
        science::info(&format!("server got \"{}\" from {} ({}): their ping {Pings}, world total {Total}", String::from_utf8_lossy(Data), Client.name(), Client.id()));
        Reply.toClient(Client, format!("pong {Pings} (world total {Total})").as_bytes());
    });
    Science.channel("ping").onClient(|Data| science::info(&format!("client got \"{}\"", String::from_utf8_lossy(Data))));
    Science.channel("hello").onClient(|Data| science::info(&format!("server says: {}", String::from_utf8_lossy(Data))));
    let Hello = Science.channel("hello");
    Science.onJoin(move |Client| {
        let Visits = count(&Client.data(), "visits");
        science::info(&format!("{} joined: id {}, local {}, SCIENCE! {}, visit {Visits}, save object {}", Client.name(), Client.id(), Client.isLocal(), Client.hasScience(), Client.save().map(|Save| Save.className()).unwrap_or_else(|| "none".into())));
        Hello.toClient(Client, format!("welcome, {}! visit {Visits}", Client.name()).as_bytes());
    });
    Science.onGame(|Event| science::info(&format!("event: {Event:?} ({:?})", net::mode())));
    Science.onLoad(|World| {
        let Opened = count(&net::world(), "opened");
        science::info(&format!("world {World} opened {Opened} time(s) with net-test"));
    });
    let Greeter = Science.channel("ping");
    Science.onConnect(move || {
        science::info(&format!("connected; server mods {:?}", net::serverMods()));
        Greeter.toServer(b"ping on connect");
    });
    Science.onMapLoad(|_| {
        if net::mode() == net::NetMode::Standalone
            && let Some(Address) = joinFile()
            && !Joining.swap(true, Ordering::AcqRel)
        {
            science::info(&format!("joining {Address}"));
            science::engine::consoleCommand(&format!("open {Address}"));
        }
    });
    let Pinger = Science.channel("ping");
    Science.keybind("Ping", "F10", move || {
        Pinger.toServer(b"ping");
    });
    Ok(())
}
