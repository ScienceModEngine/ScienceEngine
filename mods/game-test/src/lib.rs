#![allow(non_snake_case, non_upper_case_globals)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use science::player::{Limb, Player, Stat};
use science::recipes::{Category, Recipe};
use science::entities::{Armor, BreakApart, Entity, IgnorePlayers, Regenerate};
use science::loot::Drop;
use science::npcs::{self, Faction, Npc};
use science::sandbox::{self, Ruleset, Setting};
use science::{Mod, items, net, player, recipes, scienceMod};

const TestItem: &str = "science_test_wrench";
const TestRecipe: &str = "recipe_science_test_wrench";
const RemovedRecipe: &str = "recipe_weapon_pipe";
const GatedRecipe: &str = "recipe_science_test_wrench_tough";

static Joining: AtomicBool = AtomicBool::new(false);

scienceMod! {
    Identity: "science.game-test",
    Name: "Game Test",
    Side: Both,
    Start: start,
}

fn joinFile() -> Option<String> {
    let Folder = std::env::current_exe().ok()?.parent()?.join("SCIENCE");
    let Text = std::fs::read_to_string(Folder.join("game-test-join.txt")).ok()?;
    Some(Text.trim().to_string()).filter(|Address| !Address.is_empty())
}

fn tableState(When: &str) {
    let Describe = |Found: Option<science::table::Table>| Found.map(|Table| format!("{:#x} {} rows", Table.object().address(), Table.names().len())).unwrap_or_else(|| "missing".into());
    let Weapons = science::table::Table::find("/Game/Blueprints/Items/ItemTable_Weapons.ItemTable_Weapons");
    science::info(&format!(
        "tables {When}: recipes {}, global items {}, weapons {}; pipe recipe {}, wrench in weapons {}",
        Describe(recipes::table()),
        Describe(items::table()),
        Describe(Weapons),
        recipes::exists(RemovedRecipe),
        Weapons.map(|Table| Table.has(TestItem)).unwrap_or(false)
    ));
}

fn defineContent() {
    let Before = items::all().len();
    let Defined = items::define(TestItem, "weapon_pipe").map(|Item| Item.name("SCIENCE! Test Wrench").description("A pipe that knows it is a test.").durability(500.0).register()).unwrap_or(false);
    science::info(&format!(
        "items: {Before} before, {} after; {TestItem} defined {Defined}, exists {}, shown as \"{}\", stack {}",
        items::all().len(),
        items::exists(TestItem),
        items::displayName(TestItem),
        items::stackSize(TestItem)
    ));
    let Wanted = Recipe::new(TestRecipe, TestItem).needs("scrap_metal", 2).needs("ducttape", 1).seconds(2.0).category(Category::Weapon).manualUnlock();
    let Added = recipes::add(&Wanted);
    let Row = recipes::row(TestRecipe);
    science::info(&format!(
        "recipes: {TestRecipe} added {Added}, makes {:?}, ingredients {}",
        Row.as_ref().and_then(|Found| Found.rowName("ItemToCreate")),
        Row.as_ref().and_then(|Found| Found.list("RecipeItems")).map(|List| List.len()).unwrap_or(0)
    ));
    recipes::knownByDefault(TestRecipe);
    let Gated = Recipe::new(GatedRecipe, TestItem).needs("scrap_metal", 1).benchUpgrade("Deployable_Bench_Crafting", "TougherBench").category(Category::Weapon).manualUnlock();
    let GatedAdded = recipes::add(&Gated);
    let Benches = recipes::row(GatedRecipe).and_then(|Found| Found.list("BenchesRequired")).map(|List| (0..List.len()).filter_map(|Index| List.element(Index)?.getName("RowName")).collect::<Vec<_>>()).unwrap_or_default();
    science::info(&format!(
        "benches: upgrades {:?}; {GatedRecipe} added {GatedAdded}, benches {Benches:?}, gate item shown as \"{}\"",
        science::benches::upgrades(),
        Benches.first().map(|Row| items::displayName(Row)).unwrap_or_default()
    ));
    recipes::knownByDefault(GatedRecipe);
    let Removed = recipes::remove(RemovedRecipe);
    science::info(&format!("recipes: removed {RemovedRecipe} {Removed}, still exists {}; producing weapon_pipe now {:?}", recipes::exists(RemovedRecipe), recipes::producing("weapon_pipe")));
    tableState("at start");
}

