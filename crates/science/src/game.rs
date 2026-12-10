macro_rules! actionList {
    ($($Name:ident),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum Action {
            $($Name),*
        }

        impl Action {
            pub const All: &'static [Action] = &[$(Action::$Name),*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Action::$Name => stringify!($Name)),*
                }
            }
        }
    };
}

actionList!(
    AltFire, AutoMove, BetaFeedback, ContinenceMinigame, CraftingPanel, Crouch, DropItem, Emotes, EscapeMenu, Fire,
    Flashlight, GameCommandMenu, Handbrake, HealthPanel, Holster, Horn, HotbarRadial, HotbarSlot1, HotbarSlot2,
    HotbarSlot3, HotbarSlot4, HotbarSlot5, HotbarSlot6, HotbarSlot7, HotbarSlot8, HotbarSlot9, HotbarSlot10,
    InteractA, InteractB, Inventory, Journal, Jump, NextCraftingCategory, NextHotbarItem, NextMenuTab, Pager,
    PlayerList, PreviousCraftingCategory, PreviousHotbarItem, PreviousMenuTab, PushToTalk, ReloadWeapon,
    RotateDeployable, SkillsPanel, SleepMinigameJump, Sprint, TextChat, ToggleGridSnap, ToggleHUD, UIBack,
    UIClearKeybind, UICloseContainer, UIContextMenu, UICtrlModifier, UIDPadDown, UIDPadLeft, UIDPadRight, UIDPadUp,
    UIDropItem, UIFaceDown, UIFaceLeft, UIFaceRight, UIFaceTop, UIFavouriteSlot, UIShiftModifier, UIStoreAllOfType,
    UITakeAll, UIUseItem, Wristwatch,
);

impl Action {
    pub const AnyPattern: &'static str = "*:InpActEvt_*_K2Node_InputActionEvent_*";

    pub fn fromName(Name: &str) -> Option<Action> {
        Action::All.iter().copied().find(|Candidate| Candidate.name().eq_ignore_ascii_case(Name.trim()))
    }

    pub fn target(self) -> String {
        format!("*:InpActEvt_{}_K2Node_InputActionEvent_*", self.name())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TitleButton {
    Play,
    Settings,
    Mods,
    Credits,
    Feedback,
    ReportBug,
    Tutorial,
    Quit,
    Discord,
    Instagram,
    Reddit,
    TikTok,
    Twitter,
    Youtube,
}

impl TitleButton {
    pub const All: &'static [TitleButton] = &[
        TitleButton::Play,
        TitleButton::Settings,
        TitleButton::Mods,
        TitleButton::Credits,
        TitleButton::Feedback,
        TitleButton::ReportBug,
        TitleButton::Tutorial,
        TitleButton::Quit,
        TitleButton::Discord,
        TitleButton::Instagram,
        TitleButton::Reddit,
        TitleButton::TikTok,
        TitleButton::Twitter,
        TitleButton::Youtube,
    ];

    pub fn target(self) -> &'static str {
        match self {
            TitleButton::Play => "W_MainMenu_Initial_C:BndEvt__W_MainMenuButton_Play_Host_K2Node_ComponentBoundEvent_*_ButtonPressed__DelegateSignature",
            TitleButton::Settings => "W_MainMenu_Initial_C:BndEvt__W_MainMenuButton_Settings_K2Node_ComponentBoundEvent_*_ButtonPressed__DelegateSignature",
            TitleButton::Mods => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_W_MainMenuButton_Mods_K2Node_ComponentBoundEvent_*_ButtonPressed__DelegateSignature",
            TitleButton::Credits => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_W_MainMenuButton_Credits_K2Node_ComponentBoundEvent_*_ButtonPressed__DelegateSignature",
            TitleButton::Feedback => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_W_MainMenuButton_Feedback_K2Node_ComponentBoundEvent_*_ButtonPressed__DelegateSignature",
            TitleButton::ReportBug => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_W_MainMenuButton_ReportBug_K2Node_ComponentBoundEvent_*_ButtonPressed__DelegateSignature",
            TitleButton::Tutorial => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_W_MainMenuButton_Tutorial_K2Node_ComponentBoundEvent_*_ButtonPressed__DelegateSignature",
            TitleButton::Quit => "W_MainMenu_Initial_C:BndEvt__W_MainMenuButton_Quit_K2Node_ComponentBoundEvent_*_ButtonPressed__DelegateSignature",
            TitleButton::Discord => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_Button_Discord_K2Node_ComponentBoundEvent_*_OnButtonClickedEvent__DelegateSignature",
            TitleButton::Instagram => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_Button_Instagram_K2Node_ComponentBoundEvent_*_OnButtonClickedEvent__DelegateSignature",
            TitleButton::Reddit => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_Button_Reddit_K2Node_ComponentBoundEvent_*_OnButtonClickedEvent__DelegateSignature",
            TitleButton::TikTok => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_Button_TikTok_K2Node_ComponentBoundEvent_*_OnButtonClickedEvent__DelegateSignature",
            TitleButton::Twitter => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_Button_Twitter_K2Node_ComponentBoundEvent_*_OnButtonClickedEvent__DelegateSignature",
            TitleButton::Youtube => "W_MainMenu_Initial_C:BndEvt__W_MainMenu_Initial_Button_Youtube_K2Node_ComponentBoundEvent_*_OnButtonClickedEvent__DelegateSignature",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum KeybindSection {
    Movement,
    Actions,
    Hotbar,
    Misc,
    Menus,
    UI,
    Vehicle,
}

impl KeybindSection {
    pub const All: &'static [KeybindSection] = &[
        KeybindSection::Movement,
        KeybindSection::Actions,
        KeybindSection::Hotbar,
        KeybindSection::Misc,
        KeybindSection::Menus,
        KeybindSection::UI,
        KeybindSection::Vehicle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            KeybindSection::Movement => "Movement",
            KeybindSection::Actions => "Actions",
            KeybindSection::Hotbar => "Hotbar",
            KeybindSection::Misc => "Misc",
            KeybindSection::Menus => "Menus",
            KeybindSection::UI => "UI",
            KeybindSection::Vehicle => "Vehicle",
        }
    }
}
