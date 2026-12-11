use std::env;
use std::fs;
use std::path::PathBuf;

enum Token {
    Text(String),
    Open,
    Close,
}

fn tokens(Source: &str) -> Vec<Token> {
    let mut Found = Vec::new();
    let mut Letters = Source.chars().peekable();
    while let Some(Letter) = Letters.next() {
        match Letter {
            '{' => Found.push(Token::Open),
            '}' => Found.push(Token::Close),
            '"' => {
                let mut Word = String::new();
                while let Some(Next) = Letters.next() {
                    match Next {
                        '\\' => {
                            if let Some(Escaped) = Letters.next() {
                                Word.push(Escaped);
                            }
                        }
                        '"' => break,
                        _ => Word.push(Next),
                    }
                }
                Found.push(Token::Text(Word));
            }
            _ => {}
        }
    }
    Found
}

fn values(Source: &str, Wanted: &[&str], Key: &str) -> Vec<String> {
    let List = tokens(Source);
    let mut Path: Vec<String> = Vec::new();
    let mut Found = Vec::new();
    let mut Index = 0;
    while Index < List.len() {
        match &List[Index] {
            Token::Open => {}
            Token::Close => {
                Path.pop();
            }
            Token::Text(Name) => match List.get(Index + 1) {
                Some(Token::Open) => {
                    Path.push(Name.to_ascii_lowercase());
                    Index += 1;
                }
                Some(Token::Text(Value)) => {
                    let Inside = Path.len() >= Wanted.len() && Path[Path.len() - Wanted.len()..].iter().zip(Wanted).all(|(Have, Want)| Have.eq_ignore_ascii_case(Want));
                    if Inside && Name.eq_ignore_ascii_case(Key) {
                        Found.push(Value.clone());
                    }
                    Index += 1;
                }
                _ => {}
            },
        }
        Index += 1;
    }
    Found
}

#[cfg(windows)]
fn registryRoot() -> Option<PathBuf> {
    use std::os::windows::process::CommandExt;
    let Output = std::process::Command::new("reg").args(["query", "HKCU\\Software\\Valve\\Steam", "/v", "SteamPath"]).creation_flags(0x08000000).output().ok()?;
    let Text = String::from_utf8_lossy(&Output.stdout).to_string();
    let Line = Text.lines().find(|Line| Line.contains("SteamPath"))?;
    let Value = Line.split("REG_SZ").nth(1)?.trim();
    (!Value.is_empty()).then(|| PathBuf::from(Value.replace('/', "\\")))
}

#[cfg(not(windows))]
fn registryRoot() -> Option<PathBuf> {
    None
}

pub fn roots() -> Vec<PathBuf> {
    let mut Found: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        Found.extend(registryRoot());
        Found.push(PathBuf::from("C:\\Program Files (x86)\\Steam"));
        Found.push(PathBuf::from("C:\\Program Files\\Steam"));
    } else if let Some(Home) = env::var_os("HOME").map(PathBuf::from) {
        for Base in [".steam/steam", ".local/share/Steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam", "snap/steam/common/.local/share/Steam"] {
            Found.push(Home.join(Base));
        }
    }
    unique(Found.into_iter().filter(|Root| Root.join("steamapps").is_dir()).collect())
}

fn unique(List: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut Seen: Vec<PathBuf> = Vec::new();
    let mut Kept = Vec::new();
    for Item in List {
        let Real = fs::canonicalize(&Item).unwrap_or_else(|_| Item.clone());
        if !Seen.contains(&Real) {
            Seen.push(Real);
            Kept.push(Item);
        }
    }
    Kept
}

pub fn libraries() -> Vec<PathBuf> {
    let mut Found = Vec::new();
    for Root in roots() {
        if let Ok(Text) = fs::read_to_string(Root.join("steamapps").join("libraryfolders.vdf")) {
            Found.extend(values(&Text, &[], "path").into_iter().map(PathBuf::from));
        }
        Found.push(Root);
    }
    unique(Found)
}

pub fn launchOptions(App: &str) -> Vec<String> {
    let mut Found = Vec::new();
    for Root in roots() {
        let Ok(Users) = fs::read_dir(Root.join("userdata")) else { continue };
        for User in Users.flatten() {
            if let Ok(Text) = fs::read_to_string(User.path().join("config").join("localconfig.vdf")) {
                Found.extend(values(&Text, &["apps", App], "LaunchOptions"));
            }
        }
    }
    Found
}

#[cfg(windows)]
fn opener(Link: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut Command = std::process::Command::new("cmd");
    Command.args(["/C", "start", "", Link]).creation_flags(0x08000000);
    Command
}

#[cfg(not(windows))]
fn opener(Link: &str) -> std::process::Command {
    let mut Command = std::process::Command::new("xdg-open");
    Command.arg(Link);
    Command
}

pub fn open(Link: &str) -> Result<(), String> {
    opener(Link).spawn().map(|_| ()).map_err(|Problem| format!("could not open {Link}: {Problem}"))
}

pub fn isRunning() -> bool {
    if cfg!(windows) {
        return false;
    }
    let Ok(Entries) = fs::read_dir("/proc") else { return false };
    Entries.flatten().any(|Entry| fs::read_to_string(Entry.path().join("comm")).map(|Name| matches!(Name.trim(), "steam" | "steamwebhelper")).unwrap_or(false))
}

struct Span {
    Kind: u8,
    Start: usize,
    End: usize,
    Text: String,
}

