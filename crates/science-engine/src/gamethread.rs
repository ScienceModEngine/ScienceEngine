use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::addresses::address;

type Task = Box<dyn FnOnce() + Send>;
type IsInGameThreadFn = unsafe extern "system" fn() -> bool;

static Queue: Mutex<Vec<Task>> = Mutex::new(Vec::new());
static Pending: AtomicBool = AtomicBool::new(false);

pub fn isInGameThread() -> bool {
    let Check = address("IsInGameThread");
    if Check == 0 {
        return false;
    }
    unsafe {
        let Call: IsInGameThreadFn = std::mem::transmute(Check);
        Call()
    }
}

pub fn runOnGameThread(Run: impl FnOnce() + Send + 'static) {
    if let Ok(mut List) = Queue.lock() {
        List.push(Box::new(Run));
        Pending.store(true, Ordering::Release);
    }
}

pub fn drainGameThread() {
    crate::objects::flushKept();
    if !Pending.load(Ordering::Acquire) || !isInGameThread() {
        return;
    }
    let Tasks: Vec<Task> = match Queue.lock() {
        Ok(mut List) => {
            Pending.store(false, Ordering::Release);
            std::mem::take(&mut *List)
        }
        Err(_) => return,
    };
    for Run in Tasks {
        Run();
    }
}
