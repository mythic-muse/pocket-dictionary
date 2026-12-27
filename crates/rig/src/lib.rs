//! A stand-in for the display, so tests can work an app's real screens.
use bread_app::*;
use bread_ui::{Native, Notice, Positions, Screen, Ui};
use std::{collections::HashMap, time::Duration};

#[derive(Default)]
pub struct Fake {
    /// Set to have contracted braille, and count translations: how many, and of how many characters.
    pub contracted: Option<std::rc::Rc<std::cell::Cell<(usize, usize)>>>,
    pub rows: HashMap<u32, Vec<(u32, String)>>,
    /// Open screens, the first being 0, and what each is.
    pub stack: Vec<(u32, &'static str)>,
    pub at: HashMap<u32, usize>,
    pub line: String,
    pub said: Vec<String>,
    /// What a drawn line says, without the dots added under it.
    pub text: String,
    pub options: Vec<String>,
    pub picked: Picked,
    pub home: usize,
    /// Said aloud: queued pieces, and how far the voice is into the first.
    pub queue: Vec<(u32, String)>,
    pub offset: usize,
    pub heard: Vec<String>,
    pub mute: bool,
    /// What a drawn screen shows, and its cursor.
    pub cells: String,
    pub cursor: Option<usize>,
    pub space: bool,
    /// The document editor: its text, selection, whether it's changed, and the keys taken from it.
    pub doc: Vec<char>,
    pub doc_sel: std::ops::Range<usize>,
    pub doc_changed: bool,
    pub doc_keys: Vec<u32>,
    /// How many of the next calls find it busy.
    pub busy: std::cell::Cell<u32>,
    /// The file the file manager opens the app with next.
    pub content: std::cell::RefCell<Option<String>>,
    /// Whether another app is in front.
    pub away: bool,
}
/// One cell for each character.
struct Cells(Vec<u8>, usize);
impl Positions for Cells {
    fn cells(&self) -> &[u8] { &self.0 }
    fn len(&self) -> usize { self.0.len() }
    fn cursor_cell(&self) -> usize { self.1 }
    fn revision(&self) -> u32 { 0 }
    fn cell_of(&mut self, i: usize) -> Result<usize> { Ok(i) }
    fn text_of(&mut self, c: usize) -> Result<TextAt> { Ok(TextAt { index: c, first: c, last: c }) }
}
/// Contracted braille the way the display really gives it: the cells, but only one position for each
/// translation, so finding what a cell stands for is a search that translates everything each time.
pub struct Contracted { t: Vec<char>, cells: Vec<u8>, map: Vec<usize>, known: Vec<bool>, n: std::rc::Rc<std::cell::Cell<(usize, usize)>> }
impl Contracted {
    pub fn new(t: &str, n: std::rc::Rc<std::cell::Cell<(usize, usize)>>) -> Contracted {
        let t: Vec<char> = t.chars().collect();
        let (mut cells, mut map, mut i) = (vec![], vec![], 0);
        while i < t.len() {
            let rest: String = t[i..t.len().min(i + 4)].iter().collect::<String>().to_lowercase();
            let (k, c): (usize, &[u8]) = if t[i].is_whitespace() { (1, &[0]) } else if let Some(x) = [("and", 47u8), ("the", 46), ("ing", 44), ("er", 59), ("ou", 51), ("th", 57)].iter().find(|x| rest.starts_with(x.0)) { (x.0.len(), std::slice::from_ref(&x.1)) } else { (1, &[]) };
            let at = cells.len();
            if t[i].is_uppercase() { cells.push(32) }
            if c.is_empty() { cells.push((t[i].to_lowercase().next().unwrap() as u32 as u8).max(1)) } else { cells.extend(c) }
            map.extend(std::iter::repeat_n(at, k));
            i += k;
        }
        map.push(cells.len());
        let mut known = vec![false; map.len()];
        known[0] = true;
        *known.last_mut().unwrap() = true;
        n.set((n.get().0 + 1, n.get().1 + t.len()));
        Contracted { t, cells, map, known, n }
    }
    fn lower(&mut self, cell: usize) -> usize {
        let (mut low, mut high) = (0, self.t.len());
        for j in 0..self.map.len() { if self.known[j] { if self.map[j] < cell { low = low.max(j + 1) } else { high = high.min(j) } } }
        while low < high { let m = low + (high - low) / 2; if self.cell_of(m).unwrap() >= cell { high = m } else { low = m + 1 } }
        low
    }
}
impl Positions for Contracted {
    fn cells(&self) -> &[u8] { &self.cells }
    fn len(&self) -> usize { self.t.len() }
    fn cursor_cell(&self) -> usize { 0 }
    fn revision(&self) -> u32 { 0 }
    fn cell_of(&mut self, i: usize) -> Result<usize> {
        if !std::mem::replace(&mut self.known[i], true) { self.n.set((self.n.get().0 + 1, self.n.get().1 + self.t.len())) }
        Ok(self.map[i])
    }
    fn text_of(&mut self, c: usize) -> Result<TextAt> {
        let index = self.lower(c);
        if c >= self.cells.len() { return Ok(TextAt { index, first: index, last: self.t.len() }) }
        let last = self.lower(c + 1) - 1;
        let start = self.cell_of(last)?;
        Ok(TextAt { index, first: self.lower(start), last })
    }
}
fn label(t: &Text) -> String {
    match t {
        Text::Str(s) => s.to_string(),
        Text::Id(c) => format!("{c:?}"),
    }
}
impl Fake {
    pub fn top(&self) -> u32 {
        self.stack.last().map_or(0, |x| x.0)
    }
    fn open(&mut self, s: ScreenId, k: &'static str) -> Result<()> {
        self.stack.push((s.0, k));
        Ok(())
    }
}
impl Fake {
    fn free(&self) -> Result<()> {
        if self.busy.get() > 0 {
            self.busy.set(self.busy.get() - 1);
            return Err(bread_app::Error("document busy".into()));
        }
        Ok(())
    }
}
impl Native for Fake {
    fn doc(&mut self, s: ScreenId, _: DocFlags) -> Result<()> { (self.doc, self.doc_sel, self.doc_changed) = (vec![], 0..0, false); self.busy.set(1); self.open(s, "doc") }
    fn doc_text(&self, _: ScreenId) -> Result<String> { self.free()?; Ok(self.doc.iter().collect()) }
    fn doc_state(&self, _: ScreenId) -> Result<DocState> { self.free()?; Ok(DocState { length: self.doc.len(), cursor: self.doc_sel.end, selection: self.doc_sel.clone(), display: 0..0, changed: self.doc_changed, read_only: false, crlf: false }) }
    fn doc_set_text(&mut self, _: ScreenId, t: &str, c: usize) -> Result<()> { self.free()?; self.doc = t.chars().collect(); assert!(c <= self.doc.len()); self.doc_sel = c..c; self.doc_changed = false; Ok(()) }
    fn doc_set_cursor(&mut self, _: ScreenId, c: usize) -> Result<()> { self.free()?; assert!(c <= self.doc.len()); self.doc_sel = c..c; Ok(()) }
    fn doc_select(&mut self, _: ScreenId, r: std::ops::Range<usize>) -> Result<()> { self.free()?; assert!(r.start <= r.end && r.end <= self.doc.len()); self.doc_sel = r; Ok(()) }
    fn doc_replace(&mut self, _: ScreenId, t: &str) -> Result<()> { self.free()?; let r = self.doc_sel.clone(); if r.is_empty() { return Ok(()) } /* as 2.6 does */ let n = r.start; self.doc.splice(r, t.chars()); self.doc_sel = n..n; self.doc_changed = true; Ok(()) }
    fn doc_set_changed(&mut self, _: ScreenId, c: bool) -> Result<()> { self.free()?; self.doc_changed = c; Ok(()) }
    fn doc_command(&mut self, _: ScreenId, _: DocCommand) -> Result<()> { self.free() }
    fn width(&self) -> usize { 20 }
    fn rows(&mut self, s: ScreenId, r: &[Row]) -> Result<()> {
        self.rows.insert(s.0, r.iter().map(|r| (r.id, label(&r.label))).collect());
        self.at.insert(s.0, 0);
        Ok(())
    }
    fn label(&mut self, s: ScreenId, i: usize, t: &str) -> Result<()> { self.rows.get_mut(&s.0).unwrap()[i].1 = t.into(); Ok(()) }
    fn insert_row(&mut self, s: ScreenId, i: usize, id: u32, l: &str) -> Result<()> { self.rows.entry(s.0).or_default().insert(i, (id, l.into())); Ok(()) }
    fn remove_row(&mut self, s: ScreenId, i: usize) -> Result<()> { self.rows.get_mut(&s.0).unwrap().remove(i); Ok(()) }
    fn move_row(&mut self, s: ScreenId, a: usize, b: usize) -> Result<()> { let v = self.rows.get_mut(&s.0).unwrap(); let r = v.remove(a); v.insert(b, r); Ok(()) }
    fn cursor(&mut self, s: ScreenId, i: usize) -> Result<()> { self.at.insert(s.0, i); Ok(()) }
    fn can_back(&mut self, _: ScreenId, _: bool) -> Result<()> { Ok(()) }
    fn add_toggle(&mut self, _: ScreenId, _: u32, _: &str, _: bool) -> Result<()> { unreachable!() }
    fn set_toggle(&mut self, _: ScreenId, _: u32, _: bool) -> Result<()> { unreachable!() }
    fn toggle(&self, _: ScreenId, _: u32) -> Result<bool> { unreachable!() }
    fn add_text(&mut self, _: ScreenId, _: u32, _: &str, _: &str, _: TextFlags) -> Result<()> { unreachable!() }
    fn set_text(&mut self, _: ScreenId, _: u32, _: &str) -> Result<()> { unreachable!() }
    fn text(&self, _: ScreenId, _: u32) -> Result<String> { unreachable!() }
    fn add_choice(&mut self, _: ScreenId, _: u32, _: &str, _: &[&str], _: usize) -> Result<()> { unreachable!() }
    fn set_choice(&mut self, _: ScreenId, _: u32, _: usize) -> Result<()> { unreachable!() }
    fn choice(&self, _: ScreenId, _: u32) -> Result<usize> { unreachable!() }
    fn add_status(&mut self, _: ScreenId, _: u32, _: &str) -> Result<()> { unreachable!() }
    fn set_status(&mut self, _: ScreenId, _: u32, _: &str, _: bool) -> Result<()> { unreachable!() }
    fn add_progress(&mut self, _: ScreenId, _: u32, _: &str, _: bool) -> Result<()> { unreachable!() }
    fn update_progress(&mut self, _: ScreenId, _: u32, _: u32, _: u32, _: Option<&str>) -> Result<()> { unreachable!() }
    fn push(&mut self, s: ScreenId) -> Result<()> { self.open(s, "list") }
    fn push_surface(&mut self, s: ScreenId, _: SurfaceFlags) -> Result<()> { self.open(s, "drawn") }
    fn pop(&mut self, s: ScreenId) -> Result<()> {
        let i = self.stack.iter().position(|x| x.0 == s.0).expect("closed a screen that isn't open");
        self.stack.truncate(i);
        Ok(())
    }
    fn present(&mut self, f: &Frame) -> Result<Presented> {
        self.text = f.text.to_string();
        self.cells = match f.dots { Some(d) => { assert_eq!(d.len(), 20); d.iter().map(|b| if *b == 0 { ' ' } else { *b as char }).collect() } None => f.text.chars().skip(f.pan).take(20).collect() };
        self.cursor = f.cursor;
        Ok(Presented { shown: true, extent: 20, occupied: 20 })
    }
    fn read_aloud(&mut self, n: u32, t: &str) -> Result<bool> {
        if self.mute { return Err(bread_app::Error("reading aloud unavailable".into())); }
        assert!(!t.is_empty() && t.len() < 4000);
        if self.queue.len() >= 3 { return Ok(false); }
        self.queue.push((n, t.into()));
        Ok(true)
    }
    fn read_position(&mut self) -> Result<Reading> {
        Ok(self.queue.first().map_or(Reading::Idle, |q| Reading::Reading { piece: q.0, offset: self.offset as u32 }))
    }
    fn read_stop(&mut self) -> Result<bool> { self.queue.clear(); self.offset = 0; Ok(true) }
    fn ask(&mut self, s: ScreenId, q: &str) -> Result<()> { self.said.push(q.into()); self.open(s, "ask") }
    fn ask_choice(&mut self, s: ScreenId, o: &[&str], _: usize) -> Result<()> { self.options = o.iter().map(|x| x.to_string()).collect(); self.open(s, "menu") }
    fn value(&mut self, s: ScreenId, _: &str, now: &str) -> Result<()> { self.line = now.into(); self.open(s, "line") }
    fn value_text(&self, _: ScreenId) -> Result<String> { Ok(self.line.clone()) }
    fn editor(&mut self, s: ScreenId, _: &str, now: &str) -> Result<()> { self.line = now.into(); self.open(s, "editor") }
    fn editor_text(&self, _: ScreenId) -> Result<String> { Ok(self.line.clone()) }
    fn form(&mut self, _: ScreenId, _: &str) -> Result<()> { unreachable!() }
    fn document(&mut self, s: ScreenId, t: &str) -> Result<()> { self.said.push(t.into()); self.open(s, "document") }
    fn pick_file(&mut self, s: ScreenId, _: &Pick) -> Result<()> { self.open(s, "file") }
    fn picked(&self, _: ScreenId) -> Result<Picked> { Ok(self.picked.clone()) }
    fn file_change(&self, _: ScreenId) -> Result<Option<FileChange>> { Ok(None) }
    fn message(&mut self, s: ScreenId, t: &str, _: Option<Duration>) -> Result<()> { self.said.push(t.into()); self.open(s, "message") }
    fn wait(&mut self, s: ScreenId, t: &str, _: WaitFlags) -> Result<()> { self.said.push(t.into()); self.open(s, "wait") }
    fn set_wait(&mut self, _: ScreenId, _: &str) -> Result<()> { unreachable!() }
    fn progress(&mut self, _: ScreenId, _: u32, _: u32) -> Result<()> { unreachable!() }
    fn speak(&mut self, _: &str) -> Result<bool> { Ok(true) }
    fn speak_after(&mut self, _: &str) -> Result<bool> { Ok(true) }
    fn feedback(&mut self, _: i32) -> Result<bool> { Ok(true) }
    fn system(&mut self, _: SystemKind, _: &Notice) -> Result<u32> { unreachable!() }
    fn system_close(&mut self, _: u32) -> Result<()> { unreachable!() }
    fn backtranslate(&mut self, _: u8) -> String { String::new() }
    fn keys(&mut self, _: ScreenId, k: &[u32], _: bool) -> Result<()> { if self.stack.last().is_some_and(|x| x.1 == "doc") { self.doc_keys = k.to_vec() } Ok(()) }
    fn toast(&mut self, n: &Notice) -> Result<()> { self.said.push(n.text.clone()); Ok(()) }
    fn focus(&mut self, _: i32) -> Result<bool> { Ok(true) }
    fn foreground(&self) -> bool { !self.away }
    fn opened_with(&self) -> Option<String> { self.content.take() }
    fn home(&mut self) -> Result<()> { self.home += 1; Ok(()) }
    fn translate(&mut self, id: &str) -> String { id.into() }
    fn surface(&mut self, _: u64, _: SurfaceFlags) -> Result<()> { unreachable!() }
    fn frame_serial(&self) -> u64 { 0 }
    fn input_frame(&self) -> u64 { 0 }
    fn translation_revision(&mut self) -> Result<u32> { Ok(0) }
    fn lost(&mut self) -> u64 { 0 }
    fn braille(&mut self, t: &str, _: bool, c: usize) -> Result<Box<dyn Positions>> {
        if let Some(n) = &self.contracted { return Ok(Box::new(Contracted::new(t, n.clone()))) }
        Ok(Box::new(Cells(t.chars().map(|c| if c == ' ' { 0 } else if ('\u{2800}'..='\u{28ff}').contains(&c) { (c as u32 - 0x2800) as u8 } else { (c as u32 as u8).max(1) }).collect(), c)))
    }
    fn backtranslate_cells(&self, _: &[u8], _: bool) -> Result<String> { unreachable!() }
    fn input_command(&mut self, _: &str) -> Result<Option<String>> { Ok(self.space.then(|| "BrailleSpace".into())) }
}


pub struct Rig<A> { pub f: Fake, pub ui: Ui<A>, pub s: A, late: Vec<(Duration, bread_ui::Timer<A>)> }
impl<A: 'static> Rig<A> {
    pub fn new(mut s: A, base: impl Screen<A> + 'static) -> Rig<A> {
        let mut f = Fake::default();
        let mut ui = Ui::new();
        ui.start(&mut f, &mut s, base).unwrap();
        Rig { f, ui, s, late: vec![] }
    }
    pub fn ev(&mut self, e: Event) { self.ui.event(&mut self.f, &mut self.s, e).unwrap(); }
    pub fn kind(&self) -> &'static str { self.f.stack.last().map_or("list", |x| x.1) }
    pub fn list(&self) -> &Vec<(u32, String)> { &self.f.rows[&self.f.top()] }
    pub fn texts(&self) -> Vec<&str> { self.list().iter().map(|x| x.1.as_str()).collect() }
    pub fn here(&self) -> &str { &self.list()[self.f.at[&self.f.top()]].1 }
    pub fn id(&self, t: &str) -> u32 {
        self.list().iter().find(|r| r.1.trim_start().starts_with(t)).unwrap_or_else(|| panic!("no {t} in {:?}", self.list())).0
    }
    pub fn press(&mut self, t: &str) {
        let id = self.id(t);
        self.ev(Event::Activated { screen: ScreenId(self.f.top()), id });
    }
    pub fn press_at(&mut self, i: usize) {
        let id = self.list()[i % self.list().len()].0;
        self.ev(Event::Activated { screen: ScreenId(self.f.top()), id });
    }
    pub fn exit(&mut self) {
        if self.kind() == "drawn" { self.key(Input::Command(Command::Back)) } else { self.ev(Event::Back { screen: ScreenId(self.f.top()) }) }
    }
    pub fn answer(&mut self, value: i32) {
        let (s, _) = self.f.stack.pop().unwrap();
        self.ev(Event::Answered { screen: ScreenId(s), id: 0, value });
    }
    pub fn type_in(&mut self, t: &str) {
        assert_eq!(self.kind(), "line");
        self.f.line = t.into();
        self.answer(1);
    }
    pub fn dismiss(&mut self) {
        if matches!(self.kind(), "message" | "document") {
            let (s, _) = self.f.stack.pop().unwrap();
            self.ev(Event::Closed { screen: ScreenId(s), timed_out: false });
        }
    }
    pub fn on(&mut self, row: &str, code: u32) {
        let id = self.id(row);
        self.ev(Event::Key { screen: ScreenId(self.f.top()), id, code });
    }
    /// The menu key on a row, then an entry of the menu.
    pub fn menu(&mut self, row: &str, name: &str) {
        let id = self.id(row);
        // The display says which row it's on before the menu key.
        let i = self.list().iter().position(|r| r.0 == id);
        self.ev(Event::Focused { screen: ScreenId(self.f.top()), id, index: i });
        self.ev(Event::Menu { screen: ScreenId(self.f.top()), id, index: i });
        let i = self.f.options.iter().position(|o| o.starts_with(name)).unwrap_or_else(|| panic!("no {name} in {:?}", self.f.options));
        self.answer(i as i32);
    }
    pub fn key(&mut self, i: Input) { self.ui.input(&mut self.f, &mut self.s, i).unwrap(); }
    pub fn tick(&mut self) { for (_, t) in self.ui.take_timers() { self.ui.timer(&mut self.f, &mut self.s, t).unwrap(); } }
    /// Pans through all of what's open, in contracted braille. How many pans, translations and the
    /// most characters translated for one.
    pub fn pans(&mut self) -> (usize, usize, usize) {
        assert_eq!(self.kind(), "drawn");
        let n = std::rc::Rc::new(std::cell::Cell::new((0, 0)));
        self.f.contracted = Some(n.clone());
        let (mut pans, mut all, mut most) = (0, 0, 0);
        let mut still = 0;
        while still < 3 && pans < 5000 {
            let was = self.f.cells.clone();
            n.set((0, 0));
            self.key(Input::Command(Command::PanRight));
            let k = n.get();
            still = if self.f.cells == was { still + 1 } else { 0 };
            pans += 1;
            if std::env::var("SHOW").is_ok() && k.0 > 1 { println!("{pans} {k:?} {:?}", self.f.cells) }
            all += k.0 as usize;
            most = most.max(k.1 as usize);
        }
        self.f.contracted = None;
        (pans, all, most)
    }
    pub fn said(&self) -> &str { self.f.said.last().map_or("", |s| s) }
    /// Types in the document editor, one key at a time.
    pub fn write(&mut self, t: &str) {
        for c in t.chars() {
            assert_eq!(self.kind(), "doc");
            let r = self.f.doc_sel.clone();
            let n = r.start + 1;
            self.f.doc.splice(r, [c]);
            self.moved(n, true);
        }
    }
    /// The same, too fast for the app to see each key. ^ is Backspace.
    pub fn burst(&mut self, t: &str) {
        for c in t.chars() {
            let r = self.f.doc_sel.clone();
            let r = if c == '^' && r.is_empty() { r.start.saturating_sub(1)..r.start } else { r };
            let n = r.start + (c != '^') as usize;
            self.f.doc.splice(r, (c != '^').then_some(c));
            self.f.doc_sel = n..n;
        }
        let n = self.f.doc_sel.start;
        self.moved(n, true);
    }
    pub fn rub(&mut self) {
        let r = self.f.doc_sel.clone();
        let r = if r.is_empty() { r.start.saturating_sub(1)..r.start } else { r };
        self.f.doc.drain(r.clone());
        self.moved(r.start, true);
    }
    pub fn moved(&mut self, to: usize, changed: bool) {
        self.f.doc_sel = to..to;
        self.f.doc_changed |= changed;
        let screen = ScreenId(self.f.top());
        self.ev(Event::Cursor { screen, position: to });
        for _ in 0..3 { self.quick(); }
    }
    /// Only what's waiting on a busy editor, not timers like saving.
    fn quick(&mut self) {
        let (now, later): (Vec<_>, Vec<_>) = self.ui.take_timers().into_iter().partition(|t| t.0 < Duration::from_millis(50));
        self.late.extend(later);
        for (_, t) in now { self.ui.timer(&mut self.f, &mut self.s, t).unwrap(); }
    }
    /// Every timer that's set, long ones too.
    pub fn later(&mut self) {
        self.quick();
        for (_, t) in std::mem::take(&mut self.late) { self.ui.timer(&mut self.f, &mut self.s, t).unwrap(); }
    }
    /// The document with | at the cursor, or around the selection.
    pub fn doc(&self) -> String {
        let mut c = self.f.doc.clone();
        let r = self.f.doc_sel.clone();
        c.insert(r.end, '|');
        if !r.is_empty() { c.insert(r.start, '|') }
        c.into_iter().collect()
    }
    /// A key the app takes from the document editor.
    pub fn chord(&mut self, k: bread_ui::Key) {
        assert!(self.f.doc_keys.contains(&k.code()), "the display keeps {k}");
        let screen = ScreenId(self.f.top());
        self.ev(Event::Key { screen, id: 0, code: k.code() });
        for _ in 0..3 { self.quick(); }
    }
    /// The menu key in the document editor, then an entry.
    pub fn doc_menu(&mut self, name: &str) {
        let screen = ScreenId(self.f.top());
        self.ev(Event::Menu { screen, id: 0, index: Some(0) });
        let i = self.f.options.iter().position(|o| o.starts_with(name)).unwrap_or_else(|| panic!("no {name} in {:?}", self.f.options));
        self.answer(i as i32);
        for _ in 0..3 { self.quick(); }
    }
    /// Lets things go on in the background until they're done.
    pub fn until(&mut self, done: impl Fn(&A) -> bool) {
        for _ in 0..2000 {
            self.settle_soon();
            if done(&self.s) { return }
            std::thread::sleep(Duration::from_millis(2));
            self.ui.receive(&mut self.f, &mut self.s).unwrap();
        }
        panic!("never done: {}", self.said());
    }
    /// Lets work on other threads finish.
    pub fn work(&mut self) {
        for _ in 0..2000 {
            if self.kind() != "wait" { return }
            std::thread::sleep(Duration::from_millis(5));
            self.ui.receive(&mut self.f, &mut self.s).unwrap();
            self.settle_soon();
        }
        panic!("still working: {}", self.said());
    }
    /// Timers of a second or less.
    pub fn settle_soon(&mut self) {
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.late).into_iter().chain(self.ui.take_timers()).partition(|t| t.0 < Duration::from_secs(1));
        self.late = later;
        for (_, t) in now { self.ui.timer(&mut self.f, &mut self.s, t).unwrap(); }
    }
    /// Another app comes to the front, or this one does again.
    pub fn away(&mut self, away: bool) {
        self.f.away = away;
        self.key(Input::State);
    }
    /// The file manager opens a file with the app.
    pub fn open_with(&mut self, p: &std::path::Path) {
        self.away(true);
        *self.f.content.borrow_mut() = Some(p.to_string_lossy().into());
        self.away(false);
    }
    pub fn settle(&mut self) { for _ in 0..3 { self.quick(); } }
}
