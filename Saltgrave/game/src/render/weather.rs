//! How weather looks: the sky (sun, fair-weather cloud, storm ceilings, storms on the horizon),
//! haze, fog banks, rain, lightning, and the frame's color grade. The weather itself (where the
//! storm is, fog banks, wind) is simulated in `crate::weather` and `crate::sea`.
//!
//! The sky is built once per frame into a `Sky` (where the sun is, which storms are in view,
//! whether lightning is flashing) and then shaded per pixel by `Renderer::sky_at`.
//!
//! To tune: `SUN_SKY` places the sun's disc, `FRONT_TOP` is how tall a storm stands on the
//! horizon, and `Sky::new` decides what's in view.
use super::*;

/// The direction sunlight comes from, for shading models, land and swells (from the
/// south-west, high).
pub const SUN: Vec3 = Vec3 { x: -0.4472, y: 0.5466, z: 0.7079 };
/// Where the sun's disc and glare sit in the sky: the same bearing as `SUN`, but low over the
/// sea (about 13 degrees), so it's in the picture when you sail toward it and lays a glitter
/// path across the water.
pub const SUN_SKY: Vec3 = Vec3 { x: -0.5466, y: 0.6681, z: 0.23 };
/// Where the moon rides by night: round to the east of the sun's bearing, a little higher.
pub const MOON_SKY: Vec3 = Vec3 { x: 0.62, y: 0.55, z: 0.42 };
/// How tall a storm's cloud mass stands (world units, ~10 m each).
const FRONT_TOP: f32 = 22.0;

/// A storm seen from outside: a cloud mass on the horizon.
#[derive(Clone, Copy)]
pub(super) struct Front {
    /// Bearing to its heart (unit), how far (world units), its half-width (radians).
    dir: Vec2,
    dist: f32,
    half: f32,
    /// 0..1: how much of it shows (it fades with distance, and as you sail into it).
    vis: f32,
    /// Lightning inside it right now (0..1).
    flash: f32,
}

/// Everything the sky needs this frame.
pub(super) struct Sky {
    pub eye: Vec3,
    pub haze: Color,
    pub wind: Vec2,
    pub storm: f32,
    /// The sun's direction (unit) and how strongly it shows through (0 hidden .. 1 clear).
    pub sun: Vec3,
    pub sun_k: f32,
    /// How dark it is (0 day .. 1 night), the moon's direction (unit) and how clear it shows.
    pub night: f32,
    pub moon: Vec3,
    pub moon_k: f32,
    pub fronts: Vec<Front>,
}

/// Lightning: a deterministic flicker for each storm (a few strokes, then quiet).
/// How bright the lightning is at `time` (0..1); the sound listens for its flashes too.
pub fn lightning(time: f32, seed: f32) -> f32 {
    let t = time * 0.7 + seed * 3.7;
    let cell = t.floor();
    let h = ((cell * 12.9898 + seed * 78.233).sin() * 43758.5453).fract().abs();
    if h < 0.72 {
        return 0.0;
    }
    let f = t - cell;
    // a double stroke early in the cell
    let s1 = (1.0 - ((f - 0.1) * 30.0).abs()).max(0.0);
    let s2 = (1.0 - ((f - 0.2) * 22.0).abs()).max(0.0) * 0.7;
    s1.max(s2)
}

