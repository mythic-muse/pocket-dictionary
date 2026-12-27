//! A dictionary and thesaurus that works with no internet: Wiktionary, WordNet, and the 1913
//! Webster's, whichever of them are wanted.
pub mod find;
pub mod get;
use bread_app::{Command, Input};
use bread_ui::{Ctx, Feedback, Item, Key, ListScreen, Reader, Screen, Surface, View};
use kit::page::{self, Page};
use get::Shop;
use std::{path::{Path, PathBuf}, rc::Rc, time::Duration};
use studio_words::{Entry, Words};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Wiktionary,
    WordNet,
    Webster,
}
pub const SOURCES: [Source; 3] = [Source::Wiktionary, Source::WordNet, Source::Webster];
impl Source {
    pub fn name(self) -> &'static str {
        match self { Source::Wiktionary => "Wiktionary", Source::WordNet => "WordNet", Source::Webster => "Webster's 1913" }
    }
    pub fn package(self) -> &'static str {
        match self { Source::Wiktionary => "dictionary-wiktionary", Source::WordNet => "dictionary-wordnet", Source::Webster => "dictionary-webster" }
    }
    /// The download, in megabytes.
    pub fn size(self) -> u64 { match self { Source::Wiktionary => 20, Source::WordNet => 9, Source::Webster => 7 } }
    fn about(self) -> &'static str {
        match self {
            Source::Wiktionary => "Wiktionary\n\nThe most words, including slang and more modern ones. 450,000 words. By volunteers at wiktionary.org, CC BY-SA 3.0.",
            Source::WordNet => "WordNet\n\nShort, clear meanings, plus similar words and opposites. 147,000 words. By Princeton University.",
            Source::Webster => "Webster's 1913\n\nLonger, old-fashioned meanings with quotes from books. 98,000 words. In the public domain.",
        }
    }
    fn read(t: &str) -> Option<Source> {
        SOURCES.into_iter().find(|s| s.name() == t)
    }
}

pub struct Dict {
    books: Vec<(Source, Words)>,
    /// Which source comes first, and the ones turned off.
    pub order: Vec<Source>,
    pub off: Vec<Source>,
    /// Pages opened so far, and which one's menu last asked for its next source, counted.
    pages: u32,
    jump: (u32, u32),
    /// A page's whole text, once it's asked for.
    full: Option<(u32, Rc<Filled>)>,
    /// Where all the dictionaries' folders are.
    data: PathBuf,
    pub shop: Shop,
    /// One on its way or being removed, and how much has come.
    pub getting: Option<(Source, bool, Option<u64>)>,
    /// Ones whose meanings don't show. Their similar words still can.
    pub quiet: Vec<Source>,
    pub examples: bool,
    pub similar: bool,
    /// The most meanings to show from each dictionary at first. 0 is all of them.
    pub most: usize,
    pub start: bool,
    pub remember: bool,
    file: PathBuf,
    pub recent: Vec<String>,
    pub saved: Vec<String>,
}
type Ui<'a> = Ctx<Dict>;

const RECENT: usize = 50;
const MOST: usize = 300;
/// The Mantis's Ctrl key with a Linux key code.
const CTRL: u32 = 0x8000;

