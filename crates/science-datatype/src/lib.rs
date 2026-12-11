#![allow(non_snake_case, non_upper_case_globals, clippy::missing_safety_doc)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};

use science_log::withSource;

#[cfg(windows)]
mod events;
#[cfg(windows)]
pub use events::{
    EventCall, eventPatches, functionFor, installEventHook, installScriptHook, patchEvent, seenEvents, unpatchEvent, unpatchEventsWhere, watchEvents,
};

pub type Handler<C> = Arc<dyn Fn(&mut C) + Send + Sync>;

pub enum PatchMode<C> {
    Extend(Handler<C>),
    Override(Handler<C>),
    Remove,
}

impl<C> Clone for PatchMode<C> {
    fn clone(&self) -> Self {
        match self {
            PatchMode::Extend(Run) => PatchMode::Extend(Run.clone()),
            PatchMode::Override(Run) => PatchMode::Override(Run.clone()),
            PatchMode::Remove => PatchMode::Remove,
        }
    }
}

impl<C> PatchMode<C> {
    pub fn name(&self) -> &'static str {
        match self {
            PatchMode::Extend(_) => "extend",
            PatchMode::Override(_) => "override",
            PatchMode::Remove => "remove",
        }
    }
}

pub struct Patch<C> {
    pub Id: u64,
    pub Source: String,
    pub Target: String,
    pub Mode: PatchMode<C>,
}

impl<C> Clone for Patch<C> {
    fn clone(&self) -> Self {
        Patch { Id: self.Id, Source: self.Source.clone(), Target: self.Target.clone(), Mode: self.Mode.clone() }
    }
}

static NextPatchId: AtomicU64 = AtomicU64::new(1);

pub struct PatchList<C> {
    Patches: RwLock<Vec<Patch<C>>>,
}

impl<C> PatchList<C> {
    pub const fn new() -> Self {
        PatchList { Patches: RwLock::new(Vec::new()) }
    }

    pub fn add(&self, Source: &str, Target: &str, Mode: PatchMode<C>) -> u64 {
        let Id = NextPatchId.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut List) = self.Patches.write() {
            List.push(Patch { Id, Source: Source.to_string(), Target: Target.to_string(), Mode });
        }
        Id
    }

    pub fn remove(&self, Id: u64) -> bool {
        self.Patches
            .write()
            .map(|mut List| {
                let Before = List.len();
                List.retain(|Existing| Existing.Id != Id);
                Before != List.len()
            })
            .unwrap_or(false)
    }

    pub fn removeWhere(&self, Doomed: impl Fn(&Patch<C>) -> bool) -> usize {
        self.Patches
            .write()
            .map(|mut List| {
                let Before = List.len();
                List.retain(|Existing| !Doomed(Existing));
                Before - List.len()
            })
            .unwrap_or(0)
    }

    pub fn matching(&self, FullTarget: &str, ShortName: &str) -> Vec<Patch<C>> {
        self.Patches
            .read()
            .map(|List| List.iter().filter(|Existing| targetMatches(&Existing.Target, FullTarget, ShortName)).cloned().collect())
            .unwrap_or_default()
    }

    pub fn isEmpty(&self) -> bool {
        self.Patches.read().map(|List| List.is_empty()).unwrap_or(true)
    }

    pub fn all(&self) -> Vec<Patch<C>> {
        self.Patches.read().map(|List| List.clone()).unwrap_or_default()
    }
}

impl<C> Default for PatchList<C> {
    fn default() -> Self {
        PatchList::new()
    }
}

pub fn globMatch(Pattern: &str, Text: &str) -> bool {
    let Pattern = Pattern.as_bytes();
    let Text = Text.as_bytes();
    let (mut P, mut T) = (0usize, 0usize);
    let (mut Star, mut Mark) = (usize::MAX, 0usize);
    while T < Text.len() {
        if P < Pattern.len() && Pattern[P] != b'*' && Pattern[P] == Text[T] {
            P += 1;
            T += 1;
        } else if P < Pattern.len() && Pattern[P] == b'*' {
            Star = P;
            Mark = T;
            P += 1;
        } else if Star != usize::MAX {
            P = Star + 1;
            Mark += 1;
            T = Mark;
        } else {
            return false;
        }
    }
    while P < Pattern.len() && Pattern[P] == b'*' {
        P += 1;
    }
    P == Pattern.len()
}

pub fn targetMatches(Pattern: &str, FullTarget: &str, ShortName: &str) -> bool {
    if Pattern.contains(':') { globMatch(Pattern, FullTarget) } else { globMatch(Pattern, ShortName) }
}

pub trait Chained: Sized + 'static {
    fn links(&self) -> &Arc<Vec<Patch<Self>>>;
    fn position(&mut self) -> &mut usize;
    fn runReal(&mut self);
}

pub fn runFrom<C: Chained>(Call: &mut C, Index: usize) {
    let Links = Call.links().clone();
    let Some(Link) = Links.get(Index) else {
        Call.runReal();
        return;
    };
    let Previous = std::mem::replace(Call.position(), Index);
    withSource(&Link.Source, || match &Link.Mode {
        PatchMode::Remove => {}
        PatchMode::Override(Run) => Run(Call),
        PatchMode::Extend(Run) => {
            runFrom(Call, Index + 1);
            Run(Call);
        }
    });
    *Call.position() = Previous;
}

pub fn callNext<C: Chained>(Call: &mut C) {
    let Next = *Call.position() + 1;
    runFrom(Call, Next);
}

pub fn sourceAt<C>(Links: &[Patch<C>], Position: usize) -> &str {
    Links.get(Position).map(|Link| Link.Source.as_str()).unwrap_or(science_log::CoreSource)
}