impl Sky {
    pub(super) fn new(r: &Renderer, w: &World, haze: Color) -> Sky {
        let eye = r.view.eye;
        let at = eye.xy();
        let storm = r.storm;
        let mut fronts = Vec::new();
        let add = |c: Vec2, rad: f32, seed: f32, k: f32, fronts: &mut Vec<Front>| {
            let v = c - at;
            let d = v.len().max(1e-3);
            // inside it, the overcast takes over; far off, it sinks into the haze
            let vis = smoothstep(rad * 0.55, rad * 1.15, d) * (1.0 - smoothstep(150.0, 260.0, d - rad)) * k;
            if vis > 0.01 {
                let half = (rad / d).min(0.98).asin() * 1.15 + 0.05;
                let flash = if r.settings.lightning { lightning(r.time, seed) } else { 0.0 };
                fronts.push(Front { dir: v * (1.0 / d), dist: d, half, vis, flash });
            }
        };
        add(w.storm.pos, w.storm.r, 1.0, 1.0, &mut fronts);
        // a white squall: a smaller, darker cloud racing down the wind
        let now = w.tick as f32 + r.alpha;
        for (i, q) in w.sea.freaks.squalls.iter().enumerate() {
            add(q.pos(now), q.r * 0.75, 3.0 + i as f32, q.k(now), &mut fronts);
        }
        // the Storm Wall: a perpetual storm out past the edge of the world
        let c = w.terrain.center();
        let wall = w.terrain.atlas.spec.wall_r;
        let from_c = at - c;
        let out = from_c.len();
        if out > 1.0 && wall - out < 90.0 {
            let dir = from_c * (1.0 / out);
            add(c + dir * (wall + 40.0), 70.0, 2.0, 1.0, &mut fronts);
        }
        // the sun hides behind a storm's ceiling
        let sun_k = r.sun_k;
        Sky { eye, haze, wind: w.sea.wind.vec(), storm, sun: SUN_SKY.norm(), sun_k, night: r.night, moon: MOON_SKY.norm(), moon_k: r.moon_k, fronts }
    }
}

impl Renderer {
    pub(super) fn storminess(&self, w: &World) -> f32 {
        let at = w.player_ship().map(|p| p.center()).unwrap_or(self.cam);
        let storm = 1.0 - smoothstep(w.storm.r - 4.0, w.storm.r + 10.0, at.dist(w.storm.pos));
        let wall = w.sea.storm_k(at);
        // under a squall it's near enough a storm: dark, low cloud, rain
        let squall = w.sea.freaks.squall_k(at, w.tick as f32 + self.alpha) * 0.75;
        storm.max(wall).max(squall).clamp(0.0, 1.0)
    }

    /// Haze color at the horizon (dark slate in a storm).
    pub(super) fn haze(&self, w: &World) -> Color {
        let day = mix(0xa3b8bf, 0x3c474f, self.storminess(w) * 0.9);
        // dusk warms the horizon before night closes it in
        let dusk = (1.0 - (self.night * 2.0 - 1.0).abs()) * (1.0 - self.storminess(w));
        let c = mix(day, 0xd89a78, dusk * 0.45);
        mix(c, 0x1c2a3e, smoothstep(0.3, 1.0, self.night))
    }

