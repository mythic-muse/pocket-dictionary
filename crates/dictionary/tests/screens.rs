use pocket_dictionary::*;
use bread_app::{Command, Input};
use bread_ui::Key;
use rig::Rig;
use std::path::{Path, PathBuf};
fn data() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/shelf") }
fn kept(n: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("dict-{n}-{}", std::process::id())).join("words.json");
    let _ = std::fs::remove_dir_all(p.parent().unwrap());
    p
}
fn rig(f: &Path) -> Rig<Dict> { Rig::new(Dict::open(&data(), f), home()) }
fn go(r: &mut Rig<Dict>, c: Command) { r.key(Input::Command(c)) }
/// Pans until some text is showing.
fn pan_to(r: &mut Rig<Dict>, t: &str) {
    for _ in 0..3000 {
        if r.f.cells.contains(t) { return }
        let was = r.f.cells.clone();
        go(r, Command::PanRight);
        if r.f.cells == was { break }
    }
    panic!("never saw {t}, ended on {}", r.f.cells);
}
/// A finger on the display, over some text.
fn touch(r: &mut Rig<Dict>, t: &str) { let i = r.f.cells.find(t).unwrap(); r.key(Input::Route(i)) }

#[test]
fn a_visit() {
    let f = kept("visit");
    let mut r = rig(&f);
    r.press("Look up");
    r.type_in("Sauntered");
    assert_eq!(r.kind(), "drawn");
    assert!(r.f.cells.starts_with("saunter, Wiktionary"), "{}", r.f.cells);
    r.key(Input::Text('s'));
    assert_eq!(r.said(), "Saved saunter");
    // Any word, straight from the text.
    pan_to(&mut r, "leisurely");
    touch(&mut r, "leisurely");
    assert!(r.f.cells.starts_with("leisurely, "), "{}", r.f.cells);
    r.exit();
    assert!(r.f.cells.contains("leisurely"), "Exit goes back to where the word was pressed: {}", r.f.cells);
    r.key(Input::Text('n'));
    assert!(r.f.cells.starts_with("WordNet"), "{}", r.f.cells);
    // In the lines of similar words, a finger gets the whole phrase.
    pan_to(&mut r, "Close:");
    touch(&mut r, "gait");
    assert!(r.f.cells.starts_with("gait, "), "{}", r.f.cells);
    r.exit();
    r.key(Input::Command(Command::Select));
    assert_eq!(r.f.options, ["Look up, w", "Remove from saved, s", "Next source, n"]);
    r.answer(2);
    assert!(["WordNet", "Webster"].iter().any(|s| r.f.cells.starts_with(s)), "{}", r.f.cells);
    r.key(Input::Raw { key_type: 2, state: 255, aux: 0, source: 0, value: Key::enter('w').code() });
    r.type_in("definately");
    assert!(r.f.cells.contains("definately") || r.texts()[..2] == ["No definately. Did you mean:", "definitely"]);
    if r.kind() == "list" { r.press("definitely") }
    drop(r);
    let mut r = rig(&f);
    assert!(r.texts().contains(&"Saved words, 1"));
    r.press("Saved");
    r.menu("saunter", "Remove");
    assert_eq!(r.texts(), ["no saved words"]);
    r.exit();
    r.press("Find by");
    r.type_in("dr?gonfl*");
    assert!(r.texts().contains(&"dragonfly") && r.texts()[0].contains("word"), "{:?}", r.texts());
    r.exit();
    r.press("Surprise");
    r.exit();
    r.press("Look up");
    r.type_in("qqqqzzzzxxxx");
    assert!(r.said().contains("No "));
    r.dismiss();
    // Sources: off, and in another order.
    r.press("Settings");
    r.press("Dictionaries");
    r.press("Wiktionary");
    r.on("Webster", Key::enter('u').code());
    assert_eq!(r.texts()[..3], ["Wiktionary: off", "Webster's 1913: on", "WordNet: on"]);
    r.press("WordNet");
    let mut r = rig(&f);
    r.press("Look up");
    r.type_in("dog");
    assert!(r.f.cells.starts_with("dog, Webster"), "{}", r.f.cells);
    std::fs::remove_dir_all(f.parent().unwrap()).unwrap();
}
#[test]
fn every_word_can_be_pressed() {
    let f = kept("press");
    let mut r = rig(&f);
    for w in ["run", "yeet", "polish", "tarot", "ice cream", "plural"] {
        r.press("Look up");
        r.type_in(w);
        assert_eq!(r.kind(), "drawn", "{w}");
        let mut n = 0;
        for k in 0..400 {
            let depth = r.f.stack.len();
            r.key(Input::Route(k * 7 % 20));
            // One press opens one thing: a word, a list of guesses, or a message.
            assert!(r.f.stack.len() <= depth + 1);
            while r.f.stack.len() > depth { n += 1; if r.kind() == "message" { r.dismiss() } else { r.exit() } }
            go(&mut r, [Command::PanRight, Command::PanRight, Command::Next, Command::PanLeft, Command::Previous][k % 5]);
        }
        assert!(n > 100, "{w} {n}");
        r.exit();
        assert_eq!(r.kind(), "list");
    }
    std::fs::remove_dir_all(f.parent().unwrap()).unwrap();
}
#[test]
fn patterns() {
    let f = |p: &str, w: &str| find::fits(&p.chars().collect::<Vec<_>>(), &w.chars().collect::<Vec<_>>());
    assert!(f("a*b?c", "axxbbyc") && f("*", "") && f("???", "cat") && f("*ing", "singing") && !f("???", "cats") && !f("a*b", "abc"));
    assert!(self_test(&data()).unwrap().contains("spelling"));
}