impl Dict {
    /// `data` has a folder for each dictionary, named as its package. `file` is where recent and
    /// saved words are kept.
    pub fn open(data: &Path, file: &Path) -> Dict {
        let j = kit::read_json(file);
        let read = |k: &str| kit::strings(&j[k]).iter().filter_map(|t| Source::read(t)).collect::<Vec<_>>();
        let mut order = read("order");
        order.extend(SOURCES.into_iter().filter(|s| !order.contains(s)).collect::<Vec<_>>());
        let yes = |k: &str, d: bool| j[k].as_bool().unwrap_or(d);
        let mut d = Dict {
            books: vec![], order, off: read("off"), pages: 0, jump: (0, 0), full: None, data: data.into(), shop: Shop::default(), getting: None,
            quiet: read("no meanings"), examples: yes("examples", true), similar: yes("similar", true), most: j["most"].as_u64().unwrap_or(0) as usize, start: yes("start", false), remember: yes("remember", true),
            file: file.into(), recent: kit::strings(&j["recent"]), saved: kit::strings(&j["saved"]),
        };
        d.fetch();
        d
    }
    /// Finds which dictionaries are here.
    pub fn fetch(&mut self) {
        self.books = SOURCES.into_iter().filter_map(|s| Some((s, Words::open(self.data.join(s.package()).join("words.dat")).ok()?))).collect();
    }
    pub fn has(&self, s: Source) -> bool { self.books.iter().any(|b| b.0 == s) }
    fn on(&self) -> Vec<Source> { self.order.iter().copied().filter(|s| self.has(*s) && !self.off.contains(s)).collect() }
    fn lists(&self) -> Vec<PathBuf> { self.on().into_iter().map(|s| self.data.join(s.package()).join("list.txt")).collect() }
    fn keep(&self, ui: &mut Ui) {
        let j = serde_json::json!({"recent": self.recent, "saved": self.saved, "order": self.order.iter().map(|s| s.name()).collect::<Vec<_>>(), "off": self.off.iter().map(|s| s.name()).collect::<Vec<_>>(),
            "no meanings": self.quiet.iter().map(|s| s.name()).collect::<Vec<_>>(), "examples": self.examples, "similar": self.similar, "most": self.most, "start": self.start, "remember": self.remember});
        if kit::write_safely(&self.file, j.to_string().as_bytes()).is_err() {
            ui.toast("Not saved. Storage full?");
        }
    }
    fn look(&mut self, s: Source, w: &str) -> Vec<Entry> {
        self.books.iter_mut().find(|b| b.0 == s).and_then(|b| b.1.look_up(w).ok()).unwrap_or_default()
    }
    fn toggle(&mut self, ui: &mut Ui, w: &str) {
        if let Some(i) = self.saved.iter().position(|x| x == w) {
            self.saved.remove(i);
            ui.toast(format!("Removed {w}"));
        } else {
            self.saved.push(w.into());
            self.saved.sort_by_key(|x| x.to_lowercase());
            ui.toast(format!("Saved {w}"));
        }
        self.keep(ui);
    }
}

/// With no dictionary to look in, offers them instead.
fn ready(d: &mut Dict, ui: &mut Ui) -> bool {
    let any = !d.on().is_empty();
    if !any {
        sources(d, ui);
        ui.toast(if d.books.is_empty() { "Get a dictionary first" } else { "Turn one on first" });
    }
    any
}
fn ask(d: &mut Dict, ui: &mut Ui) {
    if !ready(d, ui) { return }
    ui.ask_line("Word", "", false, |d: &mut Dict, ui, t| {
        if let Some(t) = t.filter(|t| !t.trim().is_empty()) {
            open_word(d, ui, t.trim());
        }
    });
}

/// The keys every list has.
fn common(l: ListScreen<Dict>) -> ListScreen<Dict> {
    l.action_on(Key::enter('w'), "Look up, Enter+W", ask).hotkey(Key::from_code(CTRL | 32), ask)
}

/// Shows a word, or words spelled like it.
pub fn open_word(d: &mut Dict, ui: &mut Ui, w: &str) {
    if !ready(d, ui) { return }
    let Some(p) = WordPage::new(d, w) else {
        let h = Filled::new(d, w, 1).hidden;
        if !h.is_empty() { return ui.message(format!("{h} is only in one with meanings off"), None) }
        let near = find::near(&d.lists(), w, 20);
        if near.is_empty() {
            ui.message(format!("No {w}, or anything close"), None);
        } else {
            word_list(ui, format!("No {w}. Did you mean:"), near);
        }
        return;
    };
    if d.remember {
        d.recent.retain(|x| *x != p.word);
        d.recent.insert(0, p.word.clone());
        d.recent.truncate(RECENT);
        d.keep(ui);
    }
    ui.push(p);
}

