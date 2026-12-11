use crate::engine::{Object, world};
use crate::table::{List, Table, Value};

pub const OptionsTable: &str = "/Game/Blueprints/DataTables/DT_SandboxOptions.DT_SandboxOptions";
pub const WorldSettingsClass: &str = "/Script/AbioticFactor.AbioticWorldSettings";
pub const DefaultSection: &str = "Mods";

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Ruleset {
    Normal = 0,
    NonStandard = 1,
    ExtremelyModified = 2,
    Modded = 3,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Toggle,
    Number,
    Slider,
    Choice,
    ValueChoice,
}

impl Kind {
    fn template(self) -> &'static str {
        match self {
            Kind::Toggle => "AllowPagers",
            Kind::Number => "BaseInventorySize",
            Kind::Slider => "DayNightCycleSpeedMultiplier",
            Kind::Choice => "DeathPenalties",
            Kind::ValueChoice => "DurabilityLossOnDeathMultiplier",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Setting {
    pub Key: String,
    pub Name: String,
    pub Description: String,
    pub Section: String,
    pub Kind: Kind,
    pub Default: String,
    pub Minimum: f64,
    pub Maximum: f64,
    pub Step: f64,
    pub Digits: i32,
    pub Options: Vec<(String, String)>,
    pub Ruleset: Ruleset,
}

fn decimal(Value: f64) -> String {
    format!("{Value:?}")
}

fn digitsOf(Step: f64) -> i32 {
    let mut Digits = 0;
    let mut Scaled = Step.abs();
    while Digits < 4 && (Scaled - Scaled.round()).abs() > 1e-6 {
        Scaled *= 10.0;
        Digits += 1;
    }
    Digits
}

impl Setting {
    fn new(Key: &str, Name: &str, Kind: Kind, Default: String) -> Setting {
        Setting {
            Key: Key.to_string(),
            Name: Name.to_string(),
            Description: String::new(),
            Section: DefaultSection.to_string(),
            Kind,
            Default,
            Minimum: 0.0,
            Maximum: 0.0,
            Step: 1.0,
            Digits: 0,
            Options: Vec::new(),
            Ruleset: Ruleset::Normal,
        }
    }

    pub fn toggle(Key: &str, Name: &str, Default: bool) -> Setting {
        Setting::new(Key, Name, Kind::Toggle, if Default { "True" } else { "False" }.to_string())
    }

    pub fn number(Key: &str, Name: &str, Default: i32, Minimum: i32, Maximum: i32) -> Setting {
        let mut Made = Setting::new(Key, Name, Kind::Number, Default.clamp(Minimum, Maximum).to_string());
        Made.Minimum = Minimum as f64;
        Made.Maximum = Maximum as f64;
        Made
    }

    pub fn slider(Key: &str, Name: &str, Default: f64, Minimum: f64, Maximum: f64, Step: f64) -> Setting {
        let mut Made = Setting::new(Key, Name, Kind::Slider, decimal(Default.clamp(Minimum, Maximum)));
        Made.Minimum = Minimum;
        Made.Maximum = Maximum;
        Made.Step = if Step > 0.0 { Step } else { 0.1 };
        Made.Digits = digitsOf(Made.Step);
        Made
    }

    pub fn choice(Key: &str, Name: &str, Default: usize, Labels: &[&str]) -> Setting {
        let Last = Labels.len().saturating_sub(1);
        let mut Made = Setting::new(Key, Name, Kind::Choice, Default.min(Last).to_string());
        Made.Options = Labels.iter().enumerate().map(|(Index, Label)| (Label.to_string(), Index.to_string())).collect();
        Made.Maximum = Last as f64;
        Made
    }

    pub fn valueChoice(Key: &str, Name: &str, Default: f64, Options: &[(&str, f64)]) -> Setting {
        let mut Made = Setting::new(Key, Name, Kind::ValueChoice, decimal(Default));
        Made.Options = Options.iter().map(|(Label, Value)| (Label.to_string(), decimal(*Value))).collect();
        Made.Minimum = Options.iter().map(|(_, Value)| *Value).fold(f64::INFINITY, f64::min);
        Made.Maximum = Options.iter().map(|(_, Value)| *Value).fold(f64::NEG_INFINITY, f64::max);
        Made
    }

    pub fn describe(mut self, Text: &str) -> Self {
        self.Description = Text.to_string();
        self
    }

    pub fn section(mut self, Heading: &str) -> Self {
        self.Section = Heading.to_string();
        self
    }

    pub fn ruleset(mut self, Value: Ruleset) -> Self {
        self.Ruleset = Value;
        self
    }

    pub fn register(&self) -> bool {
        register(self)
    }
}

pub fn table() -> Option<Table> {
    Table::find(OptionsTable)
}

pub fn exists(Key: &str) -> bool {
    table().map(|Found| Found.has(Key)).unwrap_or(false)
}

pub fn keys() -> Vec<String> {
    table().map(|Found| Found.names()).unwrap_or_default()
}

pub fn option(Key: &str) -> Option<Value> {
    table()?.row(Key)
}

pub fn defaultOf(Key: &str) -> Option<String> {
    option(Key)?.getString("DefaultValue")
}

fn setNumber(Row: &mut Value, Name: &str, Number: f64) -> bool {
    let Some((_, Found)) = Row.slot(Name) else { return false };
    if Found.Size == 4 { Row.set::<f32>(Name, Number as f32) } else { Row.set::<f64>(Name, Number) }
}

fn fillOptions(Row: &Value, Options: &[(String, String)]) -> bool {
    let Some(mut Entries) = Row.list("Options") else { return Options.is_empty() };
    if !Entries.resize(Options.len()) {
        return false;
    }
    for (Index, (Label, Stored)) in Options.iter().enumerate() {
        if let Some(mut Entry) = Entries.element(Index) {
            Entry.setText("Label", Label);
            Entry.setString("Value", Stored);
        }
    }
    true
}

pub fn register(Wanted: &Setting) -> bool {
    let Some(Found) = table() else {
        crate::warn(&format!("sandbox setting {}: the sandbox options table is not loaded", Wanted.Key));
        return false;
    };
    let Some(mut Row) = Found.copyRow(Wanted.Kind.template()) else {
        crate::warn(&format!("sandbox setting {}: template row {} is missing", Wanted.Key, Wanted.Kind.template()));
        return false;
    };
    let Ranged = Wanted.Kind != Kind::Toggle;
    let Whole = matches!(Wanted.Kind, Kind::Number | Kind::Choice);
    let Bound = |Number: f64| if !Ranged { String::new() } else if Whole { (Number as i64).to_string() } else { decimal(Number) };
    Row.setText("DisplayName", &Wanted.Name);
    Row.setText("DisplayDescription", &Wanted.Description);
    Row.setText("SubCategory", &Wanted.Section);
    Row.setBool("bUnimplemented", false);
    Row.set::<u8>("ModifiedRuleset", Wanted.Ruleset as u8);
    Row.setString("DefaultValue", &Wanted.Default);
    Row.setString("MinimumValue", &Bound(Wanted.Minimum));
    Row.setString("MaximumValue", &Bound(Wanted.Maximum));
    if !fillOptions(&Row, &Wanted.Options) {
        crate::warn(&format!("sandbox setting {}: its options could not be written", Wanted.Key));
        return false;
    }
    if matches!(Wanted.Kind, Kind::Number | Kind::Slider)
        && let Some(mut Slider) = Row.field("SliderSettings")
    {
        setNumber(&mut Slider, "MinSliderValue", Wanted.Minimum);
        setNumber(&mut Slider, "MaxSliderValue", Wanted.Maximum);
        setNumber(&mut Slider, "DefaultSliderValue", Wanted.Default.parse::<f64>().unwrap_or(Wanted.Minimum));
        setNumber(&mut Slider, "SliderDelta", Wanted.Step);
        Slider.set::<i32>("SliderFractionalDigits", Wanted.Digits);
        setNumber(&mut Slider, "SliderMultiplier", 1.0);
        setNumber(&mut Slider, "SliderSlideScalar", 1.0);
    }
    Found.add(&Wanted.Key, &Row)
}

pub fn worldSettings() -> Option<Object> {
    let Here = world()?;
    let Found = Here.call("K2_GetWorldSettings", |_| {}).and_then(|mut Result| Result.getObject("ReturnValue"));
    Found.filter(|Settings| Settings.isAPath(WorldSettingsClass))
}

fn storedValues(Settings: Object) -> Option<List> {
    Settings.list("SandboxValues")
}

pub fn values() -> Vec<(String, String)> {
    let Some(Stored) = worldSettings().and_then(storedValues) else { return Vec::new() };
    (0..Stored.len())
        .filter_map(|Index| {
            let Entry = Stored.element(Index)?;
            Some((Entry.getName("Key")?, Entry.getString("Value").unwrap_or_default()))
        })
        .collect()
}

pub fn get(Key: &str) -> Option<String> {
    values().into_iter().find(|(Known, _)| Known.eq_ignore_ascii_case(Key)).map(|(_, Stored)| Stored).or_else(|| defaultOf(Key))
}

pub fn getBool(Key: &str) -> bool {
    get(Key).map(|Stored| matches!(Stored.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes" | "on")).unwrap_or(false)
}

pub fn getFloat(Key: &str) -> f64 {
    get(Key).and_then(|Stored| Stored.trim().parse::<f64>().ok()).unwrap_or(0.0)
}

pub fn getInt(Key: &str) -> i32 {
    get(Key).and_then(|Stored| Stored.trim().parse::<f64>().ok()).map(|Number| Number.round() as i32).unwrap_or(0)
}

pub fn set(Key: &str, Stored: &str) -> bool {
    if !crate::net::isServer() {
        crate::warn(&format!("sandbox setting {Key}: only the server can change sandbox values"));
        return false;
    }
    let Some(Settings) = worldSettings() else { return false };
    let Some(mut List) = storedValues(Settings) else { return false };
    let Existing = (0..List.len()).find(|Index| List.element(*Index).and_then(|Entry| Entry.getName("Key")).is_some_and(|Known| Known.eq_ignore_ascii_case(Key)));
    let Index = match Existing {
        Some(Index) => Index,
        None => match List.push() {
            Some(Index) => Index,
            None => return false,
        },
    };
    let Some(mut Entry) = List.element(Index) else { return false };
    if Existing.is_none() {
        Entry.setName("Key", Key);
    }
    Entry.setString("Value", Stored);
    Settings.markDirty("SandboxValues");
    Settings.call("OnRep_SandboxValues", |_| {});
    true
}

pub fn setBool(Key: &str, Value: bool) -> bool {
    set(Key, if Value { "True" } else { "False" })
}

pub fn setFloat(Key: &str, Value: f64) -> bool {
    set(Key, &decimal(Value))
}

pub fn setInt(Key: &str, Value: i32) -> bool {
    set(Key, &Value.to_string())
}