#[test]
fn panning_is_quick() {
    let mut r = rig(&kept("pans"));
    r.press("Look up");
    r.type_in("run");
    let n = r.pans();
    // Each line is translated once, when it is come to.
    assert!(n.0 > 100 && n.1 < n.0 / 2 && n.2 < 3000, "{n:?}");
}

/// Stands in for the display's package tool: it has two dictionaries, and only knows of one until
/// it's asked for a new list.
const OPKG: &str = r#"#!/bin/sh
echo "$@" >> HERE/asked
case "$1" in
    update) touch HERE/list;;
    install)
        case "$2" in *.ipk) n=$(basename "$2"); n=${n%%_*};; *) n=$2; [ -f HERE/list ] || { echo "Unknown package '$n'."; echo "Collected errors:"; exit 255; };; esac
        [ "$n" != dictionary-webster ] || { echo "Collected errors:"; echo " * Could not lock /opt/tmp/opkg.lock"; exit 255; }
        cp -rL "SHELF/$n" HERE/share/;;
    remove) rm -r "HERE/share/${2:?}";;
esac
"#;

#[test]
fn choosing_dictionaries() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let f = kept("choosing");
    let d = f.parent().unwrap().to_path_buf();
    fs::create_dir_all(d.join("share")).unwrap();
    fs::create_dir_all(d.join("usb")).unwrap();
    fs::write(d.join("opkg"), OPKG.replace("HERE", d.to_str().unwrap()).replace("SHELF", data().to_str().unwrap())).unwrap();
    fs::set_permissions(d.join("opkg"), fs::Permissions::from_mode(0o755)).unwrap();
    let mut t = Dict::open(&d.join("share"), &f);
    t.shop = get::Shop { opkg: d.join("opkg"), drives: vec![d.join("usb")], part: d.clone(), said: d.join("log") };
    assert_eq!(self_test(&d.join("share")).unwrap(), "no dictionaries yet");
    let mut r = Rig::new(t, home());
    let asked = |d: &Path| fs::read_to_string(d.join("asked")).unwrap();
    assert_eq!(r.texts(), ["Get a dictionary", "Settings and help"]);
    r.press("Get a");
    assert_eq!(r.texts(), ["Wiktionary: get, 20 MB", "WordNet: get, 9 MB", "Webster's 1913: get, 7 MB"]);
    r.press("WordNet");
    assert_eq!(r.texts()[1], "WordNet: getting");
    r.press("Wiktionary");
    assert_eq!(r.said(), "Wait for WordNet");
    // How far it's got, from the file that's coming.
    fs::create_dir_all(d.join("opkg-x1")).unwrap();
    fs::write(d.join("opkg-x1/dictionary-wordnet_3.1-1_all.ipk"), vec![0; 4_500_000]).unwrap();
    assert_eq!((r.s.shop.so_far(Source::WordNet), r.s.shop.so_far(Source::Webster)), (Some(50), None));
    r.until(|s| s.getting.is_none());
    assert_eq!(r.said(), "WordNet is ready");
    assert_eq!(r.texts()[1], "WordNet: on");
    assert_eq!(asked(&d), "install dictionary-wordnet\nupdate\ninstall dictionary-wordnet\n", "it asked for a new list");
    r.press("Webster");
    r.until(|s| s.getting.is_none());
    assert_eq!(r.said(), "Package manager is busy. Try again soon.");
    r.dismiss();
    // From a drive, with no store.
    fs::write(d.join("usb/dictionary-wiktionary_2022.11-2_all.ipk"), "").unwrap();
    r.press("Wiktionary");
    r.until(|s| s.getting.is_none());
    assert_eq!(r.said(), "Wiktionary is ready");
    assert!(asked(&d).ends_with("usb/dictionary-wiktionary_2022.11-2_all.ipk\n"));
    r.exit();
    r.press("Look up");
    r.type_in("dog");
    assert!(r.f.cells.starts_with("dog, Wiktionary"), "{}", r.f.cells);
    r.exit();
    r.press("Settings");
    assert_eq!(r.texts()[0], "Dictionaries, 2");
    r.press("Dictionaries");
    r.menu("Wiktionary", "Remove");
    r.answer(1);
    r.until(|s| s.getting.is_none());
    assert_eq!((r.said(), r.texts()[0]), ("Wiktionary removed", "Wiktionary: get, 20 MB"));
    // Off, with nothing else on.
    r.press("WordNet");
    r.exit();
    r.exit();
    r.press("Look up");
    assert!(r.said() == "Turn one on first" && r.texts()[1] == "WordNet: off", "{}", r.said());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn settings_change_what_shows() {
    let f = kept("settings");
    let mut r = rig(&f);
    let lines = |r: &mut Rig<Dict>| { r.press("Look up"); r.type_in("run"); let mut v = vec![]; for _ in 0..2000 { let c = r.f.cells.trim().to_string(); if v.last() == Some(&c) { break } v.push(c); go(r, Command::Next) } v };
    let all = lines(&mut r);
    r.exit();
    assert!(all.iter().any(|l| l.starts_with("Example: ")) && all.iter().any(|l| l.starts_with("Same: ")));
    r.press("Settings");
    r.press("Examples");
    r.press("Similar");
    r.press("Keep recent");
    r.press("Meanings");
    r.answer(2);
    assert_eq!(r.texts()[2..5], ["  Wiktionary: yes", "  WordNet: yes", "  Webster's 1913: yes"]);
    assert_eq!([&r.texts()[1..2], &r.texts()[5..9]].concat(), ["Meanings: first 3", "Examples: no", "Similar words: no", "Look up first: no", "Keep recent words: no"]);
    r.press("Clear recent");
    r.answer(1);
    assert!(r.s.recent.is_empty() && !r.texts().iter().any(|t| t.starts_with("Clear")));
    r.press("Look up first");
    let mut r = rig(&f);
    // Straight to looking up.
    r.type_in("run");
    let mut v = vec![];
    for _ in 0..50 { let c = r.f.cells.trim().to_string(); if v.last() == Some(&c) { break } v.push(c); go(&mut r, Command::Next) }
    assert!(v.len() == 3 * 4 + 1 && v.last().unwrap().ends_with(" more: a") && !v.iter().any(|l| l.starts_with("Example: ")), "{v:?}");
    // The rest, from where it said there was more.
    r.key(Input::Text('a'));
    assert!(r.f.cells.starts_with("4. "), "{}", r.f.cells);
    assert!(r.s.recent.is_empty());
    std::fs::remove_dir_all(f.parent().unwrap()).unwrap();
}