fn spans(Source: &str) -> Vec<Span> {
    let Bytes = Source.as_bytes();
    let mut Found = Vec::new();
    let mut At = 0;
    while At < Bytes.len() {
        match Bytes[At] {
            b'{' => Found.push(Span { Kind: b'{', Start: At, End: At + 1, Text: String::new() }),
            b'}' => Found.push(Span { Kind: b'}', Start: At, End: At + 1, Text: String::new() }),
            b'"' => {
                let Start = At;
                let mut Word = Vec::new();
                At += 1;
                while At < Bytes.len() && Bytes[At] != b'"' {
                    if Bytes[At] == b'\\' && At + 1 < Bytes.len() {
                        At += 1;
                    }
                    Word.push(Bytes[At]);
                    At += 1;
                }
                Found.push(Span { Kind: b'"', Start, End: (At + 1).min(Bytes.len()), Text: String::from_utf8_lossy(&Word).to_string() });
            }
            _ => {}
        }
        At += 1;
    }
    Found
}

fn quoted(Value: &str) -> String {
    format!("\"{}\"", Value.replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn withOverride(Existing: &str, Override: &str) -> String {
    let Entry = format!("{Override}=n,b");
    let Compact = Existing.replace(' ', "");
    if Compact.contains(&format!("{Override}=n")) {
        return Existing.to_string();
    }
    if let Some(At) = Existing.find("WINEDLLOVERRIDES=\"") {
        let Insert = At + "WINEDLLOVERRIDES=\"".len();
        return format!("{}{Entry};{}", &Existing[..Insert], &Existing[Insert..]);
    }
    if Existing.contains("%command%") {
        return format!("WINEDLLOVERRIDES=\"{Entry}\" {}", Existing.trim());
    }
    format!("WINEDLLOVERRIDES=\"{Entry}\" %command% {}", Existing.trim()).trim_end().to_string()
}

fn editConfig(Source: &str, App: &str, Override: &str) -> Option<String> {
    let List = spans(Source);
    let mut Path: Vec<String> = Vec::new();
    let mut Apps: Option<usize> = None;
    let mut Block: Option<(usize, usize)> = None;
    let mut Current: Option<(usize, usize, String)> = None;
    let mut Index = 0;
    while Index < List.len() {
        let Item = &List[Index];
        match Item.Kind {
            b'{' => {}
            b'}' => {
                if Path.len() >= 2 && Path[Path.len() - 1] == App && Path[Path.len() - 2] == "apps" && Block.is_some_and(|(_, Close)| Close == 0) {
                    Block = Block.map(|(Open, _)| (Open, Item.Start));
                }
                Path.pop();
            }
            _ => match List.get(Index + 1) {
                Some(Next) if Next.Kind == b'{' => {
                    Path.push(Item.Text.to_ascii_lowercase());
                    if Path.len() >= 2 && Path[Path.len() - 1] == "apps" && Path.iter().any(|Part| Part == "steam") && Apps.is_none() {
                        Apps = Some(Next.End);
                    }
                    if Path.len() >= 2 && Path[Path.len() - 1] == App && Path[Path.len() - 2] == "apps" && Block.is_none() {
                        Block = Some((Next.End, 0));
                    }
                    Index += 1;
                }
                Some(Next) if Next.Kind == b'"' => {
                    let InBlock = Path.len() >= 2 && Path[Path.len() - 1] == App && Path[Path.len() - 2] == "apps";
                    if InBlock && Item.Text.eq_ignore_ascii_case("LaunchOptions") {
                        Current = Some((Next.Start, Next.End, Next.Text.clone()));
                    }
                    Index += 1;
                }
                _ => {}
            },
        }
        Index += 1;
    }
    if let Some((Start, End, Existing)) = Current {
        let Wanted = withOverride(&Existing, Override);
        return Some(format!("{}{}{}", &Source[..Start], quoted(&Wanted), &Source[End..]));
    }
    let Line = format!("\n\t\t\t\t\t\t\"LaunchOptions\"\t\t{}", quoted(&withOverride("", Override)));
    if let Some((Open, _)) = Block {
        return Some(format!("{}{Line}{}", &Source[..Open], &Source[Open..]));
    }
    let Open = Apps?;
    let Made = format!("\n\t\t\t\t\t\"{App}\"\n\t\t\t\t\t{{{Line}\n\t\t\t\t\t}}");
    Some(format!("{}{Made}{}", &Source[..Open], &Source[Open..]))
}

pub fn addLaunchOption(App: &str, Override: &str) -> Result<usize, String> {
    if isRunning() {
        return Err("close Steam first: Steam rewrites its settings when it exits".to_string());
    }
    let mut Changed = 0;
    for Root in roots() {
        let Ok(Users) = fs::read_dir(Root.join("userdata")) else { continue };
        for User in Users.flatten() {
            let File = User.path().join("config").join("localconfig.vdf");
            let Ok(Text) = fs::read_to_string(&File) else { continue };
            let Some(Edited) = editConfig(&Text, App, Override) else { continue };
            if Edited == Text {
                continue;
            }
            let Backup = File.with_extension("vdf.science-backup");
            if !Backup.exists() {
                fs::copy(&File, &Backup).map_err(|Problem| format!("backing up {}: {Problem}", File.display()))?;
            }
            fs::write(&File, Edited).map_err(|Problem| format!("writing {}: {Problem}", File.display()))?;
            Changed += 1;
        }
    }
    if Changed == 0 && launchOptions(App).is_empty() {
        return Err("no Steam user settings were found; add the launch option in Steam yourself".to_string());
    }
    Ok(Changed)
}
