fn main() {
    let mut d = studio_words::Words::open("data/words.dat").unwrap();
    for q in std::env::args().skip(1) {
        let t = std::time::Instant::now();
        for e in d.look_up(&q).unwrap() {
            println!("{}", e.word);
            for m in e.meanings.iter().take(4) {
                println!("  {} | {} | {} | same {:?} | close {:?} | opposite {:?}", m.part, m.text, m.example, m.same, m.close, m.opposite);
            }
        }
        eprintln!("{:?}", t.elapsed());
    }
}
