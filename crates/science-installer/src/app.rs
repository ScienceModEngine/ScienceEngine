use std::cmp::Ordering;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use eframe::egui::{self, Color32, RichText};

use crate::install::{self, Location, State, Store};
use crate::mods::{self, Package};
use crate::release::{self, Release};
use crate::style::{self, Cyan as Accent, Dim, Green as Good, Orange, Red as Bad, Yellow};
use crate::{selfinstall, steam, tools};
const LogLines: usize = 200;

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    Loader,
    Mods,
    Tools,
}

#[derive(Default)]
struct Shared {
    Releases: Option<Result<Vec<Release>, String>>,
    Log: Vec<String>,
    Working: Option<String>,
    Changed: bool,
    Restart: Option<PathBuf>,
}

struct Place {
    Where: Location,
    State: State,
    Launch: Option<bool>,
    Wipe: bool,
}

struct Pending {
    Packages: Vec<Package>,
    Into: Vec<bool>,
}

enum Action {
    Retry,
    Install(usize),
    Uninstall(usize),
    Play(usize),
    Copy(String),
    AddLaunch(usize),
    UseFolder,
    ReadMods(PathBuf),
    InstallPending(bool),
    CancelPending,
    Toggle(usize, String, bool),
    Move(usize, String, bool),
    AskRemove(usize, String, String),
    Remove,
    CancelRemove,
    CloseNotice,
    InstallSciencify,
    RemoveSciencify,
    Open(PathBuf),
    InstallApp,
    RemoveApp,
    UpdateInstaller,
}

pub struct App {
    Shared: Arc<Mutex<Shared>>,
    Context: egui::Context,
    Places: Vec<Place>,
    Typed: String,
    Tab: Tab,
    Chosen: usize,
    Target: usize,
    ModPath: String,
    Pending: Option<Pending>,
    Gaps: Vec<mods::Missing>,
    Removing: Option<(usize, String, String)>,
    Notice: Option<String>,
    Installed: Vec<mods::Installed>,
    Unmet: Vec<mods::Missing>,
    Sciencify: Option<(PathBuf, String)>,
    Setup: Option<tools::Setup>,
    AppDesktop: bool,
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    Frames: u32,
}

fn place(Where: Location) -> Place {
    Place { State: install::state(&Where.Folder, Where.Kind), Launch: install::launchSet(&Where), Where, Wipe: false }
}

impl App {
    fn new(Context: &egui::Context) -> App {
        style::apply(Context);
        let mut Made = App {
            Shared: Arc::new(Mutex::new(Shared::default())),
            Context: Context.clone(),
            Places: install::locations().into_iter().map(place).collect(),
            Typed: String::new(),
            Tab: Tab::Loader,
            Chosen: 0,
            Target: 0,
            ModPath: String::new(),
            Pending: None,
            Gaps: Vec::new(),
            Removing: None,
            Notice: None,
            Installed: Vec::new(),
            Unmet: Vec::new(),
            Sciencify: None,
            Setup: None,
            AppDesktop: true,
            Frames: 0,
        };
        Made.refreshMods();
        Made.fetch();
        selfinstall::cleanup();
        if let Some(Line) = crate::desktop::register(selfinstall::isInstalled().then(selfinstall::installedExe)) {
            Made.log(Line);
        }
        Made
    }

    fn log(&self, Line: String) {
        if let Ok(mut State) = self.Shared.lock() {
            State.Log.push(Line);
            let Extra = State.Log.len().saturating_sub(LogLines);
            State.Log.drain(..Extra);
        }
    }

    fn fetch(&self) {
        let (Shared, Context) = (self.Shared.clone(), self.Context.clone());
        if let Ok(mut State) = Shared.lock() {
            State.Releases = None;
        }
        std::thread::spawn(move || {
            let Found = release::list();
            if let Ok(mut State) = Shared.lock() {
                if let Err(Problem) = &Found {
                    State.Log.push(format!("releases: {Problem}"));
                }
                State.Releases = Some(Found);
            }
            Context.request_repaint();
        });
    }

    fn job(&self, Label: String, Work: impl FnOnce(&dyn Fn(String)) -> Result<String, String> + Send + 'static) {
        let (Shared, Context) = (self.Shared.clone(), self.Context.clone());
        if let Ok(mut State) = Shared.lock() {
            if State.Working.is_some() {
                return;
            }
            State.Working = Some(Label);
        }
        std::thread::spawn(move || {
            let report = |Line: String| {
                if let Ok(mut State) = Shared.lock() {
                    State.Log.push(Line);
                }
                Context.request_repaint();
            };
            let Outcome = Work(&report);
            if let Ok(mut State) = Shared.lock() {
                State.Log.push(match Outcome {
                    Ok(Line) => Line,
                    Err(Problem) => format!("error: {Problem}"),
                });
                State.Working = None;
                State.Changed = true;
            }
            Context.request_repaint();
        });
    }

    fn release(&self) -> Option<Release> {
        let State = self.Shared.lock().ok()?;
        State.Releases.as_ref()?.as_ref().ok()?.get(self.Chosen).cloned()
    }

