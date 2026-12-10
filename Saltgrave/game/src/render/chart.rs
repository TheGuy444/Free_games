//! Sea charts of the atlas: used for the in-game map and the `chart` tool's PNGs.
//! Draws bands, regions, the Reef Line, lanes, currents, islands by tier, and the fog over
//! archipelagos that haven't opened yet.

use crate::atlas::{heading, Atlas, Band, Tier, CROWNS};
use sg_engine::gfx::{mix, shade, Color};
use sg_engine::math::{angle_vec, v2, Vec2};
use sg_engine::{font, Canvas};
use std::f32::consts::TAU;

pub struct ChartOpts {
    /// Waves open so far (archipelagos with a later wave are drawn under fog).
    pub open_wave: u8,
    /// Sample real terrain heights for coastlines (fine for the demo; slow at server scale).
    pub coastlines: bool,
    pub labels: bool,
    pub currents: bool,
    /// Optional "you are here".
    pub you: Option<Vec2>,
}

pub fn band_color(b: Band) -> Color {
    match b {
        Band::Crown => 0x3f9aa6,
        Band::Fringe => 0x2a6a96,
        Band::Reaches => 0x1d4d78,
        Band::Wilds => 0x15324f,
        Band::Wall => 0x0c1820,
    }
}

pub fn tier_color(t: Tier) -> Color {
    match t {
        Tier::Hub => 0xf3c75a,
        Tier::Starter => 0xd8c890,
        Tier::Islet => 0xcdb985,
        Tier::Isle => 0x7fb05a,
        Tier::Stronghold => 0xe0604a,
        Tier::Rock => 0x8a8a80,
    }
}

