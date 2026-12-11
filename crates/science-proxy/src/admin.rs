use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use science_log::{CoreSource, Level, write};

const Channel: &str = "admin";
const OpsFile: &str = "Ops.txt";
const BansFile: &str = "Bans.txt";
const Quiet: &[&str] = &["log LogNetPlayerMovement Error"];

static Folder: OnceLock<PathBuf> = OnceLock::new();

struct Entry {
    Id: String,
    Name: String,
    Note: String,
}

fn fileOf(Name: &str) -> Option<PathBuf> {
    Folder.get().map(|Found| Found.join(Name))
}

fn readList(Name: &str) -> Vec<Entry> {
    let Some(Path) = fileOf(Name) else { return Vec::new() };
    let Text = std::fs::read_to_string(Path).unwrap_or_default();
    Text.lines()
        .filter_map(|Line| {
            let (Main, Note) = Line.split_once('#').map(|(Main, Note)| (Main, Note.trim())).unwrap_or((Line, ""));
            let mut Parts = Main.split_whitespace();
            let Id = Parts.next()?.to_string();
            let Name = Parts.collect::<Vec<_>>().join(" ");
            Some(Entry { Id, Name, Note: Note.to_string() })
        })
        .collect()
}

fn writeList(Name: &str, Heading: &str, List: &[Entry]) -> bool {
    let Some(Path) = fileOf(Name) else { return false };
    let mut Text = format!("# {Heading}\n# one player per line: <Steam ID> <name> # note\n");
    for Item in List {
        Text.push_str(&Item.Id);
        if !Item.Name.is_empty() {
            Text.push(' ');
            Text.push_str(&Item.Name);
        }
        if !Item.Note.is_empty() {
            Text.push_str(" # ");
            Text.push_str(&Item.Note);
        }
        Text.push('\n');
    }
    std::fs::write(Path, Text).is_ok()
}

fn listed(Name: &str, Id: &str) -> bool {
    !Id.is_empty() && readList(Name).iter().any(|Item| Item.Id == Id)
}

pub fn isOp(Client: u64) -> bool {
    science_server::clientLocal(Client) || listed(OpsFile, &science_server::clientSaveId(Client))
}

fn findPlayer(Who: &str) -> Option<u64> {
    let Wanted = Who.trim().to_ascii_lowercase();
    if Wanted.is_empty() {
        return None;
    }
    let Clients = science_server::clientIds();
    Clients
        .iter()
        .copied()
        .find(|Id| science_server::clientSaveId(*Id) == Who.trim() || science_server::clientName(*Id).to_ascii_lowercase() == Wanted)
        .or_else(|| Clients.iter().copied().find(|Id| science_server::clientName(*Id).to_ascii_lowercase().starts_with(&Wanted)))
}

fn setListed(Name: &str, Heading: &str, Id: &str, Shown: &str, Note: &str, On: bool) -> bool {
    let mut List = readList(Name);
    List.retain(|Item| Item.Id != Id);
    if On {
        List.push(Entry { Id: Id.to_string(), Name: Shown.to_string(), Note: Note.to_string() });
    }
    writeList(Name, Heading, &List)
}

fn describe(Id: u64) -> String {
    let Save = science_server::clientSaveId(Id);
    let mut Tags = Vec::new();
    if science_server::clientLocal(Id) {
        Tags.push("host");
    }
    if listed(OpsFile, &Save) {
        Tags.push("op");
    }
    if !science_server::clientHasScience(Id) {
        Tags.push("no SCIENCE!");
    }
    format!("{} ({Save}){}", science_server::clientName(Id), if Tags.is_empty() { String::new() } else { format!(" [{}]", Tags.join(", ")) })
}

fn target(Rest: &str) -> (String, String) {
    let (Who, Reason) = Rest.split_once(' ').map(|(Who, Reason)| (Who.to_string(), Reason.trim().to_string())).unwrap_or((Rest.to_string(), String::new()));
    (Who, Reason)
}

