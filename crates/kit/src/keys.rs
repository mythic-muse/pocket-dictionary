//! Shortcuts under the names each keyboard has for them. An app gives each as Enter or Backspace
//! with a letter; on a braille keyboard Space with it works too, and on a QWERTY one, Ctrl.
use bread_ui::{Ctx, Item, Key, ListScreen};
use std::cell::Cell;

const CTRL: u32 = 0x8000;
const SHIFT: u32 = 0x4000;
const DELETE: u32 = 111;
/// The letters a to z, as Linux key codes.
const LINUX: [u32; 26] = [30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44];
/// Letters the display uses with Space itself: E is exit, G the braille grade, M and H menus, A and
/// L move about.
const TAKEN: &str = "aeghlm";

thread_local!(static QWERTY: Cell<bool> = const { Cell::new(false) });
/// Says whether this display has a QWERTY keyboard, once, at the start.
pub fn set_qwerty(on: bool) { QWERTY.set(on) }
pub fn qwerty() -> bool { QWERTY.get() }

/// The letter Ctrl is held with, on a QWERTY keyboard.
pub fn ctrl_letter(code: u32) -> Option<char> {
    let i = LINUX.iter().position(|l| code == CTRL | l).filter(|_| qwerty())?;
    Some((b'a' + i as u8) as char)
}
/// Other keys that do what this one does.
fn also(key: Key) -> Vec<Key> {
    let find = |of: fn(char) -> Key| ('a'..='z').find(|c| of(*c) == key);
    let code = |c: char| LINUX[(c as u8 - b'a') as usize];
    match (find(Key::enter), find(Key::backspace)) {
        // Ctrl+M is the menu key.
        (Some('m'), _) if qwerty() => vec![Key::from_code(CTRL | SHIFT | code('m'))],
        (Some(c), _) if qwerty() => vec![Key::from_code(CTRL | code(c))],
        (Some(c), _) if !TAKEN.contains(c) => vec![Key::space(c)],
        (_, Some('d')) if qwerty() => vec![Key::from_code(DELETE)],
        (_, Some(c)) if qwerty() => vec![Key::from_code(CTRL | SHIFT | code(c))],
        _ => vec![],
    }
}
/// A key a screen gets as it comes, as the one key an app has to know: Space with a letter is Enter
/// with it.
pub fn pressed(code: u32) -> Key {
    let k = Key::from_code(code);
    ('a'..='z').find(|c| !TAKEN.contains(*c) && Key::space(*c) == k).map_or(k, Key::enter)
}
/// A text with the keys it names as this display has them: "Up, Enter+U" is "Up, Ctrl+U" or "Up,
/// Space+U".
pub fn named(text: &str) -> String {
    let (mut o, mut rest) = (String::with_capacity(text.len()), text);
    while let Some(i) = ["Enter+", "Backspace+"].iter().filter_map(|k| rest.find(k)).min() {
        let (before, t) = rest.split_at(i);
        o.push_str(before);
        let (k, t) = t.split_at(t.find('+').unwrap() + 1);
        let l = t.chars().next().filter(|c| c.is_ascii_uppercase() && !t[1..].starts_with(|c: char| c.is_alphanumeric()));
        let new = match (k, l, qwerty()) {
            ("Enter+", Some('M'), true) => "Ctrl+Shift+M".into(),
            ("Enter+", Some(l), true) => format!("Ctrl+{l}"),
            ("Backspace+", Some('D'), true) => "Delete".into(),
            ("Backspace+", Some(l), true) => format!("Ctrl+Shift+{l}"),
            ("Enter+", Some(l), false) if !TAKEN.contains(l.to_ascii_lowercase()) => format!("Space+{l}"),
            _ => { o.push_str(k); rest = t; continue }
        };
        o.push_str(&new);
        rest = &t[1..];
    }
    o + rest
}
/// A menu's item, where a letter at its end is a key too: "Next, n" is "Next, n or Ctrl+N".
pub fn named_item(text: &str) -> String {
    match text.as_bytes() { [.., b',', b' ', l @ b'a'..=b'z'] if qwerty() => format!("{text} or Ctrl+{}", l.to_ascii_uppercase() as char), _ => named(text) }
}

/// Adds a shortcut to a list or one of its rows, on every key it has.
pub trait Shortcut<A>: Sized {
    fn shortcut(self, key: Key, name: &str, run: impl Fn(&mut A, &mut Ctx<A>) + Clone + 'static) -> Self;
}
impl<A> Shortcut<A> for ListScreen<A> {
    fn shortcut(self, key: Key, name: &str, run: impl Fn(&mut A, &mut Ctx<A>) + Clone + 'static) -> Self {
        also(key).into_iter().fold(self.action_on(key, named(name), run.clone()), |l, k| l.hotkey(k, run.clone()))
    }
}
impl<A> Shortcut<A> for Item<A> {
    fn shortcut(self, key: Key, name: &str, run: impl Fn(&mut A, &mut Ctx<A>) + Clone + 'static) -> Self {
        also(key).into_iter().fold(self.action_on(key, named(name), run.clone()), |l, k| l.hotkey(k, run.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_keyboard() {
        assert_eq!(named("Up: Enter+U. Menu, Enter+M. Remove, Backspace+D"), "Up: Space+U. Menu, Enter+M. Remove, Backspace+D");
        assert!(also(Key::enter('u')) == [Key::space('u')] && also(Key::enter('e')).is_empty() && also(Key::backspace('d')).is_empty());
        assert!(pressed(Key::space('u').code()) == Key::enter('u') && pressed(Key::space('h').code()) == Key::space('h'));
        assert_eq!(named_item("Next, n"), "Next, n");
        set_qwerty(true);
        assert_eq!(named("Up: Enter+U. Menu, Enter+M. Remove, Backspace+D"), "Up: Ctrl+U. Menu, Ctrl+Shift+M. Remove, Delete");
        assert!(also(Key::enter('u')) == [Key::from_code(CTRL | 22)] && also(Key::backspace('d')) == [Key::from_code(DELETE)]);
        assert_eq!((named_item("Next, n"), ctrl_letter(CTRL | 22)), ("Next, n or Ctrl+N".into(), Some('u')));
        set_qwerty(false);
    }
}
