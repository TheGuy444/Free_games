//! Shared low-poly shapes: lumpy blobs, Bezier paths and tapering tubes.
use super::*;

/// A low-poly lump (leaf clumps, stones): an octahedron with its middle ring jittered.
pub(crate) fn blob(r: &mut R3, c: Vec3, rad: f32, hgt: f32, col: Color, seed: f32) {
    const N: usize = 6;
    let ring: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = i as f32 / N as f32 * std::f32::consts::TAU + seed;
            let k = 0.8 + 0.4 * ((seed * 13.0 + i as f32 * 7.3).sin() * 0.5 + 0.5);
            v3(c.x + a.cos() * rad * k, c.y + a.sin() * rad * k, c.z + ((seed + i as f32).sin()) * hgt * 0.15)
        })
        .collect();
    let top = v3(c.x, c.y, c.z + hgt);
    let bot = v3(c.x, c.y, c.z - hgt * 0.7);
    for i in 0..N {
        let j = (i + 1) % N;
        r.tri(top, ring[i], ring[j], col);
        r.tri(bot, ring[j], ring[i], shade(col, 0.8));
    }
}

/// Points along a cubic Bezier.
pub(crate) fn bezier(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: usize) -> Vec<Vec3> {
    (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            let mt = 1.0 - t;
            p0 * (mt * mt * mt) + p1 * (3.0 * mt * mt * t) + p2 * (3.0 * mt * t * t) + p3 * (t * t * t)
        })
        .collect()
}

/// A faceted tube tapering along a path (kraken arms), with pale suckers down the side that
/// faces `under`.
pub(crate) fn tube(r: &mut R3, pts: &[Vec3], r0: f32, r1: f32, col: Color, sides: usize, suckers: Option<(Color, Vec3)>) {
    use std::f32::consts::TAU;
    let n = pts.len();
    if n < 2 {
        return;
    }
    let d0 = (pts[1] - pts[0]).norm();
    let seed = if d0.z.abs() > 0.9 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 0.0, 1.0) };
    let mut ax = d0.cross(seed).norm();
    let mut prev: Option<Vec<Vec3>> = None;
    for i in 0..n {
        let t = i as f32 / (n - 1) as f32;
        let rad = r0 + (r1 - r0) * t.powf(0.8);
        let d = if i + 1 < n { pts[i + 1] - pts[i] } else { pts[i] - pts[i - 1] };
        let d = d.norm();
        // carry the ring's orientation along the curve so it doesn't twist
        ax = (ax - d * ax.dot(d)).norm();
        let bx = d.cross(ax);
        let ring: Vec<Vec3> = (0..sides)
            .map(|k| {
                let ang = k as f32 / sides as f32 * TAU;
                pts[i] + (ax * ang.cos() + bx * ang.sin()) * rad
            })
            .collect();
        if let Some(p) = &prev {
            for k in 0..sides {
                let k2 = (k + 1) % sides;
                let c = if (i + k) % 4 == 0 { shade(col, 0.88) } else { col };
                r.quad(p[k], p[k2], ring[k2], ring[k], c);
            }
        }
        if let Some((sc, under)) = suckers {
            if i % 2 == 1 && i + 2 < n {
                let side = (under - d * under.dot(d)).norm();
                r.ball(pts[i] + side * (rad * 0.92), rad * 0.32, sc);
            }
        }
        prev = Some(ring);
    }
}