    fn refreshMods(&mut self) {
        self.Target = self.Target.min(self.Places.len().saturating_sub(1));
        let Folder = self.Places.get(self.Target).map(|Item| Item.Where.Folder.clone());
        self.Installed = Folder.as_deref().map(mods::ordered).unwrap_or_default();
        self.Unmet = Folder.as_deref().map(mods::unmet).unwrap_or_default();
    }

    fn refresh(&mut self) {
        for Item in &mut self.Places {
            Item.State = install::state(&Item.Where.Folder, Item.Where.Kind);
            Item.Launch = install::launchSet(&Item.Where);
        }
        self.refreshMods();
        if self.Tab == Tab::Tools {
            self.Sciencify = tools::installedSciencify();
            self.Setup = Some(tools::setup());
        }
    }

    fn readMods(&mut self, Source: PathBuf) {
        match mods::open(&Source) {
            Ok((Packages, Problems)) => {
                for Problem in &Problems {
                    self.log(format!("skipped: {Problem}"));
                }
                if !Problems.is_empty() {
                    self.Notice = Some(format!("Some parts of {} are not mods and were skipped:\n\n{}", Source.display(), Problems.join("\n")));
                }
                let Into = self.Places.iter().enumerate().map(|(Index, _)| Index == self.Target).collect();
                self.log(format!("found {} mod(s) in {}", Packages.len(), Source.display()));
                self.Pending = Some(Pending { Packages, Into });
            }
            Err(Problem) => {
                self.log(format!("error: {Problem}"));
                self.Notice = Some(Problem);
            }
        }
    }

    fn installPending(&mut self, Force: bool) {
        let Some(Waiting) = self.Pending.take() else { return };
        if !Force {
            let mut Gaps = Vec::new();
            for (Index, Item) in self.Places.iter().enumerate() {
                if Waiting.Into.get(Index).copied().unwrap_or(false) {
                    let Fitting: Vec<Package> = Waiting.Packages.iter().filter(|Found| !Item.Where.Kind.IsServer || Found.About.forServer()).cloned().collect();
                    Gaps.extend(mods::missing(&Item.Where.Folder, &Fitting));
                }
            }
            if !Gaps.is_empty() {
                self.Gaps = Gaps;
                self.Pending = Some(Waiting);
                return;
            }
        }
        for (Index, Item) in self.Places.iter().enumerate() {
            if !Waiting.Into.get(Index).copied().unwrap_or(false) {
                continue;
            }
            for Found in &Waiting.Packages {
                if Item.Where.Kind.IsServer && !Found.About.forServer() {
                    continue;
                }
                let Line = match mods::install(&Item.Where.Folder, Found) {
                    Ok(Line) => format!("{Line} ({})", Item.Where.Kind.Label),
                    Err(Problem) => format!("error: {Problem}"),
                };
                self.log(Line);
            }
        }
        self.refreshMods();
    }