fn report(Target: Player) {
    science::info(&format!("player {} local {} alive {} at {:?}, money {}", Target.name(), Target.isLocal(), Target.isAlive(), Target.position(), Target.money()));
    let Stats: Vec<String> = Stat::All.iter().map(|Chosen| format!("{Chosen:?} {:.1}/{:.1}", Target.stat(*Chosen), Target.maxStat(*Chosen))).collect();
    science::info(&format!("stats: {}", Stats.join(", ")));
    let Health: Vec<String> = Limb::All.iter().map(|Part| format!("{Part:?} {:.0}/{:.0}", Target.health(*Part), Target.maxHealth(*Part))).collect();
    science::info(&format!("health: {} (total {:.0})", Health.join(", "), Target.totalHealth()));
    science::info(&format!("inventory: {:?}", Target.items()));
    science::info(&format!("speeds {:?}; knows {TestRecipe} {}, recipes known {}", Target.baseSpeeds(), Target.knowsRecipe(TestRecipe), Target.recipes().len()));
}

fn exercise(Target: Player) {
    report(Target);
    let Left = Target.give("scrap_metal", 10);
    let Wrench = Target.give(TestItem, 1);
    science::info(&format!("gave 10 scrap_metal (left {Left}) and 1 {TestItem} (left {Wrench}); counts now {} and {}", Target.count("scrap_metal"), Target.count(TestItem)));
    let Taken = Target.take("scrap_metal", 3);
    science::info(&format!("took {Taken} scrap_metal; now {}", Target.count("scrap_metal")));
    let Hunger = Target.stat(Stat::Hunger);
    Target.changeStat(Stat::Hunger, -20.0);
    science::info(&format!("hunger {Hunger:.1} -> {:.1}", Target.stat(Stat::Hunger)));
    Target.setStat(Stat::Hunger, Hunger);
    let Torso = Target.health(Limb::Torso);
    Target.setHealth(Limb::Torso, Torso * 0.5);
    science::info(&format!("torso {Torso:.0} -> {:.0}; healing", Target.health(Limb::Torso)));
    Target.heal();
    science::info(&format!("speed multiplier 1.5 set {}; money +25 {}", Target.setSpeedMultiplier(1.5), Target.addMoney(25)));
    science::info(&format!("learn recipe_bandage {}; knows it {}", Target.learnRecipe("recipe_bandage"), Target.knowsRecipe("recipe_bandage")));
    report(Target);
}

static StackFills: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn testFile(Name: &str) -> bool {
    std::env::current_exe().ok().and_then(|Exe| Some(Exe.parent()?.join("SCIENCE").join(Name))).map(|File| File.exists()).unwrap_or(false)
}

fn defineSettings() {
    let Made = [
        Setting::toggle("ScienceTestToggle", "Test Toggle", true).describe("A SCIENCE! test toggle.").section("SCIENCE! Test").register(),
        Setting::number("ScienceTestNumber", "Test Number", 5, 0, 10).section("SCIENCE! Test").register(),
        Setting::slider("ScienceTestSlider", "Test Slider", 1.5, 0.0, 3.0, 0.25).section("SCIENCE! Test").ruleset(Ruleset::NonStandard).register(),
        Setting::choice("ScienceTestChoice", "Test Choice", 1, &["Low", "Mid", "High"]).section("Player").register(),
    ];
    let Row = sandbox::option("ScienceTestChoice");
    let Rules: Vec<(String, u8, u8, u8)> = ["HostAccessPlayerCorpses", "AllowPagers", "DayNightCycleState", "ScienceTestToggle", "ScienceTestSlider", "DeathPenalties", "ScienceTestChoice"]
        .iter()
        .filter_map(|Key| {
            let Found = sandbox::option(Key)?;
            Some((Key.to_string(), Found.get::<u8>("ModifiedRuleset")?, Found.get::<u8>("OptionType")?, Found.get::<u8>("DataType")?))
        })
        .collect();
    science::info(&format!(
        "sandbox: registered {Made:?}; choice section \"{}\", default {:?}, options {}; (key, ruleset, type, data) {Rules:?}; {} options",
        Row.as_ref().and_then(|Found| Found.getText("SubCategory")).unwrap_or_default(),
        sandbox::defaultOf("ScienceTestChoice"),
        Row.as_ref().and_then(|Found| Found.list("Options")).map(|List| List.len()).unwrap_or(0),
        sandbox::keys().len()
    ));
}

