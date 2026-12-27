//! Text to read, drawn by us so a routing key can say which word is under the finger: the
//! display's own lists don't tell.
use bread_app::{Command, Input, SurfaceFlags};
use bread_ui::{Positions, Reader, Surface};
use std::{cell::RefCell, ops::Range};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub lines: Vec<String>,
    pub line: usize,
    /// The first character showing.
    at: usize,
    /// What the display's own speech says after a move, once.
    say: String,
    laid: Kept,
}
/// Where a long text can be cut for translating: after a sentence, else after a word, and not in
/// the middle of words in capitals, which share a sign. In characters, each piece's length.
fn pieces(t: &str) -> Vec<usize> {
    let c: Vec<char> = t.chars().collect();
    let loud = |w: &mut dyn Iterator<Item = &char>| { let (mut up, mut low) = (0, 0); for c in w.skip_while(|c| c.is_whitespace()).take_while(|c| !c.is_whitespace()) { up += c.is_uppercase() as u32; low += c.is_lowercase() as u32 } up > 1 && low == 0 };
    let mut v = vec![];
    let mut from = 0;
    for i in 1..c.len() {
        if !c[i - 1].is_whitespace() || c[i].is_whitespace() { continue }
        let n = i - from;
        if n < 100 { continue }
        let last = c[from..i].iter().rfind(|c| !c.is_whitespace()).copied().unwrap_or(' ');
        if (n >= 200 || ".?!/:;\u{2026}\u{201D}\"".contains(last)) && (n >= 1000 || !(loud(&mut c[from..i].iter().rev()) && loud(&mut c[i..].iter()))) {
            v.push(n);
            from = i;
        }
    }
    v.push(c.len() - from);
    v
}
struct Piece {
    b: Box<dyn Positions>, text: usize, cell: usize, len: usize,
    /// Where each word starts, in characters and in cells. A space is a space in braille too, so
    /// counting words says which is which without asking the display, which is slow. Empty if
    /// there aren't as many in each.
    words: Vec<(usize, usize)>,
}
fn starts(gap: impl Iterator<Item = bool>) -> Vec<usize> {
    let mut was = true;
    gap.enumerate().filter_map(|(i, g)| { let new = was && !g; was = g; new.then_some(i) }).collect()
}
/// A line in braille, translated only as far as it's been read. Asking the display which character
/// a cell came from has it translate all of what it was given, over and over, so in a cell with
/// hundreds of words every pan took a while.
struct Laid {
    of: String,
    revision: u32,
    width: usize,
    pieces: Vec<Piece>,
    /// Pieces not translated yet, the next one last.
    rest: Vec<String>,
    cells: Vec<u8>,
    /// Where each display's worth starts, never splitting a word that fits.
    starts: Vec<usize>,
    all: bool,
    now: usize,
}
impl Laid {
    fn new(of: &str, revision: u32, width: usize) -> Laid {
        let mut c = of.chars();
        let mut rest: Vec<String> = pieces(of).into_iter().map(|n| c.by_ref().take(n).collect()).collect();
        rest.reverse();
        Laid { of: of.into(), revision, width, pieces: vec![], rest, cells: vec![], starts: vec![0], all: false, now: 0 }
    }
    /// Translates the next piece. False when there isn't one.
    fn more(&mut self, r: &mut Reader) -> Option<bool> {
        let Some(t) = self.rest.pop() else { return Some(false) };
        let b = r.braille(&t, false, 0).ok()?;
        let (text, cell) = self.pieces.last().map_or((0, 0), |p| (p.text + p.len, self.cells.len()));
        self.cells.extend(b.cells());
        // The space between two pieces is still a space.
        if !self.rest.is_empty() && self.cells.last() != Some(&0) { self.cells.push(0) }
        let (x, y) = (starts(t.chars().map(char::is_whitespace)), starts(b.cells().iter().map(|c| *c == 0)));
        let words = if x.len() == y.len() { x.into_iter().zip(y).collect() } else { vec![] };
        self.pieces.push(Piece { b, text, cell, len: t.chars().count(), words });
        Some(true)
    }
    fn reach(&mut self, r: &mut Reader, cells: usize) -> Option<()> {
        while self.cells.len() < cells && self.more(r)? {}
        Some(())
    }
    /// Finds where one more display's worth starts. False past the last.
    fn step(&mut self, r: &mut Reader) -> Option<bool> {
        if self.all { return Some(false) }
        let (at, w) = (*self.starts.last()?, self.width);
        self.reach(r, at + w + 1)?;
        self.all = true;
        if self.cells.len() - at <= w { return Some(false) }
        let mut n = (at + 1..=at + w).rev().find(|i| self.cells[*i] == 0).map_or(at + w, |e| e + 1);
        loop {
            self.reach(r, n + 1)?;
            match self.cells.get(n) { Some(0) => n += 1, Some(_) => break, None => return Some(false) }
        }
        self.all = false;
        self.starts.push(n);
        Some(true)
    }
    fn end(&mut self, r: &mut Reader) -> Option<()> { while self.step(r)? {} Some(()) }
    fn cell_of(&mut self, r: &mut Reader, ch: usize) -> Option<usize> {
        while self.pieces.last().is_none_or(|p| p.text + p.len <= ch) && self.more(r)? {}
        let p = self.pieces.iter_mut().rev().find(|p| p.text <= ch)?;
        let ch = (ch - p.text).min(p.len);
        if let Ok(k) = p.words.binary_search_by_key(&ch, |w| w.0) { return Some(p.cell + p.words[k].1) }
        Some(p.cell + p.b.cell_of(ch).ok()?)
    }
    /// The first character of what a cell stands for.
    fn text_of(&mut self, cell: usize) -> Option<usize> {
        let p = self.pieces.iter_mut().rev().find(|p| p.cell <= cell)?;
        let n = (cell - p.cell).min(p.b.cells().len());
        if let Ok(k) = p.words.binary_search_by_key(&n, |w| w.1) { return Some(p.text + p.words[k].0) }
        Some(p.text + p.b.text_of(n).ok()?.first)
    }
}
/// The line as it was last laid out. It's only for speed, so it's no part of what a page is.
#[derive(Default)]
struct Kept(RefCell<Option<Box<Laid>>>);
impl Clone for Kept { fn clone(&self) -> Kept { Kept::default() } }
impl PartialEq for Kept { fn eq(&self, _: &Kept) -> bool { true } }
impl std::fmt::Debug for Kept { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("Kept") } }
impl Page {
    pub fn new(lines: Vec<String>) -> Page {
        let say = lines.first().cloned().unwrap_or_default();
        Page { lines, line: 0, at: 0, say, laid: Kept::default() }
    }
    /// The first character showing.
    pub fn first(&self) -> usize {
        self.at
    }
    fn text(&self) -> &str {
        self.lines.get(self.line).map_or("", String::as_str)
    }
    fn lay(&self, r: &mut Reader) -> Option<Box<Laid>> {
        let (v, w) = (r.translation_revision().ok()?, r.width());
        let mut l = self.laid.0.take().filter(|l| l.revision == v && l.width == w && l.of == self.text()).unwrap_or_else(|| Box::new(Laid::new(self.text(), v, w)));
        let cell = l.cell_of(r, self.at)?;
        // One past it too: that's where what's showing ends.
        while *l.starts.last()? <= cell && l.step(r)? {}
        l.now = l.starts.iter().rposition(|s| *s <= cell).unwrap_or(0);
        if l.now + 1 == l.starts.len() { l.step(r)?; }
        Some(l)
    }
    fn keep(&self, l: Box<Laid>) { *self.laid.0.borrow_mut() = Some(l) }
    fn window(&mut self, r: &mut Reader, l: &mut Laid, k: usize) {
        while l.starts.len() <= k + 1 && l.step(r).unwrap_or(false) {}
        if let Some(x) = l.text_of(l.starts[k]) {
            self.at = x;
            let end = l.starts.get(k + 1).copied().and_then(|c| l.text_of(c)).unwrap_or(usize::MAX);
            self.say = self.text().chars().skip(x).take(end.saturating_sub(x)).collect();
        }
    }
    pub fn jump(&mut self, line: usize) {
        self.line = line.min(self.lines.len().saturating_sub(1));
        self.at = 0;
        self.say = self.text().into();
    }
    /// Goes to a line's start, or its last window when coming back from the one after.
    pub fn go(&mut self, r: &mut Reader, line: usize, end: bool) {
        self.jump(line);
        if end {
            if let Some(mut l) = self.lay(r) {
                let _ = l.end(r);
                let k = l.starts.len() - 1;
                self.window(r, &mut l, k);
                self.keep(l);
            }
        }
    }
    pub fn flags() -> SurfaceFlags {
        SurfaceFlags { raw_terminal: true, ..Default::default() }
    }
    pub fn draw(&self, r: &mut Reader) -> Option<Surface> {
        let l = self.lay(r)?;
        let w = r.width();
        let a = l.starts[l.now];
        let z = l.starts.get(l.now + 1).copied().unwrap_or(l.cells.len()).min(a + w);
        let mut dots = l.cells[a..z].to_vec();
        dots.resize(w, 0);
        self.keep(l);
        Some(Surface { dots: Some(dots), speech: Some(self.say.clone()), flags: Page::flags(), ..Default::default() })
    }
    /// As `draw`, with dots 7 and 8 under these characters of the line.
    pub fn draw_marked(&self, r: &mut Reader, under: Option<std::ops::Range<usize>>) -> Option<Surface> {
        let mut s = self.draw(r)?;
        if let Some(u) = under.filter(|u| u.start < u.end) {
            let mut l = self.lay(r)?;
            let a = l.starts[l.now];
            let z = l.starts.get(l.now + 1).copied().unwrap_or(l.cells.len()).min(a + r.width());
            // All the way to the end doesn't need the end finding.
            let (from, to) = (l.cell_of(r, u.start)?, if u.end == usize::MAX { z } else { l.cell_of(r, u.end)? });
            // A space at the end of the display isn't part of anything.
            let z = if to >= z && z > a && l.cells[z - 1] == 0 { z - 1 } else { z };
            for d in s.dots.iter_mut().flat_map(|d| &mut d[from.clamp(a, z) - a..to.clamp(a, z) - a]) {
                *d |= 0xC0;
            }
            self.keep(l);
        }
        Some(s)
    }
    /// Moves for the keys that move. False when it's some other key.
    pub fn moved(&mut self, r: &mut Reader, i: &Input) -> bool {
        let last = self.lines.len().saturating_sub(1);
        match i {
            Input::Command(Command::PanRight) => {
                let Some(mut l) = self.lay(r) else { return true };
                if l.now + 1 < l.starts.len() {
                    let k = l.now + 1;
                    self.window(r, &mut l, k);
                    self.keep(l);
                } else if self.line < last {
                    self.go(r, self.line + 1, false);
                } else { self.keep(l) }
            }
            Input::Command(Command::PanLeft) => {
                let Some(mut l) = self.lay(r) else { return true };
                if l.now > 0 {
                    let k = l.now - 1;
                    self.window(r, &mut l, k);
                    self.keep(l);
                } else if self.line > 0 {
                    self.go(r, self.line - 1, true);
                } else { self.keep(l) }
            }
            Input::Command(Command::Next) => if self.line < last { self.go(r, self.line + 1, false) },
            Input::Command(Command::Previous) => if self.line > 0 || self.at > 0 { self.go(r, self.line.saturating_sub((self.at == 0) as usize), false) },
            Input::Command(Command::First) => self.go(r, 0, false),
            Input::Command(Command::Last) => self.go(r, last, false),
            _ => return false,
        }
        true
    }
    /// The character over a cell of what's showing.
    pub fn hit(&self, r: &mut Reader, cell: usize) -> Option<usize> {
        let mut l = self.lay(r)?;
        let at = l.starts[l.now] + cell;
        let end = l.starts.get(l.now + 1).copied().unwrap_or(l.cells.len());
        let c = if at < end { l.text_of(at) } else { None };
        self.keep(l);
        c
    }
}
/// A word: its line, and its characters there.
pub type Word = (usize, Range<usize>);
/// A passage being marked with two routing keys.
#[derive(Default)]
pub struct Passage {
    start: Option<Word>,
    end: Option<Word>,
}
impl Passage {
    /// A routing key: the start, then the end, then a new start. True when that finishes one.
    pub fn press(&mut self, w: Word) -> bool {
        match (&self.start, &self.end) {
            (Some(s), None) => {
                // The two ends can come either way round.
                let before = (w.0, w.1.start) < (s.0, s.1.start);
                self.end = Some(w);
                if before {
                    std::mem::swap(&mut self.start, &mut self.end);
                }
                true
            }
            _ => {
                *self = Passage { start: Some(w), end: None };
                false
            }
        }
    }
    /// What's marked on a line of `len` characters.
    pub fn on(&self, line: usize, len: usize) -> Option<Range<usize>> {
        let (a, r) = self.start.as_ref()?;
        let (z, e) = self.end.as_ref().map_or((a, r.end), |(z, e)| (z, e.end));
        (*a <= line && line <= *z).then(|| if *a == line { r.start } else { 0 }..if *z == line { e } else { len })
    }
    pub fn started(&self) -> bool {
        self.start.is_some()
    }
    /// Its first character and the one past its last, each with its line, once it has both ends.
    pub fn ends(&self) -> Option<((usize, usize), (usize, usize))> {
        let (a, z) = (self.start.as_ref()?, self.end.as_ref()?);
        Some(((a.0, a.1.start), (z.0, z.1.end)))
    }
    /// The passage, once it has both ends.
    pub fn text(&self, lines: &[String]) -> Option<String> {
        let (a, z) = (self.start.as_ref()?.0, self.end.as_ref()?.0);
        let part = |i: usize| {
            let c: Vec<char> = lines[i].chars().collect();
            self.on(i, c.len()).map(|r| c[r].iter().collect::<String>())
        };
        Some((a..=z).filter_map(part).collect::<Vec<_>>().join(" "))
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
/// The characters of the word one is in, with any punctuation on it. A space means the word before.
pub fn run_at(t: &str, ch: usize) -> Option<std::ops::Range<usize>> {
    let v: Vec<char> = t.chars().collect();
    let ch = if v.get(ch)?.is_whitespace() { (0..ch).rev().find(|i| !v[*i].is_whitespace())? } else { ch };
    let a = (0..ch).rev().find(|i| v[*i].is_whitespace()).map_or(0, |i| i + 1);
    let z = (ch..v.len()).find(|i| v[*i].is_whitespace()).unwrap_or(v.len());
    Some(a..z)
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
    fn fingers() {
        let long = "Words and more of them, for a while. ".repeat(30) + &"ALL LOUD ".repeat(60) + "Then quiet.";
        let p = pieces(&long);
        assert!(p.iter().sum::<usize>() == long.chars().count() && p.iter().all(|n| *n < 800) && p.iter().filter(|n| **n > 260).count() == 1, "{p:?}");
        assert_eq!((pieces(""), pieces("short one")), (vec![0], vec![9]));
        let w = |t: &str, i| word_at(t, i);
        assert_eq!((w("The dog\u{2019}s bone.", 6), w("a, b", 1), w("a  b", 2), w("", 0), w("3 cats", 0)), (Some("dog\u{2019}s".into()), Some("a".into()), None, None, None));
        assert_eq!((run_at("go on, now", 4), run_at("go on, now", 6), run_at("go on, now", 9), run_at(" a", 0), run_at("a", 1)), (Some(3..6), Some(3..6), Some(7..10), None, None));
        let p = |t: &str, i| phrase_at(t, i);
        assert_eq!((p("Same: go on, run", 7), p("Same: go on, run", 11), p("Same: go on, run", 14), p("Same: go", 1)), (Some("go on".into()), Some("go on".into()), Some("run".into()), None));
    }
}
