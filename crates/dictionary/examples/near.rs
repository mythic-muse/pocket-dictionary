//! How long spelling help takes, and what it says.
use pocket_dictionary::find::near;
fn main() {
    let l: Vec<_> = ["wordnet", "webster", "wiktionary"].map(|n| format!("data/shelf/dictionary-{n}/list.txt").into()).into();
    for w in ["definately", "recieve", "teh", "goverment", "qqqqzzzz", "naïve", "accomodate", "x"] {
        let t = std::time::Instant::now();
        let v = near(&l, w, 20);
        eprintln!("{w}: {} ms", t.elapsed().as_millis());
        println!("{w}: {v:?}");
    }
}
