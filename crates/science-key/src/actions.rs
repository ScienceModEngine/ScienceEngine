use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use science::{Action, Key};
use science_datatype::{EventCall, PatchMode, patchEvent};
use science_log::{CoreSource, info as writeLog};

use crate::window::{KeyState, isDown};

static Logging: AtomicBool = AtomicBool::new(false);

pub fn setInputLogging(On: bool) {
    Logging.store(On, Ordering::Relaxed);
}

pub fn inputLogging() -> bool {
    Logging.load(Ordering::Relaxed)
}

pub trait ActionCall {
    fn actionName(&self) -> Option<String>;
    fn actionKeyName(&self) -> Option<String>;
    fn actionKey(&self) -> Option<Key>;
    fn actionState(&self) -> Option<KeyState>;
    fn setActionKey(&mut self, Wanted: Key) -> bool;
}

impl ActionCall for EventCall {
    fn actionName(&self) -> Option<String> {
        let Rest = self.functionName().strip_prefix("InpActEvt_")?;
        let End = Rest.find("_K2Node_InputActionEvent")?;
        Some(Rest[..End].to_string())
    }

    fn actionKeyName(&self) -> Option<String> {
        self.readName("Key").filter(|Name| !Name.is_empty())
    }

    fn actionKey(&self) -> Option<Key> {
        Key::fromName(&self.actionKeyName()?)
    }

    fn actionState(&self) -> Option<KeyState> {
        let Bound = self.actionKey()?;
        Some(if isDown(Bound) { KeyState::Pressed } else { KeyState::Released })
    }

    fn setActionKey(&mut self, Wanted: Key) -> bool {
        self.writeName("Key", Wanted.name())
    }
}

pub fn startActions() {
    patchEvent(
        CoreSource,
        Action::AnyPattern,
        PatchMode::Extend(Arc::new(|Call: &mut EventCall| {
            if !inputLogging() {
                return;
            }
            let Name = Call.actionName().unwrap_or_default();
            let KeyName = Call.actionKeyName().unwrap_or_else(|| "?".to_string());
            let State = Call.actionState().map(KeyState::name).unwrap_or("fired");
            writeLog(&format!("action {Name} ({KeyName}) {State}"));
        })),
    );
}