#[test]
fn meanings_from_some() {
    let f = kept("some");
    let mut r = rig(&f);
    let lines = |r: &mut Rig<Dict>, w: &str| { r.press("Look up"); r.type_in(w); let mut v = vec![]; for _ in 0..2000 { let c = r.f.text.trim().to_string() + r.f.cells.trim(); if v.last() == Some(&c) { break } v.push(c); go(r, Command::Next) } v };
    r.press("Settings");
    r.press("Wiktionary");
    r.press("WordNet");
    assert_eq!(r.texts()[2..5], ["  Wiktionary: no", "  WordNet: no", "  Webster's 1913: yes"]);
    r.exit();
    // No Wiktionary, only similar words from WordNet, and all of Webster's.
    let v = lines(&mut r, "happy");
    assert!(v[0].starts_with("happy, WordNet") && v[1].starts_with("Same: ") && v[2].starts_with("Close: ") && v.iter().any(|l| l.starts_with("Webster's")) && !v[1..].iter().take_while(|l| !l.starts_with("Webster")).any(|l| l.starts_with("adjective")), "{v:?}");
    r.exit();
    // One that's only in Wiktionary isn't missing, and says so.
    r.press("Look up");
    r.type_in("yeet");
    assert_eq!(r.said(), "yeet is only in one with meanings off");
    r.dismiss();
    let r = rig(&f);
    assert_eq!(r.s.quiet, [Source::Wiktionary, Source::WordNet]);
    std::fs::remove_dir_all(f.parent().unwrap()).unwrap();
}