/// Everything about a word, as one text. A routing key on any word opens that word.
pub struct WordPage {
    pub word: String,
    pub page: Page,
    /// The lines each source starts on.
    heads: Vec<usize>,
    /// Lines of words with commas between, where a routing key picks the whole phrase.
    lists: Vec<usize>,
    /// How many meanings aren't shown.
    left: usize,
    id: u32,
    seen: u32,
}
/// What there is to say about a word.
#[derive(Default)]
struct Filled { word: String, /** One that's there, but only in dictionaries whose meanings are off. */ hidden: String, heads: Vec<usize>, lists: Vec<usize>, lines: Vec<String>, left: usize }
impl Filled {
    fn new(d: &mut Dict, w: &str, most: usize) -> Filled {
        let mut p = Filled::default();
        let mut lines: Vec<String> = Vec::new();
        for s in d.on() {
            let mut v = d.look(s, w);
            if d.quiet.contains(&s) {
                if let Some(e) = v.first() { if p.hidden.is_empty() { p.hidden = e.word.clone() } }
                if !d.similar { continue }
                // Every meaning's similar words together, each once.
                let all = |f: fn(&studio_words::Meaning) -> &Vec<String>| { let mut l: Vec<String> = vec![]; for x in v.iter().flat_map(|e| &e.meanings).flat_map(f) { if !l.contains(x) { l.push(x.clone()) } } l };
                let l = [("Same", all(|m| &m.same)), ("Close", all(|m| &m.close)), ("Opposite", all(|m| &m.opposite))];
                if l.iter().all(|l| l.1.is_empty()) { continue }
                if p.word.is_empty() { p.word = v[0].word.clone() }
                p.heads.push(lines.len());
                lines.push(if lines.is_empty() { format!("{}, {}", p.word, s.name()) } else { s.name().into() });
                for (name, l) in l { if !l.is_empty() { p.lists.push(lines.len()); lines.push(format!("{name}: {}", l.join(", "))) } }
                continue;
            }
            let mut room = if most == 0 { usize::MAX } else { most };
            for e in &mut v {
                let n = e.meanings.len();
                e.meanings.truncate(room);
                room -= e.meanings.len();
                p.left += n - e.meanings.len();
            }
            v.retain(|e| !e.meanings.is_empty());
            let Some(first) = v.first() else { continue };
            if p.word.is_empty() {
                p.word = first.word.clone();
            }
            p.heads.push(lines.len());
            lines.push(if lines.is_empty() { format!("{}, {}", p.word, s.name()) } else { s.name().into() });
            for e in &v {
                let other = if e.word == p.word { String::new() } else { format!("{}, ", e.word) };
                let mut i = 0;
                while i < e.meanings.len() {
                    // Meanings of the same kind are numbered together, with the kind said once.
                    let part = &e.meanings[i].part;
                    let n = e.meanings[i..].iter().take_while(|m| m.part == *part).count();
                    for (k, m) in e.meanings[i..i + n].iter().enumerate() {
                        lines.push(match (n, k) { (1, _) => format!("{other}{part}: {}", m.text), (_, 0) => format!("{other}{part}: 1. {}", m.text), _ => format!("{}. {}", k + 1, m.text) });
                        if d.examples && !m.example.is_empty() {
                            lines.push(format!("Example: {}", m.example));
                        }
                        for (name, l) in [("Same", &m.same), ("Close", &m.close), ("Opposite", &m.opposite)] {
                            if d.similar && !l.is_empty() {
                                p.lists.push(lines.len());
                                lines.push(format!("{name}: {}", l.join(", ")));
                            }
                        }
                    }
                    i += n;
                }
            }
        }
        if p.left > 0 { lines.push(format!("{} more: a", p.left)) }
        p.lines = lines;
        p
    }
}
impl WordPage {
    pub fn new(d: &mut Dict, w: &str) -> Option<WordPage> {
        d.pages += 1;
        let f = Filled::new(d, w, d.most);
        (!f.heads.is_empty()).then(|| WordPage { word: f.word, page: Page::new(f.lines), heads: f.heads, lists: f.lists, left: f.left, id: d.pages, seen: d.jump.1 })
    }
    fn next_source(&mut self, r: &mut Reader) {
        let k = self.heads.iter().copied().find(|h| *h > self.page.line).unwrap_or(0);
        self.page.go(r, k, false);
    }
    fn menu(&self, d: &Dict, ui: &mut Ui) {
        let (a, b) = (self.word.clone(), self.word.clone());
        let mut v = vec!["Look up, w".to_string(), if d.saved.contains(&a) { "Remove from saved, s".into() } else { "Save, s".into() }];
        if self.heads.len() > 1 {
            v.push("Next source, n".into());
        }
        if self.left > 0 { v.push("All meanings, a".into()) }
        let (id, more) = (self.id, self.heads.len() > 1);
        let v = v.iter().map(|t| if t == "Save, s" && bread_ui::qwerty() { "Save, s or Ctrl+S".into() } else { bread_ui::named_item(t) }).collect();
        ui.choose(v, 0, move |d: &mut Dict, ui, k| match k {
            Some(0) => ask(d, ui),
            Some(1) => d.toggle(ui, &b),
            Some(2) if more => d.jump = (id, d.jump.1 + 1),
            Some(_) => d.full = Some((id, Rc::new(Filled::new(d, &b, 0)))),
            None => {}
        });
    }
}
impl Screen<Dict> for WordPage {
    fn view(&mut self, _: &Dict) -> View<Dict> {
        View::Surface(Surface { speech: Some(String::new()), flags: Page::flags(), ..Default::default() })
    }
    fn draw(&mut self, d: &Dict, r: &mut Reader) -> Option<Surface> {
        if let Some((_, f)) = d.full.as_ref().filter(|f| self.left > 0 && f.0 == self.id) {
            // Stays on the line it was on, which may be further down now.
            let was = self.page.lines.get(self.page.line).cloned().unwrap_or_default();
            // From "more", that's the first one that wasn't there.
            let k = if self.page.line + 1 == self.page.lines.len() { f.lines.iter().zip(&self.page.lines).position(|(a, b)| a != b).unwrap_or(0) } else { f.lines.iter().position(|l| *l == was).unwrap_or(0) };
            self.page = Page::new(f.lines.clone());
            self.page.jump(k);
            (self.heads, self.lists, self.left) = (f.heads.clone(), f.lists.clone(), 0);
        }
        if d.jump.0 == self.id && d.jump.1 != self.seen {
            self.seen = d.jump.1;
            self.next_source(r);
        }
        self.page.draw(r)
    }
    fn input(&mut self, d: &mut Dict, ui: &mut Ui, r: &mut Reader, i: Input) {
        if self.page.moved(r, &i) {
            return;
        }
        let letter = |c: char| Some(c.to_ascii_lowercase()).filter(|c| "wsnma".contains(*c));
        let key = match i {
            Input::Route(cell) => {
                let Some(ch) = self.page.hit(r, cell) else { return };
                if self.left > 0 && self.page.line + 1 == self.page.lines.len() { d.full = Some((self.id, Rc::new(Filled::new(d, &self.word, 0)))); return }
                let t = &self.page.lines[self.page.line];
                let w = if self.lists.contains(&self.page.line) { page::phrase_at(t, ch) } else { page::word_at(t, ch) };
                match w {
                    Some(w) => open_word(d, ui, &w),
                    None => ui.sound(Feedback::InvalidKey),
                }
                return;
            }
            Input::Command(Command::Select) => Some('m'),
            // Ctrl+S saves the word, and Ctrl+D has always looked one up.
            Input::Raw { value, .. } if bread_ui::ctrl_letter(value).is_some() => bread_ui::ctrl_letter(value).map(|c| if c == 'd' { 'w' } else { c }).filter(|c| "wsnm".contains(*c)),
            Input::Text(c) => letter(c),
            Input::Raw { value, .. } => {
                let k = Key::pressed(value);
                "wsn".chars().find(|c| k == Key::enter(*c)).or_else(|| [Key::space('h'), Key::space('m'), Key::enter('m')].contains(&k).then_some('m'))
                    .or(match value { v if v == CTRL | 32 => Some('w'), v if v == CTRL | 31 => Some('s'), _ => None })
            }
            _ => None,
        };
        match key {
            Some('w') => ask(d, ui),
            Some('s') => d.toggle(ui, &self.word),
            Some('n') => self.next_source(r),
            Some('a') => if self.left > 0 { d.full = Some((self.id, Rc::new(Filled::new(d, &self.word, 0)))) } else { ui.toast("That's all of them") },
            Some(_) => self.menu(d, ui),
            None => {}
        }
    }
}

