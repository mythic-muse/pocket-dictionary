//! Text to read, drawn by us so a routing key can say which word is under the finger: the
//! display's own lists don't tell. It's done as "Braille positions" in the bread-sdk's
//! app-development.md says: the whole line is translated once, and the display is asked which text a
//! cell stands for.
use bread_app::{Command, Input, SurfaceFlags};
use bread_ui::{Positions, Reader, Surface};
use std::cell::RefCell;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub lines: Vec<String>,
    pub line: usize,
    /// The first cell showing.
    pan: usize,
    /// Panned since the line was come to, so it's been spoken already.
    told: bool,
    laid: Kept,
}
/// A line in braille.
struct Laid {
    of: String,
    revision: u32,
    width: usize,
    b: Box<dyn Positions>,
    /// The cell each display's worth starts at.
    starts: Vec<usize>,
}
impl Laid {
    fn new(r: &mut Reader, of: &str, revision: u32) -> Option<Laid> {
        let (width, b) = (r.width(), r.braille(of, false, 0).ok()?);
        let starts = windows(b.cells(), width);
        Some(Laid { of: of.into(), revision, width, b, starts })
    }
    /// Which one a cell is in, and where that ends.
    fn at(&self, cell: usize) -> (usize, usize) {
        let k = self.starts.iter().rposition(|s| *s <= cell).unwrap_or(0);
        (k, self.starts.get(k + 1).copied().unwrap_or(self.b.cells().len()))
    }
}
/// Where each display's worth starts, never splitting a word that fits.
fn windows(cells: &[u8], width: usize) -> Vec<usize> {
    let mut v = vec![0];
    loop {
        let at = v[v.len() - 1];
        if cells.len() - at <= width { return v }
        let n = (at + 1..=at + width).rev().find(|i| cells[*i] == 0).unwrap_or(at + width);
        // Spaces at the edge don't start the next one.
        match cells[n..].iter().position(|c| *c != 0) { Some(k) => v.push(n + k), None => return v }
    }
}
/// The line as it was last translated. It's only for speed, so it's no part of what a page is.
#[derive(Default)]
struct Kept(RefCell<Option<Box<Laid>>>);
impl Clone for Kept { fn clone(&self) -> Kept { Kept::default() } }
impl PartialEq for Kept { fn eq(&self, _: &Kept) -> bool { true } }
impl std::fmt::Debug for Kept { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Kept") } }
impl Page {
    pub fn new(lines: Vec<String>) -> Page { Page { lines, ..Page::default() } }
    fn text(&self) -> &str { self.lines.get(self.line).map_or("", String::as_str) }
    /// The line as it is now: translated again when it, the braille table or the grade changed.
    fn lay(&mut self, r: &mut Reader) -> Option<Box<Laid>> {
        let (v, w) = (r.translation_revision().ok()?, r.width());
        let was = self.laid.0.take().filter(|l| l.of == self.text());
        if was.as_ref().is_some_and(|l| l.revision == v && l.width == w) { return was }
        let mut l = Laid::new(r, self.text(), v)?;
        // What was at the start stays in view.
        if self.pan > 0 {
            let cell = was.and_then(|mut l| l.b.text_of(self.pan).ok()).and_then(|t| l.b.cell_of(t.first).ok()).unwrap_or(0);
            self.pan = l.starts[l.at(cell).0];
        }
        Some(Box::new(l))
    }
    fn keep(&self, l: Box<Laid>) { *self.laid.0.borrow_mut() = Some(l) }
    /// Goes to a line's start.
    pub fn jump(&mut self, line: usize) {
        self.line = line.min(self.lines.len().saturating_sub(1));
        self.pan = 0;
        self.told = false;
        self.laid = Kept::default();
    }
    pub fn flags() -> SurfaceFlags { SurfaceFlags { raw_terminal: true, ..Default::default() } }
    /// What to show. A line is spoken when it's come to, not again for each pan.
    pub fn draw(&mut self, r: &mut Reader) -> Option<Surface> {
        let l = self.lay(r)?;
        let mut dots = l.b.cells()[self.pan..l.at(self.pan).1.min(self.pan + l.width)].to_vec();
        dots.resize(l.width, 0);
        self.keep(l);
        let speech = Some(if self.told { String::new() } else { self.text().into() });
        Some(Surface { dots: Some(dots), speech, flags: Page::flags(), ..Default::default() })
    }
    /// Moves for the keys that move. False when it's some other key.
    pub fn moved(&mut self, r: &mut Reader, i: &Input) -> bool {
        let last = self.lines.len().saturating_sub(1);
        match i {
            Input::Command(Command::PanRight) => if let Some(l) = self.lay(r) {
                let next = l.starts.get(l.at(self.pan).0 + 1).copied();
                self.keep(l);
                if let Some(c) = next { (self.pan, self.told) = (c, true) } else if self.line < last { self.jump(self.line + 1) }
            },
            Input::Command(Command::PanLeft) => if let Some(l) = self.lay(r) {
                let k = l.at(self.pan).0;
                let before = k.checked_sub(1).map(|k| l.starts[k]);
                self.keep(l);
                if let Some(c) = before { (self.pan, self.told) = (c, true) } else if self.line > 0 {
                    // The end of the one before.
                    self.jump(self.line - 1);
                    if let Some(l) = self.lay(r) {
                        self.pan = l.starts[l.starts.len() - 1];
                        self.keep(l);
                    }
                }
            },
            Input::Command(Command::Next) => if self.line < last { self.jump(self.line + 1) },
            Input::Command(Command::Previous) => if self.line > 0 || self.pan > 0 { self.jump(self.line.saturating_sub((self.pan == 0) as usize)) },
            Input::Command(Command::First) => self.jump(0),
            Input::Command(Command::Last) => self.jump(last),
            _ => return false,
        }
        true
    }
    /// The character over a cell of what's showing.
    pub fn hit(&mut self, r: &mut Reader, cell: usize) -> Option<usize> {
        let mut l = self.lay(r)?;
        let at = self.pan + cell;
        let c = if at < l.at(self.pan).1 { l.b.text_of(at).ok().map(|t| t.first) } else { None };
        self.keep(l);
        c
    }
}
/// The word a character is part of. A finger on the space or comma just after one means that one.
pub fn word_at(t: &str, ch: usize) -> Option<String> {
    let v: Vec<char> = t.chars().collect();
    let inside = |c: char| c.is_alphanumeric() || "'\u{2019}-".contains(c);
    let ch = if inside(*v.get(ch)?) { ch } else { ch.checked_sub(1).filter(|i| inside(v[*i]))? };
    let a = (0..ch).rev().take_while(|i| inside(v[*i])).last().unwrap_or(ch);
    let z = (ch..v.len()).take_while(|i| inside(v[*i])).last().unwrap_or(ch);
    let w: String = v[a..=z].iter().collect();
    let w = w.trim_matches(['\'', '\u{2019}', '-']).to_string();
    w.chars().any(char::is_alphabetic).then_some(w)
}
/// The whole phrase between commas that a character is part of, past a "Same: " label.
pub fn phrase_at(t: &str, ch: usize) -> Option<String> {
    let v: Vec<char> = t.chars().collect();
    let from = v.iter().position(|c| *c == ':').map_or(0, |i| i + 1);
    if ch >= v.len() || ch < from {
        return None;
    }
    let ch = if v[ch] == ',' { ch.checked_sub(1)? } else { ch };
    let a = (from..=ch).rev().take_while(|i| v[*i] != ',').last()?;
    let z = (ch..v.len()).take_while(|i| v[*i] != ',').last()?;
    let w = v[a..=z].iter().collect::<String>().trim().to_string();
    (!w.is_empty()).then_some(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn whole_words() {
        let c = |t: &str| windows(&t.bytes().map(|b| (b != b' ') as u8).collect::<Vec<_>>(), 5);
        assert_eq!((c(""), c("abcde"), c("ab cd ef"), c("abcde fg"), c("abcdefgh"), c("abcde   "), c("ab    cd")), (vec![0], vec![0], vec![0, 6], vec![0, 6], vec![0, 5], vec![0], vec![0, 6]));
    }
    #[test]
    fn fingers() {
        let w = |t: &str, i| word_at(t, i);
        assert_eq!((w("The dog\u{2019}s bone.", 6), w("a, b", 1), w("a  b", 2), w("", 0), w("3 cats", 0)), (Some("dog\u{2019}s".into()), Some("a".into()), None, None, None));
        let p = |t: &str, i| phrase_at(t, i);
        assert_eq!((p("Same: go on, run", 7), p("Same: go on, run", 11), p("Same: go on, run", 14), p("Same: go", 1)), (Some("go on".into()), Some("go on".into()), Some("run".into()), None));
    }
}
