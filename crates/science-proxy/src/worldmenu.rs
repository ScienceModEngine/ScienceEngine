use std::sync::Arc;

use science::engine::Object;
use science::table::List;
use science_datatype::{EventCall, PatchMode, patchEvent};
use science_log::{CoreSource, debug as writeDebug};

const EntryConstruct: &str = "W_WorldSelect_Entry_C:Construct";
const EntryItemSet: &str = "W_WorldSelect_Entry_C:OnListItemObjectSet";
const WorldMenuConstruct: &str = "W_WorldSelectMenu_C:Construct";
const WorldModsPressed: &str = "W_WorldSelectMenu_C:BndEvt__W_WorldSelectMenu_W_MainMenuButton_WorldMods_K2Node_ComponentBoundEvent_8_ButtonPressed__DelegateSignature";
const SetupConstruct: &str = "W_HostGameSetup_C:Construct";
const SetupSoloOrLan: &str = "W_HostGameSetup_C:SetupSoloOrLanOnly";
const SetupModsPressed: &str = "W_HostGameSetup_C:BndEvt__W_HostGameSetup_Button_ModsSettings_K2Node_ComponentBoundEvent_5_ButtonPressed__DelegateSignature";
const HostPressed: &str = "BndEvt__W_MainMenu_HostGame_W_MainMenuButton_Host_K2Node_ComponentBoundEvent_1_ButtonPressed__DelegateSignature";
const HostScreens: [&str; 2] = ["W_MainMenu_HostGame_C", "W_MainMenu_ContinueGame_C"];
const UserSettingsClass: &str = "/Script/AbioticFactor.AbioticGameUserSettings";
const MetadataClass: &str = "/Script/AbioticFactor.AbioticWorldMetadataSave";
const Collapsed: u8 = 1;

fn member(Owner: usize, Name: &str) -> Option<Object> {
    Object(Owner).getObject(Name)
}

fn collapse(Owner: usize, Name: &str) -> bool {
    member(Owner, Name)
        .and_then(|Widget| {
            Widget.call("SetVisibility", |Arguments| {
                Arguments.set::<u8>("InVisibility", Collapsed);
            })
        })
        .is_some()
}

fn disable(Owner: usize, Name: &str) -> bool {
    member(Owner, Name)
        .and_then(|Widget| {
            Widget.call("SetIsEnabled", |Arguments| {
                Arguments.setBool("bInIsEnabled", false);
            })
        })
        .is_some()
}

fn showNotice(_: &mut EventCall) {
    crate::ui::showNotice(crate::official::NoticeTitle, crate::official::NoticeBody);
}

fn emptyLists(ClassPath: &str, Field: &str) -> usize {
    Object::all(ClassPath)
        .into_iter()
        .filter_map(|Found| List::of(Found, Field))
        .filter(|Ids| !Ids.is_empty())
        .map(|mut Ids| Ids.resize(0))
        .filter(|Done| *Done)
        .count()
}

fn onHostPressed(Call: &mut EventCall) {
    let Continuing = Object(Call.Object).className().contains("ContinueGame");
    let Worlds = if Continuing { emptyLists(MetadataClass, "LastUsedModIds") } else { 0 };
    let Enabled = emptyLists(UserSettingsClass, "EnabledMods");
    if Worlds + Enabled > 0 {
        writeDebug(&format!("official mods: cleared {Enabled} enabled list(s) and {Worlds} world mod list(s) before hosting"));
    }
    Call.callOriginal();
}

pub fn start() {
    let Extend = |Run: fn(&mut EventCall)| PatchMode::Extend(Arc::new(Run));
    patchEvent(CoreSource, EntryConstruct, Extend(|Call| {
        collapse(Call.Object, "Icon_Mods");
    }));
    patchEvent(CoreSource, EntryItemSet, Extend(|Call| {
        collapse(Call.Object, "Icon_Mods");
    }));
    patchEvent(CoreSource, WorldMenuConstruct, Extend(|Call| {
        let Done = disable(Call.Object, "W_MainMenuButton_WorldMods");
        writeDebug(&format!("official mods: world list mods button disabled {Done}"));
    }));
    patchEvent(CoreSource, WorldModsPressed, PatchMode::Override(Arc::new(showNotice)));
    for Target in [SetupConstruct, SetupSoloOrLan] {
        patchEvent(CoreSource, Target, Extend(|Call| {
            let Done = (disable(Call.Object, "Button_ModsSettings"), collapse(Call.Object, "HorizontalBox_LocalOnlyMods"));
            writeDebug(&format!("official mods: new world mods button disabled {}, local mods row hidden {}", Done.0, Done.1));
        }));
    }
    patchEvent(CoreSource, SetupModsPressed, PatchMode::Override(Arc::new(showNotice)));
    for Screen in HostScreens {
        patchEvent(CoreSource, &format!("{Screen}:{HostPressed}"), PatchMode::Override(Arc::new(onHostPressed)));
    }
    writeDebug("official mods: world menu mod buttons are disabled");
}