fn sandboxReport(When: &str) {
    let Keys = ["ScienceTestToggle", "ScienceTestNumber", "ScienceTestSlider", "ScienceTestChoice", "WeatherFrequency"];
    let Found: Vec<String> = Keys.iter().map(|Key| format!("{Key}={:?}", sandbox::get(Key))).collect();
    let Stored: Vec<String> = sandbox::values().into_iter().filter(|(Key, _)| Key.starts_with("ScienceTest")).map(|(Key, Value)| format!("{Key}={Value}")).collect();
    let Typed = (sandbox::getBool("ScienceTestToggle"), sandbox::getInt("ScienceTestNumber"), sandbox::getFloat("ScienceTestSlider"), sandbox::getInt("ScienceTestChoice"));
    science::info(&format!("sandbox {When}: {}; world holds {Stored:?} of {} values; typed {Typed:?}", Found.join(", "), sandbox::values().len()));
}

const GiantPest: &str = "science_test_giant_pest";
const FriendlyGrunt: &str = "science_test_friendly_grunt";

fn defineEntities() {
    let Giant = Entity::new(GiantPest, "Pest")
        .name("Giant Pest")
        .health(500.0)
        .scale(2.0)
        .behaviour(Regenerate(5.0))
        .behaviour(BreakApart)
        .onSpawn(|Who| science::info(&format!("npc test: {} spawned at {:?}", Who.name(), Who.location())))
        .onTarget(|Who, Target| {
            science::info(&format!("npc test: {} target -> {:?}", Who.name(), Target.map(|Found| Found.name())));
        })
        .onDeath(|Who| science::info(&format!("npc test: {} died", Who.name())))
        .harvestDrops(&[Drop::new("scrap_metal").count(2, 2)])
        .noLoot()
        .onHarvest(|Who| science::info(&format!("npc test: {} body harvested; pool {:?}", Who.name(), science::loot::drops("science_test_giant_pest_harvest"))))
        .register();
    let Friendly = Entity::new(FriendlyGrunt, "Grunt")
        .name("Friendly Grunt")
        .faction(Faction::Scientists)
        .behaviour(IgnorePlayers)
        .onTarget(|Who, Target| science::info(&format!("npc test: {} target -> {:?} (players ignored)", Who.name(), Target.map(|Found| Found.name()))))
        .register();
    let Tough = Entity::of("Pest")
        .behaviour(Armor(0.5))
        .noRagdoll()
        .addHarvestDrop(Drop::new("ducttape"))
        .onHarvest(|Who| science::info(&format!("npc test: {} body harvested; pool {:?}", Who.name(), science::loot::drops("Pest_harvest"))))
        .register();
    let Gone = Entity::of("Pest_Volatile").blocked().register();
    science::info(&format!("npc test: entities registered giant {Giant}, friendly {Friendly}, armored pest {Tough}, volatile blocked {Gone}"));
}

fn describe(Who: Npc) -> String {
    format!("{} ({}) hp {:.0}/{:.0} faction {:?} dead {} at {:?}", Who.name(), Who.row(), Who.health(), Who.maxHealth(), Who.faction(), Who.isDead(), Who.location().map(|Axis| Axis.round()))
}

fn npcTest() {
    let Factions = science::engine::enumValues(npcs::FactionEnum);
    science::info(&format!("npc test: {} npc rows, giant row {}, factions {:?}", npcs::rows().len(), npcs::exists(GiantPest), Factions));
    let Spawned = [
        science::entities::spawn(GiantPest, [700.0, 700.0, 160.0]),
        npcs::spawn(FriendlyGrunt, [-700.0, 700.0, 150.0]),
        npcs::spawn("Pest", [0.0, 900.0, 120.0]),
    ];
    for Found in Spawned.iter().flatten() {
        science::info(&format!("npc test: spawned {}", describe(*Found)));
    }
    let [Some(Giant), Some(Friendly), Some(Plain)] = Spawned else {
        science::warn("npc test: not every NPC spawned");
        return;
    };
    let Before = (Giant.health(), Plain.health());
    Giant.damage(100.0, npcs::KillDamageType, None);
    Plain.damage(10.0, npcs::KillDamageType, None);
    science::info(&format!("npc test: giant {:.0} -> {:.0} after 100; armored pest {:.0} -> {:.0} after 10", Before.0, Giant.health(), Before.1, Plain.health()));
    let Statuses = science::status::all();
    let Applied = Friendly.addStatus("Buff_Passive", Some(60.0));
    science::info(&format!("npc test: {} status rows; passive on grunt {Applied}, active {:?}", Statuses.len(), science::status::active(Friendly.object())));
    science::engine::runLater(Duration::from_secs(12), move || {
        science::info(&format!("npc test: 12 s later giant {} (regenerating), pest {}, grunt {}", describe(Giant), describe(Plain), describe(Friendly)));
        let Killed = Giant.kill();
        let PestKilled = Plain.kill();
        for Hit in 1..=4 {
            science::engine::runLater(Duration::from_millis(1500 + Hit * 700), move || {
                let Dealt = Plain.damage(100.0, npcs::KillDamageType, None);
                science::info(&format!("npc test: body hit {Hit} dealt {Dealt}, gibbed {:?}", Plain.object().getBool("IsGibbed")));
            });
        }
        science::info(&format!("npc test: pest killed {PestKilled}"));
        science::engine::runLater(Duration::from_secs(3), move || {
            science::info(&format!("npc test: kill {Killed}; giant now {}; npcs near plate {}", describe(Giant), npcs::near([0.0, 0.0, 0.0], 3000.0).len()));
        });
    });
}