fn word_list(ui: &mut Ui, title: String, words: Vec<String>) {
    ui.push(common(ListScreen::new("no words", move |_: &Dict| {
        let mut v = Vec::new();
        if !title.is_empty() {
            v.push(Item::new("title", title.clone()));
        }
        for w in &words {
            let x = w.clone();
            v.push(Item::new(format!("w{w}"), w.clone()).open(move |d, ui| open_word(d, ui, &x)));
        }
        v
    })));
}

fn ask_pattern(d: &mut Dict, ui: &mut Ui) {
    if !ready(d, ui) { return }
    ui.ask_line("? is one, * is any", "", false, |d: &mut Dict, ui, t| {
        let Some(t) = t.filter(|t| !t.trim().is_empty()) else { return };
        match find::pattern(&d.lists(), &t, MOST + 1) {
            v if v.is_empty() => ui.toast("No words fit"),
            mut v => {
                let n = if v.len() > MOST { format!("First {MOST}") } else { format!("{} word{}", v.len(), if v.len() == 1 { "" } else { "s" }) };
                v.truncate(MOST);
                word_list(ui, n, v);
            }
        }
    });
}

fn random(d: &mut Dict, ui: &mut Ui) {
    if !ready(d, ui) { return }
    let mut b = [0u8; 4];
    let _ = std::fs::File::open("/dev/urandom").and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b));
    let at = u32::from_le_bytes(b) as f64 / (u32::MAX as f64 + 1.0);
    if let Some(w) = d.lists().first().and_then(|l| find::random(l, at)) {
        open_word(d, ui, &w);
    }
}

