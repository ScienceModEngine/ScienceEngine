use science::Mod;
use science::abi::Text;

pub fn setup(Science: &Mod) -> Result<(), String> {
    let Util = util_test_api::util()?;
    let Sum = (Util.add)(2, 3);
    (Util.greet)(Text::from("title test"));
    Science.info(&format!("library: util add(2, 3) = {Sum}"));
    Ok(())
}
