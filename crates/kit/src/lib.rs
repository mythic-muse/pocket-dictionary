//! What a small app needs: starting up, saving safely, text to read, and stopping when the
//! display's own software restarts.
pub mod keys;
pub mod page;
use bread_app::{App, Error, Options};
use bread_ui::Screen;
use std::{fs, io::{self, Write}, path::Path, time::Duration};

/// Runs an app, or answers the checks its installer makes. `test` gets the words after --self-test.
pub fn main<A: 'static, S: Screen<A> + 'static>(name: &str, service: &str, test: impl FnOnce(&[String]) -> Result<String, String>, open: impl FnOnce() -> Result<(A, S), String>) -> bread_app::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--sdk-abi") => {
            println!("{}", App::sdk_abi());
            return Ok(());
        }
        Some("--probe") => std::process::exit(if App::probe() { 0 } else { 3 }),
        Some("--self-test") => match test(&args[2..]) {
            Ok(t) => {
                println!("{t}\nPASS");
                return Ok(());
            }
            Err(e) => {
                println!("FAIL {e}");
                std::process::exit(1);
            }
        },
        _ => {}
    }
    stop_with("baker", Duration::from_secs(3));
    let options = Options::from_env().unwrap_or_else(|| Options::new(name, &format!("com.humanware.app.{service}")));
    let app = App::open(&Options { widgets: true, ..options })?;
    // The Mantis Q40, and HumanWare's own with a keyboard.
    keys::set_qwerty(app.device().is_ok_and(|d| matches!(d.model, 2 | 4)));
    let (state, screen) = open().map_err(Error)?;
    bread_ui::run(app, state, screen)
}

/// Writes the whole file beside the old one, then swaps them, so a dead battery can't leave half a file.
pub fn write_safely(p: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    let tmp = p.with_extension("new");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    fs::rename(&tmp, p)?;
    if let Some(d) = p.parent().and_then(|d| fs::File::open(d).ok()) {
        let _ = d.sync_all();
    }
    Ok(())
}
/// A saved JSON file, or null when there isn't a readable one.
pub fn read_json(p: &Path) -> serde_json::Value {
    fs::read_to_string(p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
pub fn strings(v: &serde_json::Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

/// Ends this program soon after the one called `name` does. The display can restart its own
/// software and leave an app running, cut off from the new menu, which then waits for it forever.
pub fn stop_with(name: &str, every: Duration) {
    let pid = fs::read_dir("/proc").ok().and_then(|d| {
        d.flatten().filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
            .find(|p| fs::read_to_string(format!("/proc/{p}/comm")).is_ok_and(|c| c.trim() == name))
    });
    let Some(pid) = pid else { return };
    let began = move || {
        let s = fs::read_to_string(format!("/proc/{pid}/stat")).ok().filter(|s| !s.contains(") Z "))?;
        s.rsplit(')').next()?.split_whitespace().nth(19).map(String::from)
    };
    let Some(first) = began() else { return };
    std::thread::spawn(move || loop {
        std::thread::sleep(every);
        if began().as_ref() != Some(&first) {
            extern "C" {
                fn _exit(code: i32) -> !;
            }
            unsafe { _exit(0) }
        }
    });
}