/// Recent or saved words; each can be taken off.
fn kept(ui: &mut Ui, saved: bool) {
    ui.push(common(ListScreen::new(if saved { "no saved words" } else { "no recent words" }, move |d: &Dict| {
        let l = if saved { &d.saved } else { &d.recent };
        l.iter().map(|w| {
            let (x, y) = (w.clone(), w.clone());
            let drop = move |d: &mut Dict, ui: &mut Ui| {
                if saved { d.saved.retain(|z| *z != y) } else { d.recent.retain(|z| *z != y) }
                d.keep(ui);
            };
            Item::new(format!("k{w}"), w.clone()).open(move |d, ui| open_word(d, ui, &x))
                .action_on(Key::backspace('d'), "Remove, Backspace+D", drop.clone()).hotkey(Key::from_code(111), drop)
        }).collect()
    })));
}

/// Gets one, or removes it, without holding anything else up.
fn fetch(d: &mut Dict, ui: &mut Ui, s: Source, add: bool) {
    if let Some((g, ..)) = d.getting { return ui.toast(format!("Wait for {}", g.name())) }
    d.getting = Some((s, add, None));
    // Nothing can be reading it while it goes.
    if !add { d.books.retain(|b| b.0 != s) }
    let shop = d.shop.clone();
    ui.spawn(move || if add { shop.get(s) } else { shop.remove(s) }, move |d: &mut Dict, ui, r: Result<(), String>| {
        d.getting = None;
        d.fetch();
        if add { d.off.retain(|x| *x != s); d.keep(ui) }
        match r {
            Err(e) => ui.message(e, None),
            Ok(()) if d.has(s) != add => ui.message("That didn't work. Try the package manager.", None),
            Ok(()) => ui.toast(format!("{} {}", s.name(), if add { "is ready" } else { "removed" })),
        }
    });
    if add { count(ui) }
}
fn count(ui: &mut Ui) {
    ui.after(Duration::from_secs(3), |d: &mut Dict, ui| {
        let Some((s, true, _)) = d.getting else { return };
        d.getting = Some((s, true, d.shop.so_far(s)));
        count(ui);
    });
}

