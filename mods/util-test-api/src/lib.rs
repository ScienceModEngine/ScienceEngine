#![allow(non_snake_case, non_upper_case_globals)]

use science::Interface;
use science::abi::Text;

pub const Identity: &str = "science.util-test";

#[repr(C)]
pub struct UtilApi {
    pub add: extern "C" fn(Left: i32, Right: i32) -> i32,
    pub greet: extern "C" fn(Name: Text),
}

unsafe impl Interface for UtilApi {
    const Name: &'static str = "util";
    const Version: u32 = 1;
}

pub fn util() -> Result<&'static UtilApi, String> {
    science::import::<UtilApi>(Identity)
}
