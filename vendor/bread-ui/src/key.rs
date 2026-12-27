//! Keys a screen takes from the firmware: braille chords, typed characters and thumb keys, by the
//! codes the firmware gives them (`native_runtime.h`, KEYS).
use std::fmt;

const CHORD: u32 = 0xF800;
const CHAR: u32 = 0x2800;
/// The firmware's mark, on the NLS eReader, for a chord typed without Space in contracted braille.
const FAKE_SPACE: u32 = 0x200_0000;
/// Set on some typed characters by the firmware; not part of what was typed.
const CHAR_FLAG: u32 = 0x1_0000;
const BACKSPACE: u8 = 0x40;
const ENTER: u8 = 0x80;

thread_local!(static QWERTY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
/// Says whether this display has a QWERTY keyboard, once, at the start. There, Enter with a letter
/// is Ctrl with it, and texts name it that way.
pub fn set_qwerty(on: bool) { QWERTY.with(|q| q.set(on)); }
pub fn qwerty() -> bool { QWERTY.with(|q| q.get()) }

pub const CTRL: u32 = 0x8000;
pub const SHIFT: u32 = 0x4000;
pub const DELETE: u32 = 111;
/// The letters a to z, as Linux key codes.
const LINUX: [u32; 26] = [30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44];
/// The letter Ctrl is held with, on a QWERTY keyboard.
pub fn ctrl_letter(code: u32) -> Option<char> {
    let i = LINUX.iter().position(|l| code == CTRL | l).filter(|_| qwerty())?;
    Some((b'a' + i as u8) as char)
}
/// A text with the keys it names as this display has them: "Undo, Enter+U" is "Undo, Ctrl+U".
pub fn named(text: &str) -> String {
    if !text.contains('+') { return text.into(); }
    if !qwerty() { return spaced(text); }
    let mut o = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = ["Enter+", "Backspace+", "Space+"].iter().filter_map(|k| rest.find(k)).min() {
        let (before, t) = rest.split_at(i);
        o.push_str(before);
        let (k, t) = t.split_at(t.find('+').unwrap() + 1);
        let l = t.chars().next().filter(|c| c.is_ascii_uppercase() && !t[1..].starts_with(|c: char| c.is_alphanumeric()));
        let new = match (k, l) {
            ("Enter+", Some('U')) if o.ends_with("Undo, ") || o.ends_with("Undo: ") => Some("Ctrl+Z".to_string()),
            ("Enter+", Some('M')) => Some("Ctrl+Shift+M".into()),
            ("Enter+", Some(l)) => Some(format!("Ctrl+{l}")),
            ("Backspace+", Some('D')) => Some("Delete".into()),
            ("Backspace+", Some(l)) => Some(format!("Ctrl+Shift+{l}")),
            ("Space+", Some('H' | 'M')) => Some("Ctrl+M".into()),
            _ => None,
        };
        match new { Some(n) => { o.push_str(&n); rest = &t[1..] } None => { o.push_str(k); rest = t } }
    }
    o + rest
}
/// On a braille keyboard, "Undo, Enter+U" is "Undo, Space+U", which is easier to press. Only for
/// letters that mean the same everywhere; the display has some of its own while writing.
fn spaced(text: &str) -> String {
    let b = text.as_bytes();
    let mut o = String::with_capacity(text.len());
    let mut from = 0;
    for (i, _) in text.match_indices("Enter+") {
        let l = b.get(i + 6).copied().unwrap_or(0);
        if !l.is_ascii_uppercase() || "AEGHJKLMNPX".contains(l as char) || b.get(i + 7).is_some_and(u8::is_ascii_alphanumeric) || i > 0 && b[i - 1] == b'+' { continue }
        o.push_str(&text[from..i]);
        o.push_str("Space+");
        from = i + 6;
    }
    o + &text[from..]
}
/// A menu's item, where a letter at its end is a key too: "Find, f" is "Find, f or Ctrl+F".
pub fn named_item(text: &str) -> String {
    if !qwerty() { return named(text); }
    let b = text.as_bytes();
    match b { [.., b',', b' ', l @ b'a'..=b'z'] if !matches!(l, b's' | b'z') => format!("{text} or Ctrl+{}", if text.starts_with("Undo") { 'Z' } else { l.to_ascii_uppercase() as char }), _ => named(text) }
}

/// A key combination. Braille chords are Space with dots; Backspace is dot 7 and Enter dot 8, and
/// a chord may have both. In computer braille, Backspace or Enter with a letter needs Space, or it
/// is typed as text; in contracted braille Space may be left out, and either way is the same key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Key(u32);

impl Key {
    /// The Next thumb key.
    pub const NEXT: Key = Key(0x80_0000);
    /// The Previous thumb key.
    pub const PREVIOUS: Key = Key(0x10_0000);
    /// The Advance thumb key.
    pub const ADVANCE: Key = Key(0x40_0000);
    /// The Back thumb key.
    pub const BACK: Key = Key(0x20_0000);

    /// Space with these dots: bit n-1 for dot n (0x40 Backspace, 0x80 Enter).
    pub const fn chord(dots: u8) -> Key { Key(CHORD | dots as u32) }
    /// Space with a letter (a to z): `Key::space('r')` is Space+R.
    pub fn space(letter: char) -> Key { Key::chord(letter_dots(letter)) }
    /// Enter with a letter: `Key::enter('t')` is Enter+T.
    pub fn enter(letter: char) -> Key { Key::chord(letter_dots(letter) | ENTER) }
    /// Backspace with a letter: `Key::backspace('d')` is Backspace+D.
    pub fn backspace(letter: char) -> Key { Key::chord(letter_dots(letter) | BACKSPACE) }
    /// The same chord with Enter too.
    pub const fn with_enter(self) -> Key { if self.is_chord() { Key(self.0 | ENTER as u32) } else { self } }
    /// The same chord with Backspace too.
    pub const fn with_backspace(self) -> Key { if self.is_chord() { Key(self.0 | BACKSPACE as u32) } else { self } }
    /// A letter typed on its own. A list uses letters to move to the row they start; a screen
    /// that takes one gives that up for it.
    pub fn typed(letter: char) -> Key { Key::typed_dots(letter_dots(letter)) }
    /// Dots typed on their own, as a character.
    pub const fn typed_dots(dots: u8) -> Key { Key(CHAR | dots as u32) }
    /// Whether it is a character typed on its own.
    pub const fn is_typed(self) -> bool { self.0 & !0xFF == CHAR }
    /// A key by the firmware's code, as an app receives it.
    pub const fn from_code(code: u32) -> Key {
        if code & 0xFF00 == CHORD { Key(code & !FAKE_SPACE) }
        else if code & !(CHAR_FLAG | 0xFF) == CHAR { Key(code & !CHAR_FLAG) }
        else { Key(code) }
    }
    /// The same for a screen that takes keys as they come: Space with a letter is Enter with it,
    /// unless it's one the display has for itself, so a screen only has to know the one.
    pub const fn pressed(code: u32) -> Key {
        if code & !0x3F == CHORD && free(code as u8, false) { Key(code | ENTER as u32) } else { Key::from_code(code) }
    }
    /// Its code, as the firmware gives it with Space.
    pub const fn code(self) -> u32 { self.0 }
    /// A chord's or typed character's dots (bit n-1 for dot n).
    pub const fn dots(self) -> Option<u8> {
        if self.is_chord() || self.0 & !0xFF == CHAR { Some(self.0 as u8) } else { None }
    }
    const fn is_chord(self) -> bool { self.0 & !0xFF == CHORD }
    /// Every code the firmware gives this key: a chord with Backspace or Enter and dots also comes
    /// without Space, marked, on the NLS eReader.
    /// While writing (`doc`), more of Space's letters are the display's own.
    pub(crate) fn codes(self, doc: bool) -> Vec<u32> {
        let mut codes = vec![self.0];
        if self.is_chord() && self.0 & 0xC0 != 0 && self.0 & 0x3F != 0 { codes.push(self.0 | FAKE_SPACE); }
        if self.is_chord() && self.0 & 0xC0 == 0x80 && free(self.0 as u8 & 0x3F, doc) { codes.push(CHORD | self.0 & 0x3F); }
        if self.is_typed() { codes.push(self.0 | CHAR_FLAG); }
        codes.extend(self.ctrl());
        codes
    }
    /// What a chord of Enter or Backspace with a letter is on a QWERTY keyboard.
    fn ctrl(self) -> Option<u32> {
        if !qwerty() || !self.is_chord() { return None; }
        let i = LETTERS.iter().position(|l| *l as u32 == self.0 & 0x3F)?;
        Some(match (self.0 & 0xC0, i) {
            (0x80, 12) => CTRL | SHIFT | LINUX[i],    // Ctrl+M is the menu key
            (0x80, _) => CTRL | LINUX[i],
            (0x40, 3) => DELETE,
            (0x40, _) => CTRL | SHIFT | LINUX[i],
            _ => return None,
        })
    }
    /// Whether pressing `self` is this key, by either of its names.
    pub(crate) fn is(self, of: Key) -> bool { self == of || of.ctrl() == Some(self.0) || self.0 & 0xC0 == 0 && Key::pressed(self.0) == of }
}

impl fmt::Display for Key {
    /// As the firmware's own help names keys: "Space+R", "Enter+T", "Backspace+Enter+T".
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Key::NEXT => return f.write_str("Next"),
            Key::PREVIOUS => return f.write_str("Previous"),
            Key::ADVANCE => return f.write_str("Advance"),
            Key::BACK => return f.write_str("Back"),
            _ => {}
        }
        let Some(dots) = self.dots() else { return write!(f, "key {:#x}", self.0) };
        let rest = dots & 0x3F;
        let name = LETTERS.iter().position(|&d| d == rest).map(|i| char::from(b'A' + i as u8).to_string())
            .unwrap_or_else(|| format!("Dots{}", (1..=6).filter(|n| rest >> (n - 1) & 1 == 1).map(|n| n.to_string()).collect::<String>()));
        if !self.is_chord() { return f.write_str(&name.to_lowercase()); }
        let mut parts = Vec::new();
        if dots & BACKSPACE != 0 { parts.push("Backspace".to_string()); }
        if dots & ENTER != 0 { parts.push("Enter".to_string()); }
        if parts.is_empty() { parts.push("Space".to_string()); }
        if rest != 0 { parts.push(name); }
        f.write_str(&parts.join("+"))
    }
}