/// Which dictionaries to have, which to use, and which comes first.
fn sources(_: &mut Dict, ui: &mut Ui) {
    ui.push(common(ListScreen::new("nothing here", |d: &Dict| {
        d.order.iter().enumerate().map(|(i, s)| {
            let s = *s;
            let about = move |_: &mut Dict, ui: &mut Ui| ui.document(s.about());
            let is = match d.getting {
                Some((g, true, Some(n))) if g == s => format!("getting, {n}%"),
                Some((g, true, None)) if g == s => "getting".into(),
                Some((g, false, _)) if g == s => "removing".into(),
                _ if !d.has(s) => format!("get, {} MB", s.size()),
                _ => if d.off.contains(&s) { "off" } else { "on" }.into(),
            };
            let row = Item::new(s.name(), format!("{}: {is}", s.name())).open(move |d: &mut Dict, ui| {
                if d.getting.is_some_and(|g| g.0 == s) { return ui.toast(if d.getting.unwrap().1 { "Still coming" } else { "Still going" }) }
                if !d.has(s) { return fetch(d, ui, s, true) }
                if d.off.contains(&s) { d.off.retain(|x| *x != s) } else { d.off.push(s) }
                d.keep(ui);
            }).action("About", about);
            if !d.has(s) { return row }
            let shift = move |by: isize| move |d: &mut Dict, ui: &mut Ui| {
                let j = i as isize + by;
                if j >= 0 && (j as usize) < d.order.len() {
                    d.order.swap(i, j as usize);
                    d.keep(ui);
                }
            };
            let remove = move |_: &mut Dict, ui: &mut Ui| ui.confirm(format!("Remove {}?", s.name()), move |d: &mut Dict, ui, yes| if yes { fetch(d, ui, s, false) });
            row.action_on(Key::enter('u'), "Move up, Enter+U", shift(-1)).action_on(Key::enter('d'), "Move down, Enter+D", shift(1))
                .action_on(Key::backspace('d'), "Remove, Backspace+D", remove).hotkey(Key::from_code(111), remove)
        }).collect()
    })));
}

const HELP: &str = "Dictionary\n\nPan: read\nRouting key: look up that word. After Same, Close or Opposite, the whole phrase.\nExit: back to the last word\nw: look up\ns: save word\nn: next dictionary\na: all meanings\nEnter: menu\n\nChoose your dictionaries\nEnter: get it. Once you have it, turn it on or off.\nBackspace+D: remove\nTo change the order:\nEnter+U: up\nEnter+D: down\nThey come from the package store, or from a USB drive with the package on it.\n\nChoose where meanings come from\nIn settings, under Meanings, set each dictionary to yes or no. With no, you still get its similar words.\n\nFind by pattern\n?: any one letter\n*: any letters";