fn collectLoop(Left: u32) {
    if Left == 0 {
        science::info("gc stress: done, still running");
        return;
    }
    let Ran = science::engine::library("/Script/Engine.Default__KismetSystemLibrary").and_then(|Library| Library.call("CollectGarbage", |_| {})).is_some();
    if Left % 5 == 0 {
        science::info(&format!("gc stress: collection requested {Ran}, {Left} left; recipes {} rows, test item {}", recipes::all().len(), items::exists(TestItem)));
    }
    science::engine::runLater(Duration::from_secs(4), move || collectLoop(Left - 1));
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.onTables(defineContent);
    Science.onTables(defineSettings);
    Science.onTables(|| {
        let Trait = science::character::defineTrait("science_test_trait", "Trait_Strong").map(|Made| Made.name("Lab Strength").description("A SCIENCE! test trait.").cost(-2).register()).unwrap_or(false);
        let Phd = science::character::definePhd("science_test_phd", "PhD_MechEng").map(|Made| Made.name("Doctor of SCIENCE!").description("A SCIENCE! test profession.").register()).unwrap_or(false);
        science::info(&format!("character test: trait added {Trait}, phd added {Phd}; {} traits, {} phds", science::character::traits().len(), science::character::phds().len()));
    });
    defineEntities();
    Science.extendEvent("*:Try Fill Out Stack In Inventory", |Call| {
        let Count = StackFills.fetch_add(1, Ordering::Relaxed) + 1;
        if Count <= 3 {
            science::info(&format!("blueprint call patched: {} on {} (call {Count})", Call.functionName(), Call.objectName()));
        }
    });
    Science.onJoin(|Client| {
        science::engine::runLater(Duration::from_secs(15), move || {
            let State = player::of(Client).and_then(|Found| Found.state());
            let Phd = State.and_then(|Found| Found.value("PhD").and_then(|Handle| Handle.getName("RowName")).or_else(|| Found.getName("PhD")));
            science::info(&format!("character test: {} has PhD {Phd:?}; phds {:?}", Client.name(), science::character::phds()));
        });
        if testFile("game-test-npc.txt") {
            science::engine::runLater(Duration::from_secs(10), npcTest);
        }
        science::info(&format!("{} joined; testing the player API in 20 s", Client.name()));
        science::engine::runLater(Duration::from_secs(20), move || match player::of(Client) {
            Some(Target) => exercise(Target),
            None => science::warn(&format!("no character for {} yet ({} characters)", Client.name(), player::all().len())),
        });
    });
    Science.onMapLoad(|Map| {
        tableState(&format!("on map {Map}"));
        if net::isServer() && Map != "MainMenu" {
            science::engine::runLater(Duration::from_secs(5), || {
                sandboxReport("after load");
                let Changed = sandbox::setInt("ScienceTestNumber", 9);
                science::info(&format!("sandbox: set ScienceTestNumber to 9: {Changed}"));
                sandboxReport("after set");
            });
            if testFile("game-test-gc.txt") {
                science::engine::runLater(Duration::from_secs(10), || collectLoop(30));
            }
        }
        if net::mode() == net::NetMode::Client {
            science::engine::runLater(Duration::from_secs(25), || {
                tableState("after joining");
                if let Some(Target) = player::local() {
                    report(Target);
                    science::info(&format!("client sees {TestItem}: \"{}\"; recipe exists {}", items::displayName(TestItem), recipes::exists(TestRecipe)));
                }
            });
        }
        if net::mode() == net::NetMode::Standalone
            && Map == "MainMenu"
            && let Some(Address) = joinFile()
            && !Joining.swap(true, Ordering::AcqRel)
        {
            science::info(&format!("joining {Address}"));
            science::engine::consoleCommand(&format!("open {Address}"));
        }
    });
    Ok(())
}
