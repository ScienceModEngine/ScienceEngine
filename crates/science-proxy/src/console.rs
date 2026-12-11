use std::sync::Arc;

use science_datatype::{PatchMode, eventPatches, functionFor, patchEvent, seenEvents, unpatchEventsWhere, watchEvents};
use science_engine::paramsOf;
use science_key::{Chord, inputLogging, keyPatches, keybindList, rebind, setInputLogging};
use science_log::{Level, write};

pub const ConsoleSource: &str = "Console";

fn say(Text: &str) {
    write(ConsoleSource, Level::Info, Text);
}

fn complain(Text: &str) {
    write(ConsoleSource, Level::Warn, Text);
}

const HelpLines: &[&str] = &[
    "help                      this list",
    "clear                     clear the console (Ctrl+L)",
    "mods                      loaded mods and load errors",
    "patches                   active event and key patches",
    "events <text>             events seen so far that contain <text>",
    "watch <text> | watch off  log matching events while they run",
    "params <event>            parameters of a seen event",
    "remove <event>            switch an event off (console patch)",
    "restore <event> | all     undo console patches",
    "keys on | off             log key presses and game actions",
    "verbose on | off          show the detailed start-up lines (always in SCIENCE.log)",
    "keybinds                  list keybinds",
    "bind <name> <chord>       rebind, for example: bind OpenConsole F1",
    "fly                       fly around (Space up, Ctrl down); again to stop",
    "noclip                    fly through walls; again to stop",
    "players                   players on the server (operators: kick, ban, unban, bans, op, deop, ops)",
    "kick <name> [reason]      remove a player (operators)",
    "ban <name> [reason]       remove a player and keep them out (operators)",
    "op <name> | deop <name>   give or take operator rights (operators)",
    "give <who> <item> [count] give items, for example: give @s abiotic:duct-tape 5 (operators)",
    "summon <entity> [n] [xyz] spawn creatures in front of you or at x y z (~ = your position)",
    "effect give <who> <effect> [seconds] | effect clear <who> [effect]",
    "god [who] [on|off]        no damage; again to stop",
    "ids items|entities|effects [filter]   list the ids, for example: ids items tape",
    "who: @s you, @p nearest, @a everyone, @r random, or a player name",
];

pub fn run(Text: &str) {
    say(&format!("> {Text}"));
    let Trimmed = Text.trim();
    let (Command, Rest) = Trimmed.split_once(' ').map(|(Command, Rest)| (Command, Rest.trim())).unwrap_or((Trimmed, ""));
    match Command.to_ascii_lowercase().as_str() {
        "help" | "?" => HelpLines.iter().for_each(|Line| say(Line)),
        "clear" | "cls" => crate::ui::clear(),
        "mods" => listMods(),
        Admin if crate::admin::isAdminCommand(Admin) => crate::admin::run(Trimmed),
        "fly" => crate::cheats::command("fly"),
        "noclip" | "ghost" => crate::cheats::command("noclip"),
        "patches" => listPatches(),
        "events" => listEvents(Rest),
        "watch" => watch(Rest),
        "params" => listParams(Rest),
        "remove" => {
            if Rest.is_empty() {
                complain("remove needs an event, for example: remove W_MainMenu_Initial_C:BndEvt__*Quit*");
            } else {
                patchEvent(ConsoleSource, Rest, PatchMode::Remove);
                say(&format!("removed {Rest} (restore {Rest} to undo)"));
            }
        }
        "restore" => {
            let Count = if Rest.eq_ignore_ascii_case("all") || Rest.is_empty() {
                unpatchEventsWhere(|Existing| Existing.Source == ConsoleSource)
            } else {
                unpatchEventsWhere(|Existing| Existing.Source == ConsoleSource && (Existing.Target == Rest || Existing.Id.to_string() == Rest))
            };
            say(&format!("{Count} console patch(es) undone"));
        }
        "keys" => {
            let On = match Rest.to_ascii_lowercase().as_str() {
                "on" => true,
                "off" => false,
                _ => !inputLogging(),
            };
            setInputLogging(On);
            say(if On { "logging keys and game actions" } else { "key logging off" });
        }
        "verbose" => {
            let On = !Rest.eq_ignore_ascii_case("off");
            crate::ui::setVerbose(On);
            say(if On { "showing debug lines" } else { "debug lines hidden" });
        }
        "keybinds" => {
            for Bind in keybindList() {
                let Changed = if !Bind.Bound || Bind.Current != Bind.Default { format!(" (default {})", Bind.Default.describe()) } else { String::new() };
                let Shown = if Bind.Bound { Bind.Current.describe() } else { "unbound".to_string() };
                say(&format!("{} = {Shown}{Changed}", Bind.fullName()));
            }
        }
        "bind" => {
            let Some((Name, ChordText)) = Rest.split_once(' ') else {
                complain("bind <name> <chord>, for example: bind OpenConsole F1");
                return;
            };
            match Chord::parse(ChordText.trim()) {
                Some(Chosen) if rebind(Name.trim(), Chosen) => say(&format!("{} is now {}", Name.trim(), Chosen.describe())),
                Some(_) => complain(&format!("no keybind called {}", Name.trim())),
                None => complain(&format!("unknown key \"{}\"; keys use Unreal names like F1, Tilde, LeftShift", ChordText.trim())),
            }
        }
        _ => complain(&format!("unknown command \"{Command}\"; type help")),
    }
}