fn settings(_: &mut Dict, ui: &mut Ui) {
    ui.push(common(ListScreen::new("nothing here", |d: &Dict| {
        let yes = |b: bool| if b { "yes" } else { "no" };
        let flip = |key: &'static str, name: &str, now: bool, set: fn(&mut Dict)| Item::new(key, format!("{name}: {}", yes(now))).open(move |d: &mut Dict, ui| { set(d); d.keep(ui) });
        let mut v = vec![
            Item::new("sources", format!("Dictionaries, {}", d.books.len())).open(sources),
            Item::new("most", format!("Meanings: {}", if d.most == 0 { "all".into() } else { format!("first {}", d.most) })).open(|d: &mut Dict, ui| {
                const N: [usize; 5] = [0, 1, 3, 5, 10];
                let v = N.iter().map(|n| if *n == 0 { "All".into() } else { format!("First {n}") }).collect();
                ui.choose(v, N.iter().position(|n| *n == d.most).unwrap_or(0), |d: &mut Dict, ui, k| if let Some(k) = k { d.most = N[k]; d.keep(ui) });
            }),
            flip("examples", "Examples", d.examples, |d| d.examples = !d.examples),
            flip("similar", "Similar words", d.similar, |d| d.similar = !d.similar),
            flip("start", "Look up first", d.start, |d| d.start = !d.start),
            flip("remember", "Keep recent words", d.remember, |d| d.remember = !d.remember),
        ];
        let each = d.order.iter().copied().filter(|s| d.has(*s) && !d.off.contains(s)).map(|s| Item::new(format!("m{}", s.name()), format!("  {}: {}", s.name(), yes(!d.quiet.contains(&s)))).open(move |d: &mut Dict, ui| {
            if d.quiet.contains(&s) { d.quiet.retain(|x| *x != s) } else { d.quiet.push(s) }
            d.keep(ui);
        })).collect::<Vec<_>>();
        // Right under how many meanings to show.
        v.splice(2..2, each);
        if !d.recent.is_empty() {
            v.push(Item::new("clear", "Clear recent words").open(|_: &mut Dict, ui| ui.confirm("Clear recent words?", |d: &mut Dict, ui, yes| if yes { d.recent.clear(); d.keep(ui) })));
        }
        v.push(Item::new("help", "Help").open(|_, ui| ui.document(bread_ui::named(HELP))));
        v
    })));
}

pub fn home() -> ListScreen<Dict> {
    let mut first = true;
    common(ListScreen::new("nothing here", |d: &Dict| {
        // The first time there's nothing to look in.
        if d.books.is_empty() {
            return vec![Item::new("sources", "Get a dictionary").open(sources), Item::new("settings", "Settings and help").open(settings)];
        }
        vec![
            Item::new("look", "Look up a word").open(ask),
            Item::new("pattern", "Find by pattern").open(ask_pattern),
            Item::new("random", "Surprise me").open(random),
            Item::new("saved", format!("Saved words, {}", d.saved.len())).open(|_, ui| kept(ui, true)),
            Item::new("recent", format!("Recent words, {}", d.recent.len())).open(|_, ui| kept(ui, false)),
            Item::new("settings", "Settings and help").open(settings),
        ]
    }).on_top(move |d: &mut Dict, ui| if std::mem::take(&mut first) && d.start && !d.on().is_empty() { ask(d, ui) }))
}

/// Shows that everything works on this display, and how fast.
pub fn self_test(data: &Path) -> Result<String, String> {
    use std::time::Instant;
    let mut d = Dict::open(data, Path::new("/nonexistent"));
    let mut out = String::new();
    let mut time = |what: &str, t: Instant| out.push_str(&format!("{what} in {:.0} ms\n", t.elapsed().as_secs_f64() * 1000.0));
    if d.books.is_empty() { return Ok("no dictionaries yet".into()) }
    let t = Instant::now();
    for s in d.on() {
        if d.look(s, "scurried").is_empty() {
            return Err(format!("a word is missing from {}", s.name()));
        }
    }
    time(&format!("looked up a word in {} dictionaries", d.books.len()), t);
    let t = Instant::now();
    if find::pattern(&d.lists(), "dr?g*n", 9).is_empty() {
        return Err("patterns don't work".into());
    }
    time("searched by pattern", t);
    let t = Instant::now();
    if !find::near(&d.lists(), "definately", 20).contains(&"definitely".to_string()) {
        return Err("spelling help doesn't work".into());
    }
    time("fixed a spelling", t);
    Ok(out.trim_end().into())
}
