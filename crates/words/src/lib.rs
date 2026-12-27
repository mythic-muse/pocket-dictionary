//! Dictionary and thesaurus lookups from one file, read a little at a time to save memory.
//!
//! The file is two sorted tables. `F` lines map odd forms to their base word ("ran", "run").
//! `W` lines hold a word and its meanings:
//! word TAB (part ^ meaning ^ example ^ same,words ^ close,words ^ opposite,words) TAB ...
use std::{
    collections::HashSet,
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Meaning {
    /// noun, verb, adjective or adverb
    pub part: String,
    pub text: String,
    pub example: String,
    pub same: Vec<String>,
    pub close: Vec<String>,
    pub opposite: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub word: String,
    pub meanings: Vec<Meaning>,
}

pub struct Words {
    f: BufReader<File>,
    len: u64,
}

impl Words {
    pub fn open(p: impl AsRef<Path>) -> io::Result<Words> {
        let f = File::open(p)?;
        let len = f.metadata()?.len();
        Ok(Words { f: BufReader::with_capacity(4096, f), len })
    }

    /// The first line at or after byte `at`.
    fn line_from(&mut self, at: u64) -> io::Result<(u64, String)> {
        let mut start = at;
        self.f.seek(SeekFrom::Start(at.saturating_sub(1)))?;
        if at > 0 {
            let mut skip = Vec::new();
            start = at - 1 + self.f.read_until(b'\n', &mut skip)? as u64;
        }
        let mut l = Vec::new();
        self.f.by_ref().take(200_000).read_until(b'\n', &mut l)?;
        Ok((start, String::from_utf8_lossy(&l).trim_end().to_string()))
    }
    /// Position of the first line whose key is not below `key`.
    fn seek(&mut self, key: &str) -> io::Result<u64> {
        let (mut lo, mut hi) = (0, self.len);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let (_, l) = self.line_from(mid)?;
            if !l.is_empty() && l.split('\t').next().unwrap_or("") < key {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        Ok(lo)
    }
    fn find(&mut self, key: &str) -> io::Result<Option<String>> {
        let at = self.seek(key)?;
        let (_, l) = self.line_from(at)?;
        Ok(l.split_once('\t').filter(|x| x.0 == key).map(|x| x.1.to_string()))
    }
    fn exact(&mut self, w: &str) -> io::Result<Option<Entry>> {
        Ok(self.find(&format!("W{w}"))?.map(|l| Entry {
            word: w.to_string(),
            meanings: l
                .split('\t')
                .map(|m| {
                    let f: Vec<&str> = m.split('^').collect();
                    let g = |i: usize| f.get(i).copied().unwrap_or("").to_string();
                    let v = |i: usize| g(i).split(',').filter(|x| !x.is_empty()).map(String::from).collect();
                    Meaning { part: g(0), text: g(1), example: g(2), same: v(3), close: v(4), opposite: v(5) }
                })
                .collect(),
        }))
    }

    /// Looks up a word as written, then its base forms: "Scurried" finds "scurry".
    pub fn look_up(&mut self, word: &str) -> io::Result<Vec<Entry>> {
        let w = clean(word);
        if w.is_empty() {
            return Ok(vec![]);
        }
        let mut tries = vec![w.clone()];
        if let Some(b) = self.find(&format!("F{w}"))? {
            tries.extend(b.split(',').map(String::from));
        }
        tries.extend(bases(&w));
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for t in tries {
            if seen.insert(t.clone()) {
                out.extend(self.exact(&t)?);
            }
        }
        Ok(out)
    }

    /// Words that start with these letters, for finding a word you can partly spell.
    pub fn starting(&mut self, start: &str, most: usize) -> io::Result<Vec<String>> {
        let key = format!("W{}", clean(start));
        let mut at = self.seek(&key)?;
        let mut out = Vec::new();
        while out.len() < most {
            let (s, l) = self.line_from(at)?;
            let k = l.split('\t').next().unwrap_or("");
            if k.len() < 2 || !k.starts_with(&key) {
                break;
            }
            out.push(k[1..].to_string());
            at = s + l.len() as u64 + 1;
        }
        Ok(out)
    }
}

fn clean(w: &str) -> String {
    let w = w.trim().to_lowercase().replace(['’', '‘'], "'");
    let w = w.trim_matches(|c: char| !c.is_alphanumeric());
    w.strip_suffix("'s").unwrap_or(w).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Regular endings taken off.
fn bases(w: &str) -> Vec<String> {
    let mut v = Vec::new();
    for (end, new) in [
        ("ies", "y"), ("ied", "y"), ("ier", "y"), ("iest", "y"), ("ily", "y"), ("ves", "f"), ("ves", "fe"), ("ches", "ch"), ("shes", "sh"),
        ("sses", "ss"), ("xes", "x"), ("zes", "z"), ("s", ""), ("es", ""), ("es", "e"), ("ing", ""), ("ing", "e"),
        ("ed", ""), ("ed", "e"), ("er", ""), ("er", "e"), ("est", ""), ("est", "e"), ("ly", ""),
    ] {
        if let Some(b) = w.strip_suffix(end).filter(|b| b.len() > 1) {
            v.push(format!("{b}{new}"));
            let c: Vec<char> = b.chars().collect();
            // running, stopped: one of the doubled letters goes too.
            if new.is_empty() && c.len() > 2 && c[c.len() - 1] == c[c.len() - 2] && end != "s" {
                v.push(c[..c.len() - 1].iter().collect());
            }
        }
    }
    v
}
