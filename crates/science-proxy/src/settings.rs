pub fn setting(Name: &str) -> Option<String> {
    let Folder = science_log::logFolder()?;
    let Text = std::fs::read_to_string(Folder.join("Settings.ini")).ok()?;
    Text.lines()
        .map(str::trim)
        .filter(|Line| !Line.starts_with(';') && !Line.starts_with('['))
        .filter_map(|Line| Line.split_once('='))
        .find(|(Key, _)| Key.trim().eq_ignore_ascii_case(Name))
        .map(|(_, Value)| Value.trim().to_string())
}

pub fn enabled(Name: &str) -> bool {
    enabledOr(Name, false)
}

pub fn enabledOr(Name: &str, Default: bool) -> bool {
    setting(Name).map(|Value| Value.eq_ignore_ascii_case("true") || Value == "1" || Value.eq_ignore_ascii_case("yes")).unwrap_or(Default)
}