    fn apply(&mut self, Chosen: Action) {
        match Chosen {
            Action::Retry => self.fetch(),
            Action::Install(Index) => {
                let (Some(Item), Some(Wanted)) = (self.Places.get(Index), self.release()) else { return };
                let Where = Item.Where.clone();
                self.job(format!("Installing SCIENCE! {}", Wanted.version()), move |report| install::install(&Where.Folder, Where.Kind, &Wanted, report));
            }
            Action::Uninstall(Index) => {
                let Some(Item) = self.Places.get(Index) else { return };
                let (Where, Wipe) = (Item.Where.clone(), Item.Wipe);
                self.job("Removing SCIENCE!".to_string(), move |_| install::uninstall(&Where.Folder, Where.Kind, Wipe));
            }
            Action::Play(Index) => {
                if let Some(Item) = self.Places.get(Index)
                    && let Err(Problem) = install::play(&Item.Where)
                {
                    self.log(format!("error: {Problem}"));
                }
            }
            Action::Copy(Text) => {
                self.Context.copy_text(Text);
                self.log("copied".to_string());
            }
            Action::AddLaunch(Index) => {
                let Some(Item) = self.Places.get(Index) else { return };
                let Line = match steam::addLaunchOption(Item.Where.Kind.App, Item.Where.Kind.Override) {
                    Ok(Count) => format!("launch option added for {Count} Steam user(s)"),
                    Err(Problem) => format!("error: {Problem}"),
                };
                self.log(Line);
                self.refresh();
            }
            Action::UseFolder => match install::locate(&PathBuf::from(self.Typed.trim())) {
                Some(Found) => {
                    self.log(format!("using {}", Found.Folder.display()));
                    self.Places.push(place(Found));
                    self.Typed.clear();
                    self.refreshMods();
                }
                None => self.Notice = Some(format!("{} is not an Abiotic Factor game or dedicated server folder.", self.Typed.trim())),
            },
            Action::ReadMods(Source) => self.readMods(Source),
            Action::InstallPending(Force) => {
                self.Gaps.clear();
                self.installPending(Force);
            }
            Action::CancelPending => {
                self.Gaps.clear();
                self.Pending = None;
            }
            Action::Toggle(Index, Identity, On) => {
                if let Some(Item) = self.Places.get(Index)
                    && let Err(Problem) = mods::setEnabled(&Item.Where.Folder, &Identity, On)
                {
                    self.log(format!("error: {Problem}"));
                }
                self.refreshMods();
            }
            Action::Move(Index, Identity, Up) => {
                if let Some(Item) = self.Places.get(Index)
                    && let Err(Problem) = mods::moveMod(&Item.Where.Folder, &Identity, Up)
                {
                    self.log(format!("error: {Problem}"));
                }
                self.refreshMods();
            }
            Action::AskRemove(Index, Entry, Title) => self.Removing = Some((Index, Entry, Title)),
            Action::Remove => {
                if let Some((Index, Entry, _)) = self.Removing.take()
                    && let Some(Item) = self.Places.get(Index)
                {
                    let Line = mods::remove(&Item.Where.Folder, &Entry).unwrap_or_else(|Problem| format!("error: {Problem}"));
                    self.log(Line);
                }
                self.refreshMods();
                if !self.Unmet.is_empty() {
                    self.Notice = Some(format!("Some installed mods now miss what they need:\n\n{}", self.Unmet.iter().map(|Gap| format!("{} needs {}", Gap.Mod, Gap.Needs)).collect::<Vec<_>>().join("\n")));
                }
            }
            Action::CancelRemove => self.Removing = None,
            Action::CloseNotice => self.Notice = None,
            Action::InstallSciencify => {
                let Some(Wanted) = self.release() else { return };
                self.job(format!("Installing Sciencify {}", Wanted.version()), move |report| tools::installSciencify(&Wanted, report));
            }
            Action::RemoveSciencify => {
                let Line = tools::removeSciencify().unwrap_or_else(|Problem| format!("error: {Problem}"));
                self.log(Line);
                self.refresh();
            }
            Action::InstallApp => {
                let Desktop = self.AppDesktop;
                self.job("Installing the installer".to_string(), move |_| selfinstall::install(Desktop));
            }
            Action::RemoveApp => {
                let Line = selfinstall::uninstall().unwrap_or_else(|Problem| format!("error: {Problem}"));
                self.log(Line);
            }
            Action::UpdateInstaller => {
                let Newest = self.Shared.lock().ok().and_then(|State| State.Releases.as_ref().and_then(|Found| Found.as_ref().ok()).and_then(|List| selfinstall::newer(List)));
                let Some(Wanted) = Newest else { return };
                let Shared = self.Shared.clone();
                self.job(format!("Updating the installer to {}", Wanted.Tag), move |report| {
                    let Target = selfinstall::update(&Wanted, report)?;
                    if selfinstall::runningInstalled() || std::env::current_exe().ok().as_ref() == Some(&Target) {
                        if let Ok(mut State) = Shared.lock() {
                            State.Restart = Some(Target.clone());
                        }
                        return Ok(format!("the installer is updated to {}; restarting", Wanted.Tag));
                    }
                    Ok(format!("the installed installer at {} is updated to {}", Target.display(), Wanted.Tag))
                });
            }
            Action::Open(Folder) => {
                let _ = std::fs::create_dir_all(&Folder);
                if let Err(Problem) = steam::open(&Folder.to_string_lossy()) {
                    self.log(format!("error: {Problem}"));
                }
            }
        }
    }

    #[cfg(debug_assertions)]
    fn snapshot(&mut self) {
        let Some(Target) = std::env::var_os("SCIENCE_INSTALLER_SNAPSHOT").map(PathBuf::from) else { return };
        self.Frames += 1;
        self.Context.request_repaint();
        if self.Frames == 1 {
            self.Tab = match std::env::var("SCIENCE_INSTALLER_TAB").unwrap_or_default().as_str() {
                "mods" => Tab::Mods,
                "tools" => Tab::Tools,
                _ => Tab::Loader,
            };
            if self.Tab == Tab::Tools {
                self.Sciencify = tools::installedSciencify();
                self.Setup = Some(tools::setup());
            }
            if let Some(Source) = std::env::var_os("SCIENCE_INSTALLER_OPEN") {
                self.readMods(PathBuf::from(Source));
            }
        }
        if self.Frames == 90 {
            let Context = self.Context.clone();
            self.Context.request_screenshot(move |Image| {
                let mut Bytes = format!("P6\n{} {}\n255\n", Image.size[0], Image.size[1]).into_bytes();
                for Pixel in &Image.pixels {
                    Bytes.extend_from_slice(&[Pixel.r(), Pixel.g(), Pixel.b()]);
                }
                let _ = std::fs::write(&Target, Bytes);
                Context.send_viewport_cmd(egui::ViewportCommand::Close);
            });
        }
    }

    #[cfg(not(debug_assertions))]
    fn snapshot(&mut self) {}

