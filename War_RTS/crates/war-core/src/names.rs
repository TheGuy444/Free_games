//! Placeholder name generator for procedural worlds. A real-Earth scenario
//! (USA → states → cities) will replace generated names with data files.

use crate::rng::Rng;

const ONSET: &[&str] = &[
    "b", "br", "c", "d", "dr", "f", "g", "gr", "h", "k", "kr", "l", "m", "n", "p", "r", "s", "st",
    "t", "tr", "v", "w", "z", "sh", "th", "ch",
];
const VOWEL: &[&str] = &["a", "e", "i", "o", "u", "ae", "ia", "ou", "ei", "y"];
const CODA: &[&str] = &[
    "", "", "", "n", "r", "l", "s", "m", "th", "nd", "rk", "x", "st",
];

fn pick<'a>(r: &mut Rng, xs: &'a [&'a str]) -> &'a str {
    xs[r.below(xs.len() as u32) as usize]
}

pub fn word(r: &mut Rng, syllables: u32) -> String {
    let mut s = String::new();
    for i in 0..syllables {
        s.push_str(pick(r, ONSET));
        s.push_str(pick(r, VOWEL));
        if i + 1 == syllables {
            s.push_str(pick(r, CODA));
        }
    }
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => s,
    }
}

pub fn country(r: &mut Rng) -> String {
    const SUFFIX: &[&str] = &["ia", "land", "stan", "or", "ea", "mark", "aria", "en"];
    let n = r.range(1, 2);
    let mut w = word(r, n);
    w.push_str(pick(r, SUFFIX));
    w
}

pub fn region(r: &mut Rng) -> String {
    let n = r.range(2, 3);
    word(r, n)
}

pub fn city(r: &mut Rng) -> String {
    const SUFFIX: &[&str] = &[
        "", "", "", " City", "ville", "burg", "port", "ton", "grad", " Falls",
    ];
    let n = r.range(1, 3);
    let mut w = word(r, n);
    w.push_str(pick(r, SUFFIX));
    w
}
