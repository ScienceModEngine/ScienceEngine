#![allow(non_snake_case, non_upper_case_globals)]

use science::abi::Text;
use science::{Mod, scienceMod};
use util_test_api::UtilApi;

extern "C" fn add(Left: i32, Right: i32) -> i32 {
    Left + Right
}

extern "C" fn greet(Name: Text) {
    science::info(&format!("hello, {}", unsafe { Name.read() }));
}

static Table: UtilApi = UtilApi { add, greet };

scienceMod! {
    Identity: util_test_api::Identity,
    Name: "Util Test",
    Side: Both,
    Start: start,
}

fn start(Science: &Mod) -> Result<(), String> {
    Science.publish(&Table);
    Science.info("published util v1");
    Ok(())
}