    fn header(&mut self, ui: &mut egui::Ui, Actions: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            ui.label(style::title("SCIENCE!", 40.0).color(Accent));
            ui.vertical(|ui| {
                ui.add_space(10.0);
                ui.label(style::bold("MOD LOADER INSTALLER", 13.0).color(Orange).extra_letter_spacing(2.0));
                ui.label(RichText::new("for Abiotic Factor").small().color(Dim));
            });
        });
        let Releases = self.Shared.lock().ok().and_then(|State| State.Releases.clone());
        ui.horizontal(|ui| match Releases {
            None => {
                ui.spinner();
                ui.label("Checking GitHub for releases...");
            }
            Some(Err(Problem)) => {
                ui.label(RichText::new(Problem).color(Bad));
                if ui.add(style::secondary("Try again")).clicked() {
                    Actions.push(Action::Retry);
                }
            }
            Some(Ok(List)) => {
                if self.Chosen >= List.len() {
                    self.Chosen = List.iter().position(|Found| !Found.Prerelease).unwrap_or(0);
                }
                let label = |Found: &Release| format!("{} ({}){}", Found.Tag, Found.Published, if Found.Prerelease { ", test build" } else { "" });
                ui.label("Version:");
                egui::ComboBox::from_id_salt("release").selected_text(label(&List[self.Chosen])).show_ui(ui, |ui| {
                    for (Index, Found) in List.iter().enumerate() {
                        ui.selectable_value(&mut self.Chosen, Index, label(Found));
                    }
                });
                ui.hyperlink_to("release notes", &List[self.Chosen].Page);
            }
        });
        ui.add_space(8.0);
        let Newer = self.Shared.lock().ok().and_then(|State| State.Releases.as_ref().and_then(|Found| Found.as_ref().ok()).and_then(|List| selfinstall::newer(List)));
        if let Some(Found) = Newer.filter(|_| selfinstall::isInstalled()) {
            ui.horizontal(|ui| {
                ui.label(style::bold(format!("Installer {} is out (you have {}).", Found.Tag, selfinstall::version()), 14.0).color(Yellow));
                if ui.add(style::primary("Update installer")).clicked() {
                    Actions.push(Action::UpdateInstaller);
                }
            });
        }
        ui.horizontal(|ui| {
            for (Shown, Chosen) in [("SCIENCE!", Tab::Loader), ("Mods", Tab::Mods), ("Tools", Tab::Tools)] {
                if style::tab(ui, self.Tab == Chosen, Shown) {
                    self.Tab = Chosen;
                    if Chosen == Tab::Tools {
                        self.Sciencify = tools::installedSciencify();
                        self.Setup = Some(tools::setup());
                    }
                }
            }
        });
        ui.add_space(8.0);
    }

    fn loaderTab(&mut self, ui: &mut egui::Ui, Actions: &mut Vec<Action>, Busy: bool) {
        let Wanted = self.release();
        if self.Places.is_empty() {
            ui.label("Abiotic Factor was not found in your Steam or Epic libraries.");
        }
        for (Index, Item) in self.Places.iter_mut().enumerate() {
            style::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(style::title(Item.Where.Kind.Label, 20.0).color(Accent));
                    ui.label(style::bold(Item.Where.Store.label().to_uppercase(), 12.0).color(Orange).extra_letter_spacing(1.0));
                });
                ui.label(RichText::new(Item.Where.Folder.display().to_string()).small().color(Dim));
                let (Text, Color, Verb) = statusOf(&Item.State, Wanted.as_ref());
                ui.label(style::bold(Text, 15.0).color(Color));
                ui.horizontal(|ui| {
                    let Foreign = matches!(Item.State, State::Foreign(_));
                    let Label = match &Wanted {
                        Some(Found) => format!("{Verb} {}", Found.Tag),
                        None => Verb.to_string(),
                    };
                    if ui.add_enabled(!Busy && !Foreign && Wanted.is_some(), style::primary(Label)).clicked() {
                        Actions.push(Action::Install(Index));
                    }
                    let Installed = matches!(Item.State, State::Installed(_));
                    if ui.add_enabled(!Busy && (Installed || Item.Wipe), style::danger("Uninstall")).clicked() {
                        Actions.push(Action::Uninstall(Index));
                    }
                    ui.checkbox(&mut Item.Wipe, "also delete mods, settings and logs");
                });
                ui.horizontal(|ui| {
                    if !Item.Where.Kind.IsServer && Item.Where.Store != Store::Folder && ui.add(style::secondary("Play")).clicked() {
                        Actions.push(Action::Play(Index));
                    }
                    if ui.add(style::secondary("Open folder")).clicked() {
                        Actions.push(Action::Open(Item.Where.Folder.join("SCIENCE")));
                    }
                });
                if let Some(Help) = install::launchHelp(&Item.Where) {
                    ui.add_space(4.0);
                    ui.label(Help);
                    let Line = install::launchText(&Item.Where);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&Line).monospace().color(Accent));
                        if ui.add(style::secondary("Copy")).clicked() {
                            Actions.push(Action::Copy(Line.clone()));
                        }
                    });
                    match Item.Launch {
                        Some(true) => {
                            ui.label(RichText::new("Set in Steam.").color(Good));
                        }
                        Some(false) => {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Not set in Steam yet.").color(Bad));
                                let Closed = !steam::isRunning();
                                if ui.add_enabled(Closed, egui::Button::new("Add it to Steam for me")).clicked() {
                                    Actions.push(Action::AddLaunch(Index));
                                }
                                if !Closed {
                                    ui.label(RichText::new("(close Steam first)").color(Dim));
                                }
                            });
                        }
                        None => {}
                    }
                }
            });
            ui.add_space(6.0);
        }
        ui.horizontal(|ui| {
            ui.label("Another folder:");
            ui.add(egui::TextEdit::singleline(&mut self.Typed).hint_text("the game or server folder").desired_width(300.0));
            if ui.add_enabled(!self.Typed.trim().is_empty(), style::secondary("Use")).clicked() {
                Actions.push(Action::UseFolder);
            }
        });
    }

    fn modsTab(&mut self, ui: &mut egui::Ui, Actions: &mut Vec<Action>) {
        if self.Places.is_empty() {
            ui.label("Find the game on the SCIENCE! tab first.");
            return;
        }
        let Before = self.Target;
        ui.horizontal_wrapped(|ui| {
            ui.label("Mods of:");
            for (Index, Item) in self.Places.iter().enumerate() {
                ui.selectable_value(&mut self.Target, Index, format!("{} ({})", Item.Where.Kind.Label, Item.Where.Store.label()));
            }
        });
        if Before != self.Target {
            self.refreshMods();
        }
        ui.add_space(4.0);
        style::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(style::title("Add mods", 18.0).color(Accent));
            ui.label(RichText::new("Drop a .scimod, .zip, .rar or .7z file or a mod folder on this window, or enter its path. Every mod in it is found, also in subfolders.").color(Dim));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.ModPath).hint_text("path to a mod file or folder").desired_width(360.0));
                if ui.add_enabled(!self.ModPath.trim().is_empty(), style::secondary("Open")).clicked() {
                    Actions.push(Action::ReadMods(PathBuf::from(self.ModPath.trim())));
                }
            });
        });
        if let Some(Waiting) = &mut self.Pending {
            ui.add_space(4.0);
            style::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(style::title(format!("Ready to install {} mod(s)", Waiting.Packages.len()), 18.0).color(Yellow));
                for Found in &Waiting.Packages {
                    let About = &Found.About;
                    ui.label(format!(
                        "{}  {}  {}{}",
                        About.title(),
                        About.Version.clone().unwrap_or_default(),
                        About.Identity,
                        About.Side.as_ref().map(|Side| format!(", {Side} side")).unwrap_or_default()
                    ));
                    if !About.Depends.is_empty() {
                        ui.label(RichText::new(format!("    needs {}", About.Depends.join(", "))).color(Dim));
                    }
                }
                ui.label("Install into:");
                for (Index, Item) in self.Places.iter().enumerate() {
                    if let Some(On) = Waiting.Into.get_mut(Index) {
                        ui.checkbox(On, format!("{} ({})", Item.Where.Kind.Label, Item.Where.Store.label()));
                    }
                }
                ui.horizontal(|ui| {
                    if ui.add_enabled(Waiting.Into.iter().any(|On| *On), style::primary("Install")).clicked() {
                        Actions.push(Action::InstallPending(false));
                    }
                    if ui.add(style::secondary("Cancel")).clicked() {
                        Actions.push(Action::CancelPending);
                    }
                });
            });
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(style::title(format!("Installed mods ({})", self.Installed.len()), 18.0).color(Accent));
            if let Some(Item) = self.Places.get(self.Target)
                && ui.add(style::secondary("Open mods folder")).clicked()
            {
                Actions.push(Action::Open(mods::modsFolder(&Item.Where.Folder)));
            }
        });
        for Gap in &self.Unmet {
            ui.label(RichText::new(format!("{} needs {}, which is not installed", Gap.Mod, Gap.Needs)).color(Bad));
        }
        if self.Installed.is_empty() {
            ui.label(RichText::new("No mods yet.").color(Dim));
        }
        if !self.Installed.is_empty() {
            ui.label(RichText::new("Mods start from top to bottom. A mod always starts after the mods it needs, wherever it is in the list.").small().color(Dim));
        }
        let Movable: Vec<String> = self.Installed.iter().filter_map(|Item| Item.About.as_ref().map(|About| About.Identity.clone())).collect();
        for Item in &self.Installed {
            style::row().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let mut On = Item.Enabled;
                    match &Item.About {
                        Some(About) => {
                            if ui.checkbox(&mut On, "").on_hover_text("load this mod").changed() {
                                Actions.push(Action::Toggle(self.Target, About.Identity.clone(), On));
                            }
                        }
                        None => {
                            ui.add_enabled(false, egui::Checkbox::new(&mut On, ""));
                        }
                    }
                    ui.vertical(|ui| {
                        ui.label(style::bold(Item.title(), 15.0).color(if Item.Enabled { style::Text } else { Dim }));
                        let Detail = match &Item.About {
                            Some(About) => format!("{}  {}{}", About.Identity, About.Version.clone().unwrap_or_default(), if Item.Enabled { "" } else { "  (off)" }),
                            None => format!("{} (no Science.toml)", Item.Entry),
                        };
                        ui.label(RichText::new(Detail).small().color(Dim));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(style::danger("Remove")).clicked() {
                            Actions.push(Action::AskRemove(self.Target, Item.Entry.clone(), Item.title()));
                        }
                        if let Some(About) = &Item.About {
                            let Position = Movable.iter().position(|Known| *Known == About.Identity);
                            let Last = Movable.len().saturating_sub(1);
                            if ui.add_enabled(Position.is_some_and(|At| At < Last), style::secondary("Down")).on_hover_text("start later").clicked() {
                                Actions.push(Action::Move(self.Target, About.Identity.clone(), false));
                            }
                            if ui.add_enabled(Position.is_some_and(|At| At > 0), style::secondary("Up")).on_hover_text("start earlier").clicked() {
                                Actions.push(Action::Move(self.Target, About.Identity.clone(), true));
                            }
                        }
                    });
                });
            });
        }
    }

    fn toolsTab(&mut self, ui: &mut egui::Ui, Actions: &mut Vec<Action>, Busy: bool) {
        let Wanted = self.release();
        let Installed = selfinstall::isInstalled();
        style::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(style::title("The installer", 22.0).color(Accent));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if Installed {
                        style::badge(ui, &format!("INSTALLED {}", selfinstall::version()), Good);
                    } else {
                        style::badge(ui, &format!("VERSION {}", selfinstall::version()), Dim);
                    }
                });
            });
            if Installed {
                ui.label(format!("Installed at {}.", short(&selfinstall::installedExe())));
                ui.horizontal(|ui| {
                    if ui.add_enabled(!Busy, style::secondary("Make the shortcuts again")).clicked() {
                        Actions.push(Action::InstallApp);
                    }
                    if ui.add_enabled(!Busy, style::danger("Remove the app")).clicked() {
                        Actions.push(Action::RemoveApp);
                    }
                });
            } else {
                ui.label(if cfg!(windows) { "Install it as an app: it is copied to your programs folder and added to the Start menu, so you can open it any time and it can update itself." } else { "Install it as an app: it is copied to your home folder and added to your app menu, so you can open it any time and it can update itself." });
                ui.horizontal(|ui| {
                    if ui.add_enabled(!Busy, style::primary(if cfg!(windows) { "Add to the Start menu" } else { "Add to the app menu" })).clicked() {
                        Actions.push(Action::InstallApp);
                    }
                    ui.checkbox(&mut self.AppDesktop, "and a desktop shortcut");
                });
            }
            ui.label(RichText::new(if cfg!(windows) { "To pin it to the taskbar, right-click SCIENCE! Installer in the Start menu and choose Pin to taskbar." } else { "To pin it to your taskbar or dock, open it from the app menu, right-click its icon and pin it." }).small().color(Dim));
        });
        ui.add_space(8.0);
        style::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(style::title("Sciencify", 22.0).color(Accent));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match &self.Sciencify {
                    Some((_, Version)) => style::badge(ui, &format!("INSTALLED {Version}"), Good),
                    None => style::badge(ui, "NOT INSTALLED", Dim),
                });
            });
            ui.label("The build tool for SCIENCE! mods. It makes new mod projects, builds them, packs .scimod files to share, and writes the type files other mods use to call a library.");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let Label = match (&Wanted, &self.Sciencify) {
                    (Some(Found), Some(_)) => format!("Update to {}", Found.Tag),
                    (Some(Found), None) => format!("Install {}", Found.Tag),
                    (None, _) => "Install".to_string(),
                };
                if ui.add_enabled(!Busy && Wanted.is_some(), style::primary(Label)).clicked() {
                    Actions.push(Action::InstallSciencify);
                }
                if self.Sciencify.is_some() && ui.add_enabled(!Busy, style::danger("Remove")).clicked() {
                    Actions.push(Action::RemoveSciencify);
                }
                ui.label(RichText::new(format!("into {}", short(&tools::folder()))).small().color(Dim));
            });
        });
        ui.add_space(8.0);
        if let Some(Found) = &self.Setup {
            style::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(style::title("Setup for making mods", 18.0).color(Accent));
                ui.label(RichText::new("Mods are written in Rust and built for Windows, also on Linux.").color(Dim));
                ui.add_space(4.0);
                let Rust = Found.Cargo.clone().map(|Version| Version.split(" (").next().unwrap_or(&Version).to_string());
                let mut Copied = Vec::new();
                Copied.extend(style::check(ui, Rust.is_some(), "Rust", Rust.as_deref().unwrap_or("install it from rustup.rs"), None));
                if !cfg!(windows) {
                    Copied.extend(style::check(ui, Found.WindowsTarget, "Windows build target", if Found.WindowsTarget { "x86_64-pc-windows-gnu" } else { "run this command:" }, (!Found.WindowsTarget).then_some("rustup target add x86_64-pc-windows-gnu")));
                    Copied.extend(style::check(ui, Found.Linker, "MinGW linker", if Found.Linker { "x86_64-w64-mingw32-gcc" } else { "install mingw-w64-gcc (Arch), gcc-mingw-w64-x86-64 (Debian, Ubuntu) or mingw64-gcc (Fedora)" }, None));
                }
                let Folder = short(&tools::folder());
                Copied.extend(style::check(ui, Found.OnPath, "Sciencify on your PATH", if Found.OnPath { "ready to run from any terminal" } else { "add this folder to your PATH:" }, (!Found.OnPath).then_some(Folder.as_str())));
                Actions.extend(Copied.into_iter().map(Action::Copy));
            });
            ui.add_space(8.0);
        }
        style::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(style::title("Your first mod", 18.0).color(Accent));
            for (Note, Command) in [
                ("Make a project", "sciencify new my-mod --identity yourname.mymod --name \"My Mod\""),
                ("Build it and put it in the game", "sciencify install"),
                ("Pack it to share", "sciencify package"),
            ] {
                ui.label(RichText::new(Note).color(Dim));
                ui.horizontal(|ui| {
                    ui.label(RichText::new(Command).monospace().color(Yellow));
                    if ui.add(style::secondary("Copy")).clicked() {
                        Actions.push(Action::Copy(Command.to_string()));
                    }
                });
            }
            ui.add_space(4.0);
            ui.hyperlink_to("Read the SCIENCE! docs", "https://github.com/ScienceModEngine/ScienceEngine/tree/main/docs/pages");
        });
    }

    fn popups(&mut self, Actions: &mut Vec<Action>) {
        let Context = self.Context.clone();
        if !self.Gaps.is_empty() {
            egui::Modal::new(egui::Id::unique("dependencies")).show(&Context, |ui| {
                ui.label(style::title("Missing dependencies", 22.0).color(Bad));
                ui.label("These mods need other mods that are not installed:");
                for Gap in &self.Gaps {
                    ui.label(format!("{} needs {}", Gap.Mod, Gap.Needs));
                }
                ui.label(RichText::new("They will fail to load until those are installed too.").color(Dim));
                ui.horizontal(|ui| {
                    if ui.add(style::primary("Install anyway")).clicked() {
                        Actions.push(Action::InstallPending(true));
                    }
                    if ui.add(style::secondary("Cancel")).clicked() {
                        Actions.push(Action::CancelPending);
                    }
                });
            });
        }
        if let Some((_, _, Title)) = &self.Removing {
            egui::Modal::new(egui::Id::unique("remove")).show(&Context, |ui| {
                ui.label(style::title(format!("Remove {Title}?"), 22.0).color(Yellow));
                ui.label("Its files are deleted from the mods folder.");
                ui.horizontal(|ui| {
                    if ui.add(style::danger("Remove")).clicked() {
                        Actions.push(Action::Remove);
                    }
                    if ui.add(style::secondary("Cancel")).clicked() {
                        Actions.push(Action::CancelRemove);
                    }
                });
            });
        }
        if let Some(Text) = &self.Notice {
            let Shown = egui::Modal::new(egui::Id::unique("notice")).show(&Context, |ui| {
                ui.set_max_width(460.0);
                ui.label(Text);
                if ui.add(style::primary("OK")).clicked() {
                    Actions.push(Action::CloseNotice);
                }
            });
            if Shown.should_close() {
                Actions.push(Action::CloseNotice);
            }
        }
    }
}

