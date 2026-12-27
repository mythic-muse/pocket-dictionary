//! Finding words by pattern or by a rough spelling, in one list kept on disk.
use std::{collections::HashSet, fs, path::PathBuf};

/// The words of every dictionary, a list for each. One that can't be read is skipped.
fn all(lists: &[PathBuf]) -> impl Iterator<Item = String> + '_ { lists.iter().filter_map(|l| fs::read_to_string(l).ok()) }

/// Whether a word fits a pattern: ? is any one letter, * is any letters or none.
pub fn fits(p: &[char], w: &[char]) -> bool {
    let (mut i, mut j, mut star, mut mark) = (0, 0, None, 0);
    while j < w.len() {
        if i < p.len() && (p[i] == '?' || p[i] == w[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some(i);
            mark = j;
            i += 1;
        } else if let Some(s) = star {
            i = s + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

/// In order, the first `most`.
pub fn pattern(lists: &[PathBuf], p: &str, most: usize) -> Vec<String> {
    let p: Vec<char> = p.trim().to_lowercase().chars().collect();
    let mut w = Vec::new();
    let mut v = Vec::new();
    for t in all(lists) {
        v.extend(t.lines().filter(|l| { w.clear(); w.extend(l.chars()); fits(&p, &w) }).take(most).map(String::from));
    }
    v.sort();
    v.dedup();
    v.truncate(most);
    v
}

/// How many letters to change, add, drop or swap to get from one to the other, up to `most`.
fn apart(a: &[u8], b: &[u8], most: usize) -> usize {
    if a.len().abs_diff(b.len()) > most {
        return most + 1;
    }
    let mut rows = [vec![0; b.len() + 1], (0..=b.len()).collect::<Vec<_>>(), vec![0; b.len() + 1]];
    for i in 1..=a.len() {
        rows[2][0] = i;
        let mut best = i;
        for j in 1..=b.len() {
            let mut c = (rows[1][j - 1] + (a[i - 1] != b[j - 1]) as usize).min(rows[1][j] + 1).min(rows[2][j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                c = c.min(rows[0][j - 2] + 1);
            }
            rows[2][j] = c;
            best = best.min(c);
        }
        if best > most {
            return most + 1;
        }
        rows.rotate_left(1);
    }
    rows[1][b.len()]
}

/// Which letters are in a word, a bit for each.
fn letters(w: &[u8]) -> u32 { w.iter().fold(0, |n, c| n | 1 << (c & 31)) }

/// Words spelled nearly like this one, the nearest first.
pub fn near(lists: &[PathBuf], w: &str, most: usize) -> Vec<String> {
    let w = w.trim().to_lowercase();
    let far = if w.len() < 5 { 1 } else { 2 };
    let mut v: Vec<(usize, bool, String)> = vec![];
    let ours = letters(w.as_bytes());
    let mut seen = HashSet::new();
    for t in all(lists) {
        // One change can lose one kind of letter and bring in another, so more than two for each and
        // it can't be near. That's quick to tell, and leaves few to go through properly.
        for l in t.lines().filter(|l| l.len().abs_diff(w.len()) <= far && (letters(l.as_bytes()) ^ ours).count_ones() as usize <= far * 2 && !l.contains(' ')) {
            let n = apart(w.as_bytes(), l.as_bytes(), far);
            if n <= far && seen.insert(l.to_string()) { v.push((n, l.bytes().next() != w.bytes().next(), l.into())) }
        }
    }
    v.sort();
    v.into_iter().take(most).map(|x| x.2).collect()
}

/// A word picked by a number from 0 up to 1, from one dictionary. Single words only, since phrases
/// make poor surprises.
pub fn random(list: &PathBuf, at: f64) -> Option<String> {
    let t = fs::read_to_string(list).ok()?;
    let start = ((t.len() as f64 * at) as usize).min(t.len());
    let start = (start..=t.len()).find(|i| t.is_char_boundary(*i)).unwrap_or(0);
    let good = |l: &&str| l.len() > 3 && l.chars().all(|c| c.is_ascii_lowercase());
    t[start..].lines().skip(1).find(good).or_else(|| t.lines().find(good)).map(String::from)
}
