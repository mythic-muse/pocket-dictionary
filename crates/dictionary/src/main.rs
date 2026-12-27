use pocket_dictionary::{home, self_test, Dict};
use std::path::Path;

const DATA: &str = "/opt/share";
const KEPT: &str = "/mnt/user/userdata/dictionary/words.json";

fn main() -> bread_app::Result<()> {
    kit::main("dictionary", "pocket_dictionary", |a| self_test(Path::new(a.first().map_or(DATA, |s| s))), || Ok((Dict::open(Path::new(DATA), Path::new(KEPT)), home())))
}