fn short(Folder: &std::path::Path) -> String {
    let Text = Folder.display().to_string();
    match std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }) {
        Ok(Home) if !Home.is_empty() && Text.starts_with(&Home) => format!("~{}", &Text[Home.len()..]),
        _ => Text,
    }
}

fn statusOf(Found: &State, Wanted: Option<&Release>) -> (String, Color32, &'static str) {
    match Found {
        State::NotInstalled => ("SCIENCE! is not installed.".to_string(), Dim, "Install"),
        State::Foreign(File) => (format!("{File} belongs to another program; SCIENCE! will not replace it."), Bad, "Install"),
        State::Installed(Known) => match (&Known.Version, Wanted) {
            (Some(Have), Some(New)) => match release::compare(Have, New.version()) {
                Ordering::Less => (format!("SCIENCE! {Have} is installed; {} is out.", New.Tag), Yellow, "Update to"),
                Ordering::Equal => (format!("SCIENCE! {Have} is installed and up to date."), Good, "Reinstall"),
                Ordering::Greater => (format!("SCIENCE! {Have} is installed."), Good, "Switch to"),
            },
            (Some(Have), None) => (format!("SCIENCE! {Have} is installed."), Good, "Install"),
            (None, _) => ("SCIENCE! is installed (version unknown).".to_string(), Yellow, "Update to"),
        },
    }
}