/// Whether Space with a letter isn't the display's own. E is exit, G the braille grade, M and H
/// menus, A and L move about; J is left for apps. While writing it also has F, K, N, P and X.
const fn free(dots: u8, doc: bool) -> bool {
    let mut i = 0;
    while i < 26 {
        if LETTERS[i] == dots {
            let c = b'a' + i as u8;
            return !matches!(c, b'a' | b'e' | b'g' | b'h' | b'j' | b'l' | b'm') && !(doc && matches!(c, b'f' | b'k' | b'n' | b'p' | b'x'));
        }
        i += 1;
    }
    false
}
/// The letters a to z, as dots (bit n-1 for dot n).
const LETTERS: [u8; 26] = [
    0x01, 0x03, 0x09, 0x19, 0x11, 0x0B, 0x1B, 0x13, 0x0A, 0x1A, 0x05, 0x07, 0x0D,
    0x1D, 0x15, 0x0F, 0x1F, 0x17, 0x0E, 0x1E, 0x25, 0x27, 0x3A, 0x2D, 0x3D, 0x35,
];

fn letter_dots(letter: char) -> u8 {
    let c = letter.to_ascii_lowercase();
    assert!(c.is_ascii_lowercase(), "a letter key is a to z; use Key::chord for other dots");
    LETTERS[(c as u8 - b'a') as usize]
}