    /// The sky along a ray (`dir`, unnormalized): blue with drifting cumulus in fair weather,
    /// the sun low in the south-west, storms standing on the horizon with rain under them; in
    /// a storm, a low, heavy ceiling of torn grey cloud.
    pub(super) fn sky_at(&self, dir: Vec3, sky: &Sky) -> Color {
        let hz = (dir.x * dir.x + dir.y * dir.y).sqrt().max(1e-4);
        let elev = dir.z / hz;
        let storm = sky.storm;
        let haze = sky.haze;
        let k = smoothstep(0.0, 0.42, elev);
        let blue = mix(0x7a9fbb, 0x355d82, smoothstep(0.25, 0.9, elev));
        let base = mix(blue, mix(0x4a545c, 0x2c3238, smoothstep(0.1, 0.7, elev)), storm);
        // by night, deep blue going to black overhead
        let night_sky = mix(0x16233a, 0x050a16, smoothstep(0.05, 0.8, elev));
        let base = mix(base, mix(night_sky, 0x0e1218, storm), smoothstep(0.25, 0.95, sky.night));
        let mut c = mix(haze, base, k);
        let az = v2(dir.x / hz, dir.y / hz);
        let dn = dir * (1.0 / dir.len().max(1e-6));
        let sun_cos = dn.dot(sky.sun);
        // warm light round the sun, spreading along the horizon
        if sky.sun_k > 0.0 {
            let glow = sun_cos.max(0.0);
            let warm = glow.powi(6) * 0.35 + glow.powi(40) * 0.35;
            c = mix(c, 0xffe4b0, (warm * sky.sun_k).min(0.8));
        }
        // how much a storm on the horizon darkens this bearing (and thickens the cloud)
        let mut front_dark: f32 = 0.0;
        for f in &sky.fronts {
            let ang = az.dot(f.dir).clamp(-1.0, 1.0).acos();
            if ang < f.half * 1.6 {
                front_dark = front_dark.max((1.0 - ang / (f.half * 1.6)) * f.vis);
            }
        }
        let mut cloud_d = 0.0;
        if elev > 0.004 {
            // where the ray meets a cloud deck, lower in a storm
            let deck = 60.0 - 30.0 * storm;
            let t = deck / elev;
            let drift = sky.wind * (self.time * (0.6 + 1.4 * storm));
            let p = v2(sky.eye.x + az.x * t, sky.eye.y + az.y * t) * 0.035 - drift * 0.035;
            let n = self.noise_at(p.x, p.y) * 0.65 + self.noise_at(p.x * 2.7 + 13.0, p.y * 2.7 - 7.0) * 0.35;
            let gloom = storm.max(front_dark * 0.7);
            let cover = 0.52 - 0.3 * gloom;
            let d = smoothstep(cover, cover + 0.22 - 0.08 * gloom, n);
            cloud_d = d;
            if d > 0.0 {
                // lit tops in fair weather, rimmed gold near the sun; bruised undersides in a storm
                let shadeband = self.noise_at(p.x * 1.6 + 40.0, p.y * 1.6);
                let mut fair = mix(0xf4f6f8, 0xc6ced8, shadeband);
                if sky.sun_k > 0.0 {
                    fair = mix(fair, 0xfff0d0, (sun_cos.max(0.0).powi(5) * 0.6 * sky.sun_k).min(0.7));
                }
                // torn storm cloud: dark masses with paler rags blown along the wind
                let rag = self.noise_at(p.x * 4.0 + 7.0, p.y * 1.3 - 3.0);
                let foul = mix(mix(0x1c2126, 0x4a535b, shadeband), 0x7a848c, smoothstep(0.55, 0.85, rag) * 0.7);
                let cc = mix(fair, foul, gloom);
                // night cloud: dark shapes against the stars, silvered toward the moon
                let moonlit = (dn.dot(sky.moon).max(0.0)).powi(6) * sky.moon_k;
                let cc = mix(cc, mix(0x1a2232, 0x8a94a8, moonlit * 0.7), smoothstep(0.3, 0.95, sky.night));
                // clouds thin into the haze toward the horizon
                let vis = smoothstep(0.0, 0.18, elev) * (0.55 + 0.45 * gloom);
                c = mix(c, mix(haze, cc, k.max(0.35)), (d * vis).min(0.95));
            }
        }
        // the sun's disc, through thin cloud
        if sky.sun_k > 0.0 && sun_cos > 0.9990 {
            let through = sky.sun_k * (1.0 - cloud_d * 0.85);
            c = mix(c, 0xfffaea, (smoothstep(0.9990, 0.99955, sun_cos) * through).min(1.0));
        }
        // stars and the moon, where the cloud lets them through
        if sky.night > 0.35 && elev > 0.02 {
            let clear = (1.0 - cloud_d * 1.3).max(0.0) * (1.0 - storm) * smoothstep(0.35, 0.9, sky.night) * smoothstep(0.02, 0.15, elev);
            if clear > 0.0 {
                // a fixed field of points on the sky dome
                let (gx, gy) = ((az.x.atan2(az.y) * 160.0).floor(), (elev.atan() * 160.0).floor());
                let h = hash01(gx as i32, gy as i32, 7177);
                if h > 0.985 {
                    let twinkle = 0.75 + 0.25 * (self.time * (2.0 + h * 9.0) + h * 100.0).sin();
                    let b = ((h - 0.985) / 0.015).powf(0.6) * twinkle * clear;
                    c = mix(c, 0xffffff, b.min(1.0));
                }
                // a faint band of the milky way across the sky
                let band = (dn.dot(v3(0.3, -0.8, 0.52).norm())).abs();
                let mw = (1.0 - smoothstep(0.0, 0.22, band)) * self.noise_at(gx * 0.05, gy * 0.05);
                c = mix(c, 0x56607a, (mw * 0.35 * clear).min(0.3));
            }
            let moon_cos = dn.dot(sky.moon);
            if sky.moon_k > 0.0 && moon_cos > 0.97 {
                let through = sky.moon_k * (1.0 - cloud_d * 0.75);
                // a halo round it, then the disc, with darker seas on its face
                c = mix(c, 0x8a9ab8, (smoothstep(0.97, 0.9995, moon_cos) * 0.35 * through).min(0.4));
                if moon_cos > 0.99965 {
                    let face = self.noise_at(dn.x * 900.0, dn.y * 900.0);
                    let disc = mix(0xf6f4e6, 0xc8c8bc, smoothstep(0.45, 0.7, face));
                    c = mix(c, disc, (smoothstep(0.99965, 0.9998, moon_cos) * through).min(1.0));
                }
            }
        }
        // storms standing on the horizon: a towering dark mass with a flat anvil top, rain
        // hanging under it
        for f in &sky.fronts {
            let ang = az.dot(f.dir).clamp(-1.0, 1.0).acos();
            let wide = f.half * 1.5;
            if ang >= wide {
                continue;
            }
            let side = if f.dir.perp().dot(az) >= 0.0 { 1.0 } else { -1.0 };
            let u = side * ang / f.half;
            let across = (ang / f.half).min(1.5);
            let near = f.dist.max(8.0);
            let full = (FRONT_TOP / near).atan();
            // noise stretched to -1..1 (the raw value hugs the middle)
            let wob = |x: f32, y: f32| ((self.noise_at(x, y) - 0.5) * 3.0).clamp(-1.0, 1.0);
            // billowing towers along its length
            let towers = wob(u * 4.0 + 50.0 + self.time * 0.008, 3.0) * 0.6 + wob(u * 13.0 + 9.0, 7.0) * 0.3 + wob(u * 29.0 + 2.0, 1.0) * 0.1;
            let body_w = (1.0 - (across / 1.0).powi(2)).max(0.0).sqrt();
            let body_top = full * (0.6 + 0.3 * towers) * body_w;
            // the anvil: a flat shelf near the top, spreading wider than the body
            // (its underside sags in lumps, its edge is ragged, and it leans downwind)
            let lump = wob(u * 9.0 + 31.0, 9.0);
            let reach = 1.2 + 0.22 * wob(u * 2.5 + 4.0, 2.0) + 0.12 * u;
            let anvil_lo = full * (0.8 + 0.08 * lump);
            let anvil_hi = full * (0.93 + 0.06 * wob(u * 7.0 + 21.0, 5.0));
            let anvil_w = (1.0 - (across / reach).powi(3)).max(0.0);
            let in_anvil = elev > anvil_lo && elev < anvil_hi && anvil_w > 0.0 && across < reach;
            let in_body = elev <= body_top && across < 1.0;
            if !(in_body || in_anvil) || elev < -0.01 {
                continue;
            }
            let base_e = full * 0.16;
            let n = self.noise_at(u * 9.0 + 3.0, elev * 40.0 + 11.0);
            // lit crowns on the towers, a dark core
            let crown = if in_body { smoothstep(body_top * 0.75, body_top, elev) } else { 0.8 };
            let mut body = mix(0x20262c, 0x55606a, n * 0.55 + crown * 0.45);
            if sky.sun_k > 0.0 {
                body = mix(body, 0xb0a490, crown * sky.sun_k * 0.45);
            }
            // lightning lights it from inside
            body = mix(body, 0xd8e0f0, f.flash * (0.35 + 0.4 * n));
            let a = if in_body && elev < base_e {
                // rain curtains: streaks from the cloud base down to the sea
                let streak = self.noise_at(u * 60.0 + self.time * 0.05, elev * 3.0 + 5.0);
                body = mix(body, 0x56616a, 0.6);
                (smoothstep(0.3, 0.7, streak) * 0.6 + 0.3) * body_w
            } else if in_body {
                // soft billowed edges
                0.97 * smoothstep(0.0, 0.08, (body_top - elev) / full.max(1e-3) + (1.0 - across) * 0.2)
            } else {
                // the anvil thins toward its edges
                0.85 * anvil_w
                    * smoothstep(0.0, 0.25, (elev - anvil_lo) / (anvil_hi - anvil_lo + 1e-4)).min(1.0)
                    * smoothstep(0.0, 0.3, (anvil_hi - elev) / (anvil_hi - anvil_lo + 1e-4))
            };
            c = mix(c, mix(haze, body, 0.85), (a * f.vis).min(0.96));
        }
        c
    }