fn roundButton(ui: &mut egui::Ui, Center: egui::Pos2, Id: &str, Hover: egui::Color32) -> (egui::Response, egui::Color32) {
    let Area = egui::Rect::from_center_size(Center, egui::vec2(26.0, 26.0));
    let Response = ui.interact(Area, ui.scope_id().with(Id), egui::Sense::click());
    let Hovered = Response.hovered();
    ui.painter().circle_filled(Center, 13.0, if Hovered { Hover } else { egui::Color32::from_rgb(24, 62, 68) });
    (Response, if Hovered { egui::Color32::WHITE } else { style::Text })
}

fn titleBar(ui: &mut egui::Ui) {
    let (Bar, Drag) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::click_and_drag());
    if Drag.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    let Painter = ui.painter().clone();
    Painter.text(egui::pos2(Bar.left() + 18.0, Bar.center().y), egui::Align2::LEFT_CENTER, "SCIENCE! INSTALLER", egui::FontId::new(12.0, egui::FontFamily::Proportional), Dim);
    let Close = egui::pos2(Bar.right() - 24.0, Bar.center().y);
    let (Pressed, Mark) = roundButton(ui, Close, "close", egui::Color32::from_rgb(200, 70, 70));
    let Size = 5.0;
    Painter.line_segment([Close + egui::vec2(-Size, -Size), Close + egui::vec2(Size, Size)], egui::Stroke::new(2.2, Mark));
    Painter.line_segment([Close + egui::vec2(-Size, Size), Close + egui::vec2(Size, -Size)], egui::Stroke::new(2.2, Mark));
    if Pressed.clicked() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
    let Shrink = egui::pos2(Bar.right() - 58.0, Bar.center().y);
    let (Hidden, Line) = roundButton(ui, Shrink, "minimize", egui::Color32::from_rgb(40, 100, 108));
    Painter.line_segment([Shrink + egui::vec2(-Size, 0.0), Shrink + egui::vec2(Size, 0.0)], egui::Stroke::new(2.2, Line));
    if Hidden.clicked() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
}