fn listMods() {
    let Records = crate::mods::records();
    if Records.is_empty() {
        say("no mods; put mod DLLs in SCIENCE/Mods");
        return;
    }
    for Record in Records {
        let Side = Record.Side.map(|Side| Side.name()).unwrap_or("?");
        let Status = match (&Record.Problem, &Record.Skipped, Record.Loaded) {
            (Some(Problem), _, _) => format!("FAILED: {Problem}"),
            (None, Some(Why), _) => format!("skipped: {Why}"),
            (None, None, true) => "loaded".to_string(),
            (None, None, false) => "not started".to_string(),
        };
        let File = Record.File.file_name().map(|Name| Name.to_string_lossy().into_owned()).unwrap_or_default();
        let Line = format!("{} {} ({}, {Side}, {File}) {Status}", Record.Identity, Record.Version, Record.Name);
        if Record.Problem.is_some() { complain(&Line) } else { say(&Line) }
    }
}

fn listPatches() {
    let Events = eventPatches();
    let Keys = keyPatches();
    if Events.is_empty() && Keys.is_empty() {
        say("no patches");
    }
    for Patch in Events {
        say(&format!("#{} event {} {} by {}", Patch.Id, Patch.Mode.name(), Patch.Target, Patch.Source));
    }
    for Patch in Keys {
        say(&format!("#{} key {} {} by {}", Patch.Id, Patch.Mode.name(), Patch.Target, Patch.Source));
    }
}

fn listEvents(Filter: &str) {
    let Found = seenEvents(Filter, 80);
    for Target in &Found {
        say(Target);
    }
    say(&format!("{} event(s){}", Found.len(), if Found.len() == 80 { " (first 80; narrow the text)" } else { "" }));
}

fn watch(Filter: &str) {
    if Filter.is_empty() || Filter.eq_ignore_ascii_case("off") {
        watchEvents(None);
        say("watch off");
        return;
    }
    let Lower = Filter.to_ascii_lowercase();
    watchEvents(Some(Arc::new(move |Target: &str| Target.to_ascii_lowercase().contains(&Lower))));
    say(&format!("watching events that contain \"{Filter}\" (watch off to stop)"));
}

fn listParams(Target: &str) {
    let Function = functionFor(Target).or_else(|| {
        let Found = seenEvents(Target, 2);
        if Found.len() == 1 { functionFor(&Found[0]) } else { None }
    });
    let Some(Function) = Function else {
        complain("no single seen event matches; use the full name from the events command");
        return;
    };
    let Params = paramsOf(Function);
    if Params.is_empty() {
        say("no parameters");
    }
    for Param in Params.iter() {
        let Kind = if Param.isReturn() { " return" } else if Param.isOut() { " out" } else { "" };
        say(&format!("{} : {} at +{:#x}, {} bytes{Kind}", Param.Name, Param.TypeName, Param.Offset, Param.Size));
    }
}
