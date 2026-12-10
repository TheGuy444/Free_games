//! Map colours and a software render of the map (for PNG export and tests).
//! Not simulation code: nothing here affects the war.

use crate::ids::CountryId;
use crate::map::{Terrain, NO_SUB};
use crate::world::World;

pub const SEA: [u8; 3] = [22, 38, 60];

const PALETTE_A: [[u8; 3]; 12] = [
    [70, 120, 190],
    [60, 150, 140],
    [110, 150, 80],
    [90, 100, 170],
    [50, 140, 180],
    [130, 160, 110],
    [80, 130, 120],
    [120, 120, 190],
    [60, 110, 150],
    [100, 170, 150],
    [90, 140, 70],
    [140, 150, 200],
];
const PALETTE_B: [[u8; 3]; 12] = [
    [190, 80, 70],
    [200, 130, 60],
    [160, 90, 110],
    [180, 150, 80],
    [150, 70, 60],
    [210, 110, 90],
    [170, 110, 60],
    [190, 90, 130],
    [140, 100, 70],
    [200, 160, 110],
    [170, 60, 90],
    [160, 130, 100],
];

/// A stable colour per country: blues/greens for alliance A, reds/browns for B.
pub fn country_color(w: &World, c: CountryId) -> [u8; 3] {
    let a = w.alliance(c);
    let rank = (0..c.idx())
        .filter(|&o| w.alliance(CountryId(o as u16)) == a)
        .count();
    if a.0 == 0 {
        PALETTE_A[rank % PALETTE_A.len()]
    } else {
        PALETTE_B[rank % PALETTE_B.len()]
    }
}

fn shade(c: [u8; 3], pct: u32) -> [u8; 3] {
    c.map(|x| (x as u32 * pct / 100).min(255) as u8)
}

/// Renders the map at 1 pixel per raster pixel: country colours by current
/// controller, country borders black, region borders dark, sub-region borders faint,
/// cities as light dots.
pub fn render_rgb(w: &World) -> Vec<u8> {
    let (wd, ht) = (w.map.width as usize, w.map.height as usize);
    let colors: Vec<[u8; 3]> = (0..w.countries.len())
        .map(|c| country_color(w, CountryId(c as u16)))
        .collect();
    let mut out = vec![0u8; wd * ht * 3];
    let px = &w.map.pixels;
    let ctrl = |s: u32| w.subs[s as usize].controller;
    for y in 0..ht {
        for x in 0..wd {
            let i = y * wd + x;
            let s = px[i];
            let c = if s == NO_SUB {
                SEA
            } else {
                let mut col = colors[ctrl(s).idx()];
                if w.map.subs[s as usize].terrain == Terrain::Mountains {
                    col = shade(col, 85);
                }
                let mut edge = 100;
                for n in [y * wd + (x + 1) % wd, if y + 1 < ht { i + wd } else { i }] {
                    let t = px[n];
                    if t == s {
                        continue;
                    }
                    edge = edge.min(if t == NO_SUB || ctrl(t) != ctrl(s) {
                        20
                    } else if w.map.subs[t as usize].region != w.map.subs[s as usize].region {
                        55
                    } else {
                        82
                    });
                }
                shade(col, edge)
            };
            out[i * 3..i * 3 + 3].copy_from_slice(&c);
        }
    }
    for (k, sr) in w.map.subs.iter().enumerate() {
        let i = sr.y as usize * wd + sr.x as usize;
        let capital = w.map.regions[sr.region.idx()].capital.idx() == k;
        let c = if capital {
            [255, 255, 255]
        } else {
            [225, 225, 210]
        };
        out[i * 3..i * 3 + 3].copy_from_slice(&c);
        if capital && sr.x as usize + 1 < wd && (sr.y as usize) + 1 < ht {
            for j in [i + 1, i + wd, i + wd + 1] {
                out[j * 3..j * 3 + 3].copy_from_slice(&c);
            }
        }
    }
    out
}