    /// The whole frame's color grade: a storm drains the color out, darkens and cools it, and
    /// the corners fall away (scaled by the "storm darkening" setting). Night darkens and
    /// cools everything but what shines (lanterns, the moon, stars, eyes), which it leaves
    /// bright (scaled by "night darkness").
    pub(super) fn grade(&self, cv: &mut Canvas) {
        let s = self.storm * self.settings.storm_grade;
        let n = self.night * self.settings.night_grade;
        if s < 0.02 && n < 0.02 {
            return;
        }
        let (w, h) = (cv.w, cv.h);
        let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
        let inv = 1.0 / (cx * cx + cy * cy);
        par_rows(&mut cv.px, w, |sy, row| {
            let dy = sy as f32 - cy;
            for (sx, px) in row.iter_mut().enumerate() {
                let c = *px;
                let (mut r, mut g, mut b) = (((c >> 16) & 0xff) as f32, ((c >> 8) & 0xff) as f32, (c & 0xff) as f32);
                let l = r * 0.3 + g * 0.55 + b * 0.15;
                let dx = sx as f32 - cx;
                let d2 = (dx * dx + dy * dy) * inv;
                if s >= 0.02 {
                    let v = 1.0 - d2 * 0.55 * s;
                    let dark = (1.0 - 0.22 * s) * v;
                    let des = 0.38 * s;
                    r = (r + (l - r) * des) * dark * (1.0 - 0.06 * s);
                    g = (g + (l - g) * des) * dark;
                    b = (b + (l - b) * des) * dark * (1.0 + 0.07 * s);
                }
                if n >= 0.02 {
                    // what shines stays bright; the rest sinks into blue dark
                    let keep = smoothstep(205.0, 250.0, l);
                    let dark = (1.0 - 0.52 * n) * (1.0 - d2 * 0.3 * n);
                    let k = dark + (1.0 - dark) * keep * 0.85;
                    let des = 0.45 * n * (1.0 - keep);
                    let l2 = r * 0.3 + g * 0.55 + b * 0.15;
                    r = (r + (l2 - r) * des) * k * (1.0 - 0.16 * n * (1.0 - keep));
                    g = (g + (l2 - g) * des) * k * (1.0 - 0.04 * n * (1.0 - keep));
                    b = (b + (l2 - b) * des) * k * (1.0 + 0.14 * n * (1.0 - keep));
                }
                *px = ((r.clamp(0.0, 255.0) as u32) << 16) | ((g.clamp(0.0, 255.0) as u32) << 8) | (b.clamp(0.0, 255.0) as u32);
            }
        });
    }

