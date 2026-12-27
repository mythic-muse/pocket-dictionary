//! How long keys take, written to a file when an app asks for it. Only the key, the times and how
//! much was going on, never what's on the display.
use bread_app::{Input, Result, TextAt};
use std::{cell::RefCell, fs, io::Write, path::PathBuf, sync::atomic::{AtomicBool, Ordering::Relaxed}, time::{Duration, Instant, SystemTime}};

static BUSY: AtomicBool = AtomicBool::new(false);
/// Says that work is going on in the background, or that it's finished.
pub fn busy(on: bool) { BUSY.store(on, Relaxed) }

#[derive(Clone, Copy, Default)]
struct Sum { asks: u32, asking: Duration, showing: Duration }
struct Log { path: PathBuf, lines: Vec<String>, sum: Sum, since: Instant, ended: Instant, note: String, writer: Option<std::thread::JoinHandle<()>> }
thread_local!(static LOG: RefCell<Option<Log>> = const { RefCell::new(None) });

/// Starts writing times to a file. Best called once, at the start.
pub fn start(path: PathBuf) {
    let now = Instant::now();
    LOG.with(|l| *l.borrow_mut() = Some(Log { path, lines: vec![format!("started {}", clock())], sum: Sum::default(), since: now, ended: now, note: String::new(), writer: None }));
}
fn clock() -> String {
    let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    let s = t.as_secs() % 86400;
    format!("{:02}:{:02}:{:02}.{:03}", s / 3600, s / 60 % 60, s % 60, t.subsec_millis())
}
fn cpu() -> Duration {
    use std::ffi::{c_int, c_long};
    extern "C" { fn clock_gettime(which: c_int, t: *mut [c_long; 2]) -> c_int; }
    let mut t: [c_long; 2] = [0; 2];
    // This thread's own time on the processor.
    unsafe { clock_gettime(3, &mut t) };
    Duration::new(t[0] as u64, t[1] as u32)
}
/// Something about the app worth having beside the times, such as how long a cell is.
pub fn note(t: impl FnOnce() -> String) { LOG.with(|l| if let Some(l) = &mut *l.borrow_mut() { l.note = t() }) }
pub fn line(t: String) { LOG.with(|l| if let Some(l) = &mut *l.borrow_mut() { l.lines.push(format!("{} {t}", clock())) }) }
pub(crate) fn asked<T>(f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let r = f();
    LOG.with(|l| if let Some(l) = &mut *l.borrow_mut() { l.sum.asks += 1; l.sum.asking += t.elapsed() });
    r
}
pub(crate) fn shown<T>(f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let r = f();
    LOG.with(|l| if let Some(l) = &mut *l.borrow_mut() { l.sum.showing += t.elapsed() });
    r
}
pub(crate) struct Begun { at: Instant, cpu: Duration, what: Option<String> }
pub(crate) fn begin(what: impl FnOnce() -> Option<String>) -> Option<Begun> {
    LOG.with(|l| l.borrow_mut().as_mut().map(|l| { l.sum = Sum::default(); Begun { at: Instant::now(), cpu: cpu(), what: what() } }))
}
/// What a key is called here. Typed letters are only "letter".
pub(crate) fn key(i: &Input) -> Option<String> {
    Some(match i { Input::Command(c) => format!("{c:?}"), Input::Text(_) => "letter".into(), Input::Route(_) => "routing".into(), Input::Raw { value, .. } => format!("key {value:x}"), Input::State => "state".into() })
}
pub(crate) fn end(b: Option<Begun>) {
    let Some(b) = b else { return };
    LOG.with(|l| {
        let Some(l) = &mut *l.borrow_mut() else { return };
        let all = b.at.elapsed();
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        // Other things only matter when they hold keys up.
        if b.what.is_some() || all > Duration::from_millis(20) {
            l.lines.push(format!("{} {} {:.0} ms: cpu {:.0}, braille {} times {:.0}, show {:.0}, idle before {:.0}{}{}", clock(), b.what.as_deref().unwrap_or("background"), ms(all), ms(cpu().saturating_sub(b.cpu)), l.sum.asks, ms(l.sum.asking), ms(l.sum.showing), ms(b.at.saturating_duration_since(l.ended)), if BUSY.load(Relaxed) { ", saving" } else { "" }, if l.note.is_empty() { String::new() } else { format!(", {}", l.note) }));
        }
        l.ended = Instant::now();
        if l.lines.len() >= 100 || l.since.elapsed() > Duration::from_secs(10) { l.write() }
    });
}
pub fn finish() { LOG.with(|l| if let Some(l) = &mut *l.borrow_mut() { l.write(); if let Some(w) = l.writer.take() { let _ = w.join(); } }) }
impl Log {
    fn write(&mut self) {
        self.since = Instant::now();
        if self.lines.is_empty() { return }
        let t = std::mem::take(&mut self.lines).join("\n") + "\n";
        let p = self.path.clone();
        // Off this thread, so writing it down isn't what's slow.
        self.writer = Some(std::thread::spawn(move || {
            if fs::metadata(&p).is_ok_and(|m| m.len() > 400 << 10) { let _ = fs::rename(&p, p.with_extension("old.txt")); }
            if let Ok(mut f) = fs::OpenOptions::new().append(true).create(true).open(&p) { let _ = f.write_all(t.as_bytes()); }
        }));
    }
}
/// Braille positions, timed.
pub(crate) struct Timed<P>(pub P);
impl<P: crate::Positions> crate::Positions for Timed<P> {
    fn cells(&self) -> &[u8] { self.0.cells() }
    fn len(&self) -> usize { self.0.len() }
    fn cursor_cell(&self) -> usize { self.0.cursor_cell() }
    fn revision(&self) -> u32 { self.0.revision() }
    fn cell_of(&mut self, i: usize) -> Result<usize> { asked(|| self.0.cell_of(i)) }
    fn text_of(&mut self, c: usize) -> Result<TextAt> { asked(|| self.0.text_of(c)) }
}