/// Draw the chart into the square (x, y, px, px).
pub fn draw(cv: &mut Canvas, a: &Atlas, x: i32, y: i32, px: i32, o: &ChartOpts) {
    let size = a.spec.size as f32;
    let k = px as f32 / size; // pixels per tile
    let to = |p: Vec2| v2(x as f32 + p.x * k, y as f32 + p.y * k);
    // ---- water by band, with coastlines if asked
    for sy in 0..px {
        for sx in 0..px {
            let p = v2((sx as f32 + 0.5) / k, (sy as f32 + 0.5) / k);
            let u = a.u_at(p);
            let band = Atlas::band_of_u(u);
            let mut c = band_color(band);
            // gentle gradient within the Deep
            if band != Band::Crown {
                c = shade(c, 1.08 - u.clamp(0.0, 1.0) * 0.18);
            }
            if band == Band::Wall || u > 1.0 {
                c = mix(0x1a2228, 0x0a1218, ((u - 0.97) * 8.0).clamp(0.0, 1.0));
            }
            if o.coastlines {
                let h = a.height(p);
                if h > 0.0 && u > 0.95 {
                    c = 0x3a3e42; // breakers' black rocks
                } else if h > 0.0 {
                    c = if h < 0.06 { 0xcdb985 } else { mix(0x6f9a48, 0x4a7638, (h / 0.8).min(1.0)) };
                } else if h > -0.12 && band != Band::Wall {
                    c = mix(c, 0x8fd0c0, 0.35);
                }
            }
            cv.put(x + sx, y + sy, c);
        }
    }
    // ---- band rings and region borders
    let ring = |cv: &mut Canvas, u: f32, col: Color, dash: bool| {
        let n = 720;
        for i in 0..n {
            if dash && (i / 6) % 2 == 1 {
                continue;
            }
            let ang = i as f32 / n as f32 * TAU;
            let rr = a.reef_r(ang);
            let p = to(a.center + angle_vec(ang) * (rr + u * (a.spec.wall_r - rr)));
            cv.blend(p.x as i32, p.y as i32, col, 0.7);
        }
    };
    ring(cv, 0.2, 0x6a9ac0, true);
    ring(cv, 0.72, 0x5a7a9a, true);
    ring(cv, 0.0, 0xffd866, false);
    for r in &a.regions {
        let ang = r.a0;
        let rr = a.reef_r(ang);
        let p0 = to(a.center + angle_vec(ang) * rr);
        let p1 = to(a.center + angle_vec(ang) * a.spec.wall_r);
        cv.line_a(p0.x as i32, p0.y as i32, p1.x as i32, p1.y as i32, 0x9ab0c8, 70);
    }
    // ---- lanes
    for l in &a.lanes {
        for w in l.path.windows(2) {
            let (p, q) = (to(w[0]), to(w[1]));
            cv.thick_line(p, q, (k * 2.5).max(1.5), 0x1f4f7a, 0.9);
        }
        let m = to(l.mouth());
        cv.circle(m.x, m.y, 2.0, 0xe6e0c8, 0.9);
    }
    // ---- currents
    if o.currents {
        for c in &a.currents {
            for w in c.path.windows(2) {
                let (p, q) = (to(w[0]), to(w[1]));
                cv.line_a(p.x as i32, p.y as i32, q.x as i32, q.y as i32, 0x9fe0f0, 150);
            }
            // arrowheads along the path
            for (i, w) in c.path.windows(2).enumerate() {
                if i % 3 != 1 {
                    continue;
                }
                let (p, q) = (to(w[0]), to(w[1]));
                let d = (q - p).norm();
                let m = p.lerp(q, 0.5);
                cv.tri(m + d * 4.0, m - d * 2.0 + d.perp() * 3.0, m - d * 2.0 - d.perp() * 3.0, 0x9fe0f0, 0.85);
            }
        }
    }
    // ---- islands
    let min_px = |t: Tier| match t {
        Tier::Hub => 5.0,
        Tier::Stronghold => 4.0,
        Tier::Isle => 3.0,
        Tier::Islet | Tier::Starter => 2.0,
        Tier::Rock => 1.0,
    };
    for isl in &a.islands {
        let p = to(isl.center);
        let r = (isl.radius * k).max(min_px(isl.tier));
        let hidden = isl.wave > o.open_wave;
        let col = if hidden { 0x6a7a86 } else { tier_color(isl.tier) };
        if !o.coastlines || r <= min_px(isl.tier) + 0.5 || hidden {
            cv.circle(p.x, p.y, r, col, if hidden { 0.5 } else { 1.0 });
        }
        if isl.tier == Tier::Stronghold && !hidden {
            cv.ellipse_outline(p.x, p.y, r + 2.0, r + 2.0, 0xffd0c0, 0.9);
        }
        if isl.tier == Tier::Hub {
            cv.ellipse_outline(p.x, p.y, r + 2.0, r + 2.0, CROWNS[isl.crown.unwrap()].color, 1.0);
        }
    }
    // ---- fog over archipelagos still closed
    for ar in &a.archipelagos {
        if ar.wave <= o.open_wave {
            continue;
        }
        let p = to(ar.center);
        let r = (ar.radius * k * 1.25).max(6.0);
        cv.circle(p.x, p.y, r, 0xd8e0e6, 0.32);
        cv.circle(p.x, p.y, r * 0.7, 0xe8eef2, 0.25);
    }
    // ---- labels
    if o.labels {
        for r in &a.regions {
            let ang = r.mid();
            let rr = a.reef_r(ang);
            let p = to(a.center + angle_vec(ang) * (rr + 0.58 * (a.spec.wall_r - rr)));
            let t = r.name.to_uppercase();
            let w = font::width(&t);
            cv.text_sh(p.x as i32 - w / 2, p.y as i32 - 8, &t, 0xc8d8e8);
            let sub = r.arch().name;
            let w2 = font::width(sub);
            cv.text(p.x as i32 - w2 / 2, p.y as i32 + 2, sub, 0x8aa0b8);
        }
        for (ci, c) in a.crowns.iter().enumerate() {
            let p = to(c.hub);
            let t = c.name().to_uppercase();
            let w = font::width(&t);
            cv.text_sh(p.x as i32 - w / 2, p.y as i32 - 16, &t, CROWNS[ci].color);
        }
        for isl in a.islands.iter().filter(|i| i.tier == Tier::Stronghold && i.wave <= o.open_wave) {
            let p = to(isl.center);
            let w = font::width(&isl.name);
            cv.text_sh(p.x as i32 - w / 2, p.y as i32 + 7, &isl.name, 0xffc8b8);
        }
    }
    if let Some(you) = o.you {
        let p = to(you);
        cv.circle(p.x, p.y, 3.0, 0xffffff, 1.0);
        cv.ellipse_outline(p.x, p.y, 6.0, 6.0, 0xffffff, 0.8);
    }
    let _ = heading;
}

/// A legend box.
pub fn legend(cv: &mut Canvas, x: i32, y: i32) {
    let rows: [(Color, &str); 8] = [
        (0xf3c75a, "Crown hub"),
        (0xcdb985, "Islet: builds up to a Brigantine"),
        (0x7fb05a, "Isle: builds up to a Frigate"),
        (0xe0604a, "Stronghold: builds anything"),
        (0x8a8a80, "Rock: landmark, hazard"),
        (0x1f4f7a, "Shipping lane (open PvP)"),
        (0x9fe0f0, "Current"),
        (0xd8e0e6, "Fog: opens in a later wave"),
    ];
    cv.blend_rect(x - 4, y - 4, 230, rows.len() as i32 * 11 + 8, 0x0c1620, 0.8);
    for (i, (c, t)) in rows.iter().enumerate() {
        let yy = y + i as i32 * 11;
        cv.fill_rect(x, yy, 7, 7, *c);
        cv.text(x + 12, yy, t, 0xe8e2d0);
    }
}