    /// Sunlight glinting off the water: how bright, for a sea pixel at `p` with surface
    /// gradient `grad`, seen from `eye`.
    pub(super) fn glitter(&self, p: Vec2, grad: Vec2, eye: Vec3, sun_k: f32) -> f32 {
        self.glint(p, grad, eye, SUN_SKY, sun_k)
    }

    /// Light from a body in the sky (`toward` it) glinting off the water.
    pub(super) fn glint(&self, p: Vec2, grad: Vec2, eye: Vec3, toward: Vec3, sun_k: f32) -> f32 {
        if sun_k <= 0.0 {
            return 0.0;
        }
        let to_eye = (eye - Vec3::from2(p, 0.0)).norm();
        let n = v3(-grad.x * 1.6, -grad.y * 1.6, 1.0).norm();
        let h = (toward.norm() + to_eye).norm();
        let s = n.dot(h).max(0.0);
        let s2 = s * s;
        let s8 = s2 * s2 * s2 * s2;
        let s64 = s8 * s8 * s8 * s8 * s8 * s8 * s8 * s8;
        s64 * 1.6 * sun_k
    }

    /// Fog banks, rain and lightning flashes, over the finished frame.
    pub(super) fn weather(&mut self, cv: &mut Canvas, w: &World) {
        self.fog_banks(cv, w);
        if let Some(p) = w.player_ship() {
            let d = p.center().dist(w.storm.pos);
            if d < w.storm.r + 6.0 {
                let k = 1.0 - smoothstep(w.storm.r - 4.0, w.storm.r + 6.0, d);
                if self.settings.rain {
                    self.rain(cv, k);
                }
                if self.settings.lightning && lightning(self.time, 1.0) > 0.5 {
                    cv.blend_rect(0, 0, cv.w, cv.h, 0xffffff, 0.22 * k);
                }
            }
        }
    }

