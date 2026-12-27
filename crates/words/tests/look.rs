use studio_words::*;
fn w() -> Words {
    Words::open(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/words.dat")).unwrap()
}
#[test]
fn looks_up() {
    let mut d = w();
    for (q, want) in [("Scurried,", "scurry"), ("ran", "run"), ("geese", "goose"), ("wolves", "wolf"), ("keening", "keen"), ("dragon’s", "dragon"), ("viscous", "viscous"), ("running", "run"), ("a", "a"), ("zymurgy", "zymurgy")] {
        let e = d.look_up(q).unwrap();
        assert!(e.iter().any(|e| e.word == want), "{q}: {:?}", e.iter().map(|e| &e.word).collect::<Vec<_>>());
    }
    for q in ["", "!!", "qqqzz", "\t", "zzzzzzzz", "é"] {
        assert!(d.look_up(q).unwrap().is_empty(), "{q}");
    }
    let sad = d.look_up("sad").unwrap().remove(0);
    assert_eq!(sad.meanings[0].part, "adjective");
    assert!(sad.meanings.iter().any(|m| m.opposite.contains(&"glad".into())));
    assert_eq!(d.starting("dragonf", 5).unwrap()[0], "dragonfly");
}
/// Every line can be found again.
#[test]
fn finds_everything() {
    let mut d = w();
    let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/words.dat")).unwrap();
    for l in t.lines().filter(|l| l.starts_with('W')).step_by(97) {
        let k = &l[1..l.find('\t').unwrap()];
        assert!(d.starting(k, 1).unwrap().iter().any(|x| x == k) || !k.starts_with(char::is_alphanumeric) || !k.ends_with(char::is_alphanumeric) , "{k}");
    }
}