#[cfg(test)]
mod qwerty_tests {
    use super::*;
    #[test]
    fn space_does_what_enter_does() {
        let sp = |c: char| Key::pressed(Key::chord(letter_dots(c)).code());
        assert!(Key::space('i').is(Key::enter('i')) && !Key::space('e').is(Key::enter('e')) && sp('i') == Key::enter('i') && sp('n') == Key::enter('n') && sp('h') == Key::space('h') && sp('j') == Key::space('j') && sp('e') != Key::enter('e'));
        // The display's own while writing are left to it.
        assert!(Key::enter('n').codes(false).contains(&Key::space('n').code()) && !Key::enter('n').codes(true).contains(&Key::space('n').code()) && Key::enter('b').codes(true).contains(&Key::space('b').code()));
        assert_eq!(named("Up: Enter+U. Next, Enter+N. Both: Backspace+Enter+T, Enter+Tab"), "Up: Space+U. Next, Enter+N. Both: Backspace+Enter+T, Enter+Tab");
    }
    #[test]
    fn names() {
        assert_eq!((named("Undo, Enter+U"), named_item("Find, f")), ("Undo, Space+U".into(), "Find, f".into()));
        assert!(!Key::enter('b').codes(false).contains(&(CTRL | 48)));
        set_qwerty(true);
        for (a, b) in [("Undo, Enter+U", "Undo, Ctrl+Z"), ("Move up, Enter+U", "Move up, Ctrl+U"), ("Deleted. Undo: Enter+U", "Deleted. Undo: Ctrl+Z"), ("Remove, Backspace+D", "Remove, Delete"), ("Move, Enter+M", "Move, Ctrl+Shift+M"), ("Enter+N, Enter+P: heading\nSpace+H: menu", "Ctrl+N, Ctrl+P: heading\nCtrl+M: menu"), ("2+2, Enter+ and Enter+Fish", "2+2, Enter+ and Enter+Fish"), ("Find, f", "Find, f or Ctrl+F"), ("Undo, u", "Undo, u or Ctrl+Z"), ("Hello, world", "Hello, world"), ("caf\u{e9}, Enter+B", "caf\u{e9}, Ctrl+B")] { assert_eq!(named_item(a), b); }
        assert!(Key::enter('b').codes(false).contains(&(CTRL | 48)) && Key::from_code(CTRL | 48).is(Key::enter('b')) && Key::from_code(DELETE).is(Key::backspace('d')) && !Key::from_code(CTRL | 48).is(Key::enter('c')));
        set_qwerty(false);
    }
}