    fn rain(&self, cv: &mut Canvas, k: f32) {
        let time = self.time;
        let (sw, sh) = (cv.w as f32, cv.h as f32);
        let u = sh / SCREEN_H as f32;
        let n = (260.0 * k * u) as i32;
        for i in 0..n {
            let seed = i as f32 * 12.9898;
            let x = ((seed.sin() * 43758.5453).fract().abs() * sw + time * 140.0 * u) % sw;
            let y = (((seed * 1.7).cos() * 24634.6345).fract().abs() * sh + time * 420.0 * u) % sh;
            let (dx, dy) = ((3.0 * u) as i32, (7.0 * u) as i32);
            cv.line_a(x as i32, y as i32, x as i32 - dx, y as i32 + dy, 0xbfd0e0, 120);
        }
    }

    /// Fog banks: a soft translucent overlay where the view meets the water.
    fn fog_banks(&self, cv: &mut Canvas, w: &World) {
        let cam = self.view;
        let time = self.time;
        let fog_far = self.fog_far;
        let any_fog = w.fog.iter().any(|f| cam.depth(Vec3::from2(f.pos, 0.0)) > -f.r && cam.depth(Vec3::from2(f.pos, 0.0)) < FAR);
        if !any_fog {
            return;
        }
        // fog density on a coarse grid, blended up smoothly (fog has no sharp edges)
        const G: i32 = 6;
        let (gw, gh) = (cv.w / G + 2, cv.h / G + 2);
        let grid: Vec<u32> = (0..gh * gw)
            .map(|i| {
                let (gx, gy) = (i % gw, i / gw);
                let Some(p) = cam.to_ground((gx * G) as f32, (gy * G) as f32) else { return 0 };
                if p.dist(cam.eye.xy()) > fog_far {
                    return 0;
                }
                let d = w.fog_at(p);
                if d <= 0.01 {
                    return 0;
                }
                let n = self.noise_at(p.x * 0.6 + time * 0.08, p.y * 0.6);
                ((d * (0.55 + n * 0.5)).min(0.88) * 256.0) as u32
            })
            .collect();
        let cw = cv.w;
        let col = mix(rgb(200, 210, 216), self.haze_c, 0.65 * self.storm);
        par_rows(&mut cv.px, cw, |sy, row| {
            let gy = sy / G;
            let ty = (sy % G) as u32 * 256 / G as u32;
            for (sx, px) in row.iter_mut().enumerate() {
                let gx = sx as i32 / G;
                let tx = (sx as i32 % G) as u32 * 256 / G as u32;
                let g = |x: i32, y: i32| grid[(y * gw + x) as usize];
                let (a, b, c, d) = (g(gx, gy), g(gx + 1, gy), g(gx, gy + 1), g(gx + 1, gy + 1));
                if a | b | c | d == 0 {
                    continue;
                }
                let top = a * (256 - tx) + b * tx;
                let bot = c * (256 - tx) + d * tx;
                let al = (top * (256 - ty) + bot * ty) >> 16;
                *px = sg_engine::gfx::mix256(*px, col, al);
            }
        });
    }
}