pub fn handle(From: Option<u64>, Line: &str) -> Vec<String> {
    let Trimmed = Line.trim();
    let (Command, Rest) = Trimmed.split_once(' ').map(|(Command, Rest)| (Command, Rest.trim())).unwrap_or((Trimmed, ""));
    let Command = Command.to_ascii_lowercase();
    let Game = crate::commands::isGameCommand(&Command);
    if let Some(Asker) = From
        && !(isOp(Asker) || (Game && crate::settings::enabled("DebugCommands")))
    {
        return vec![format!("{Command}: you are not an operator on this server")];
    }
    if Game {
        return crate::commands::handle(From, &Command, Rest);
    }
    let By = From.map(science_server::clientName).unwrap_or_else(|| "the host".to_string());
    match Command.as_str() {
        "players" => {
            let Clients = science_server::clientIds();
            let mut Lines = vec![format!("{} player(s)", Clients.len())];
            Lines.extend(Clients.into_iter().map(describe));
            Lines
        }
        "ops" => {
            let List = readList(OpsFile);
            let mut Lines = vec![format!("{} operator(s) in {OpsFile}", List.len())];
            Lines.extend(List.iter().map(|Item| format!("{} {}", Item.Id, Item.Name)));
            Lines
        }
        "bans" => {
            let List = readList(BansFile);
            let mut Lines = vec![format!("{} ban(s) in {BansFile}", List.len())];
            Lines.extend(List.iter().map(|Item| format!("{} {} {}", Item.Id, Item.Name, if Item.Note.is_empty() { String::new() } else { format!("({})", Item.Note) })));
            Lines
        }
        "op" | "deop" => {
            let On = Command == "op";
            let (Id, Shown) = match findPlayer(Rest) {
                Some(Client) => (science_server::clientSaveId(Client), science_server::clientName(Client)),
                None if Rest.chars().all(|Letter| Letter.is_ascii_digit()) && !Rest.is_empty() => (Rest.to_string(), String::new()),
                None => return vec![format!("{Command}: no player called {Rest}")],
            };
            let Saved = setListed(OpsFile, "SCIENCE! operators", &Id, &Shown, "", On);
            write(CoreSource, Level::Info, &format!("{By} {}ed {Shown} ({Id})", Command));
            vec![format!("{} {} ({Id}) {}", if On { "opped" } else { "deopped" }, Shown, if Saved { "" } else { "(the file could not be written)" })]
        }
        "kick" | "ban" => {
            let (Who, Reason) = target(Rest);
            let Some(Client) = findPlayer(&Who) else { return vec![format!("{Command}: no player called {Who}")] };
            if science_server::clientLocal(Client) {
                return vec![format!("{Command}: the host cannot be {}", if Command == "kick" { "kicked" } else { "banned" })];
            }
            let (Id, Shown) = (science_server::clientSaveId(Client), science_server::clientName(Client));
            let Message = if Reason.is_empty() { format!("{}ed by an operator", Command) } else { Reason.clone() };
            if Command == "ban" {
                setListed(BansFile, "SCIENCE! bans", &Id, &Shown, &Message, true);
            }
            let Done = science_server::kick(Client, &Message);
            write(CoreSource, Level::Info, &format!("{By} {}ed {Shown} ({Id}): {Message}", Command));
            vec![format!("{} {Shown} ({Id}): {Done}", if Command == "kick" { "kicked" } else { "banned" })]
        }
        "unban" => {
            let List = readList(BansFile);
            let Found = List.iter().find(|Item| Item.Id == Rest || Item.Name.eq_ignore_ascii_case(Rest)).map(|Item| Item.Id.clone());
            match Found {
                Some(Id) => {
                    setListed(BansFile, "SCIENCE! bans", &Id, "", "", false);
                    vec![format!("unbanned {Id}")]
                }
                None => vec![format!("unban: {Rest} is not banned")],
            }
        }
        _ => vec![format!("unknown server command {Command}")],
    }
}

pub fn isAdminCommand(Command: &str) -> bool {
    matches!(Command, "players" | "ops" | "bans" | "op" | "deop" | "kick" | "ban" | "unban") || crate::commands::isGameCommand(Command)
}

pub fn run(Line: &str) {
    if science_server::netMode() == science_server::ModeClient {
        science_server::send(CoreSource, Channel, science_server::ToServer, Line.as_bytes());
        return;
    }
    for Answer in handle(None, Line) {
        write(crate::console::ConsoleSource, Level::Info, &Answer);
    }
}

fn refuseBanned(Client: u64) {
    let Id = science_server::clientSaveId(Client);
    if let Some(Ban) = readList(BansFile).into_iter().find(|Item| Item.Id == Id) {
        let Reason = if Ban.Note.is_empty() { "banned from this server".to_string() } else { format!("banned: {}", Ban.Note) };
        science_server::kick(Client, &Reason);
        write(CoreSource, Level::Info, &format!("refused banned player {} ({Id})", science_server::clientName(Client)));
    }
}

pub fn start(ScienceDir: &Path) {
    let _ = Folder.set(ScienceDir.to_path_buf());
    science_server::listen(
        CoreSource,
        Channel,
        science_server::SideServer,
        Arc::new(|Client, Data| {
            let Line = String::from_utf8_lossy(Data).to_string();
            let Answer = handle(Some(Client), &Line).join("\n");
            science_server::send(CoreSource, Channel, Client, Answer.as_bytes());
        }),
    );
    science_server::listen(
        CoreSource,
        Channel,
        science_server::SideClient,
        Arc::new(|_, Data| {
            for Line in String::from_utf8_lossy(Data).lines() {
                write(crate::console::ConsoleSource, Level::Info, Line);
            }
        }),
    );
    science_server::watchEvents(
        CoreSource,
        Arc::new(|Kind, Client, _| match Kind {
            science_server::PlayerJoined => science_engine::runOnGameThread(move || refuseBanned(Client)),
            science_server::MapLoaded => {
                if science_server::netMode() != science_server::ModeClient {
                    for Command in Quiet {
                        science_server::consoleCommand(Command);
                    }
                }
            }
            _ => {}
        }),
    );
}
