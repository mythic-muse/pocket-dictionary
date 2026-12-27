//! Getting and removing dictionaries. Each is a package of its own, so the package manager keeps
//! them up to date, and one on a USB drive works with no Wi-Fi.
use crate::Source;
use std::{fs::{self, File}, path::{Path, PathBuf}, process::{Command, Stdio}};

/// Where things are. Tests have their own.
#[derive(Clone)]
pub struct Shop { pub opkg: PathBuf, pub drives: Vec<PathBuf>, pub part: PathBuf, pub said: PathBuf }
impl Default for Shop {
    fn default() -> Shop {
        Shop { opkg: "/opt/bin/opkg".into(), drives: vec!["/mnt/usb".into(), "/mnt/usb/new".into()], part: "/opt/tmp".into(), said: "/tmp/dictionary-get.txt".into() }
    }
}
impl Shop {
    /// Runs it, and gives back what it said if it didn't work. What it says goes to a file, not to
    /// us, so it still finishes if the app is closed.
    fn run(&self, args: &[&Path]) -> Result<(), String> {
        let f = File::create(&self.said).map_err(|e| e.to_string())?;
        let g = f.try_clone().map_err(|e| e.to_string())?;
        let ok = Command::new(&self.opkg).args(args).stdin(Stdio::null()).stdout(f).stderr(g).status().map_err(|e| e.to_string())?.success();
        let said = fs::read_to_string(&self.said).unwrap_or_default();
        let _ = fs::remove_file(&self.said);
        if ok && !said.contains("Collected errors") { Ok(()) } else { Err(said) }
    }
    /// Its package on a drive, the newest if there are more.
    fn on_drive(&self, s: Source) -> Option<PathBuf> {
        let start = format!("{}_", s.package());
        let mut v: Vec<_> = self.drives.iter().filter_map(|d| fs::read_dir(d).ok()).flatten().flatten().map(|f| f.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&start) && n.ends_with(".ipk"))).collect();
        v.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        v.pop()
    }
    pub fn get(&self, s: Source) -> Result<(), String> {
        let install = Path::new("install");
        if let Some(p) = self.on_drive(s) { return self.run(&[install, &p]).map_err(|e| why(&e)) }
        let name = PathBuf::from(s.package());
        match self.run(&[install, &name]) {
            // The list of what there is could be old, or not there yet.
            Err(e) if !busy(&e) => {
                let list = self.run(&[Path::new("update")]);
                self.run(&[install, &name]).map_err(|e| if e.contains("Unknown package") && list.is_err() { "Couldn't reach the store. Is Wi-Fi on?".into() } else { why(&e) })
            }
            r => r.map_err(|e| why(&e)),
        }
    }
    pub fn remove(&self, s: Source) -> Result<(), String> { self.run(&[Path::new("remove"), Path::new(s.package())]).map_err(|e| why(&e)) }
    /// How much of one has come so far, in percent, going by the biggest file being downloaded.
    pub fn so_far(&self, s: Source) -> Option<u64> {
        let dirs = fs::read_dir(&self.part).ok()?.flatten().filter(|d| d.file_name().to_string_lossy().starts_with("opkg-"));
        let n = dirs.filter_map(|d| fs::read_dir(d.path()).ok()).flatten().flatten().filter(|f| f.file_name().to_string_lossy().contains(s.package())).filter_map(|f| f.metadata().ok())
            // Not one left from another time.
            .filter(|m| m.modified().ok().and_then(|t| t.elapsed().ok()).is_none_or(|t| t.as_secs() < 120)).map(|m| m.len()).max()?;
        Some((n * 100 / (s.size() * 1_000_000)).min(99))
    }
}
fn busy(e: &str) -> bool { e.contains("Could not lock") }
fn why(e: &str) -> String {
    if busy(e) { "Package manager is busy. Try again soon." }
    else if e.contains("Unknown package") { "It isn't in the store yet." }
    else if e.contains("No space") || e.contains("space needed") { "Not enough room." }
    else if e.contains("depend") { "Something else needs it." }
    else { "That didn't work. Is Wi-Fi on?" }.into()
}