fn resizeGrip(ui: &mut egui::Ui) {
    let Corner = ui.max_rect().right_bottom();
    let Area = egui::Rect::from_min_max(Corner - egui::vec2(18.0, 18.0), Corner);
    let Response = ui.interact(Area, ui.scope_id().with("resize"), egui::Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeNwSe);
    for Step in [6.0, 10.0, 14.0] {
        ui.painter().line_segment([egui::pos2(Corner.x - Step, Corner.y - 3.0), egui::pos2(Corner.x - 3.0, Corner.y - Step)], egui::Stroke::new(1.5, style::CardEdge));
    }
    if Response.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::BeginResize(egui::ResizeDirection::SouthEast));
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.snapshot();
        let (Busy, Changed, Restart) = self.Shared.lock().map(|mut State| (State.Working.is_some(), std::mem::take(&mut State.Changed), State.Restart.take())).unwrap_or((false, false, None));
        if let Some(Exe) = Restart
            && selfinstall::relaunch(&Exe)
        {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if Changed {
            self.refresh();
        }
        let Dropped: Vec<PathBuf> = ui.input(|Input| Input.raw.dropped_files.iter().map(|File| File.path().to_path_buf()).collect());
        let mut Actions: Vec<Action> = Dropped.into_iter().map(Action::ReadMods).collect();
        if !Actions.is_empty() {
            self.Tab = Tab::Mods;
        }
        let (Working, Log) = self.Shared.lock().map(|State| (State.Working.clone(), State.Log.clone())).unwrap_or_default();
        let Radius = style::WindowRadius;
        let Window = egui::Frame::new().fill(style::Background).stroke(egui::Stroke::new(1.0, style::CardEdge)).corner_radius(egui::CornerRadius::same(Radius));
        egui::CentralPanel::default().frame(Window).show(ui, |ui| {
        titleBar(ui);
        let Bottom = egui::CornerRadius { nw: 0, ne: 0, sw: Radius, se: Radius };
        egui::Panel::bottom("log").frame(egui::Frame::new().fill(style::Field).corner_radius(Bottom).inner_margin(egui::Margin::symmetric(18, 8))).show(ui, |ui| {
            ui.add_space(4.0);
            if let Some(Label) = &Working {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(Label);
                });
            }
            egui::ScrollArea::vertical().max_height(110.0).stick_to_bottom(true).auto_shrink([false, true]).show(ui, |ui| {
                for Line in &Log {
                    ui.label(RichText::new(Line).small().color(if Line.starts_with("error") { Bad } else { Dim }));
                }
            });
            resizeGrip(ui);
        });
        egui::CentralPanel::default().frame(egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 18, top: 0, bottom: 8 })).show(ui, |ui| {
            self.header(ui, &mut Actions);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.Tab {
                Tab::Loader => self.loaderTab(ui, &mut Actions, Busy),
                Tab::Mods => self.modsTab(ui, &mut Actions),
                Tab::Tools => self.toolsTab(ui, &mut Actions, Busy),
            });
        });
        });
        self.popups(&mut Actions);
        for Chosen in Actions {
            self.apply(Chosen);
        }
    }
}

pub fn run() -> ExitCode {
    let Options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("SCIENCE! Installer")
            .with_app_id("science-installer")
            .with_inner_size([700.0, 780.0])
            .with_min_inner_size([540.0, 500.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_drag_and_drop(true)
            .with_icon(Arc::new(egui::IconData { rgba: include_bytes!("../icon/icon-64.rgba").to_vec(), width: 64, height: 64 })),
        ..Default::default()
    };
    match eframe::run_native("SCIENCE! Installer", Options, Box::new(|Creation| Ok(Box::new(App::new(&Creation.egui_ctx))))) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Problem) => {
            eprintln!("error: {Problem}");
            ExitCode::FAILURE
        }
    }
}
