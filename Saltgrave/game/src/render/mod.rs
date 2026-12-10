//! Software 3D renderer. The default view is on your own deck, over the captain's shoulder at
//! the wheel (Atlas / Sea of Thieves style), riding every swell with the ship; a chase camera,
//! an OSRS-style free camera and an overhead view are a key away.
//!
//! - **Sky and sea** are shaded per pixel: each screen row's ray meets sea level at one
//!   distance, so a row is a straight line across the water and the wave field is stepped
//!   along it incrementally. Distance haze fades the sea into the horizon.
//! - **Islands** are lit triangle meshes over the heightfield (real relief, level of detail by
//!   distance), depth-buffered so hills hide what's behind them.
//! - **Ships, props and effects** are procedural low-poly models built as real 3D triangles
//!   (see `r3`): clipped at the near plane, lit, and depth-buffered against the sea, the land
//!   and each other, so they hold up from the horizon down to the planks under your boots.

pub mod camera;
pub mod chart;
pub mod crew;
pub mod fishing;
pub mod fx;
pub mod hud;
pub mod hulls;
pub mod models;
pub mod monsters;
pub mod post;
pub mod r3;
pub mod underwater;
pub mod water;
pub mod weather;

pub use camera::*;
pub use water::{wave_z, WAVE_VIS};

use crate::sea::{Local, RowWaves, SeaFrame};
use crate::ship::{Faction, Ship};
use crate::terrain::{in_bounds, polyline_dist, Owner, PropKind, MAP};
use crate::world::{Event, World};
use fx::Fx;
use sg_engine::gfx::{mix, rgb, shade, Color};
use sg_engine::math::{angle_vec, fbm, hash01, lerp_angle, smoothstep, v2, v3, Camera, Vec2, Vec3};
use sg_engine::Canvas;

/// The HUD's logical screen: panels, text and the chart are laid out on this grid.
pub const SCREEN_W: i32 = 640;
pub const SCREEN_H: i32 = 360;
/// The 3D world is drawn this many times finer than the HUD grid.
pub const RENDER_SCALE: i32 = 2;
pub const RENDER_W: i32 = SCREEN_W * RENDER_SCALE;
pub const RENDER_H: i32 = SCREEN_H * RENDER_SCALE;
/// Vertical field of view.
pub const FOV_Y: f32 = 0.88;
/// Islands' heights on screen (1.0 = the heightfield as is).
pub const LAND_Z: f32 = 1.3;
/// Beyond this the sea and land are lost in haze.
const FAR: f32 = 170.0;
const LAND_BLOCK: i32 = 8;

/// Where a ship is drawn this frame (interpolated between ticks).
#[derive(Clone, Copy)]
pub struct ShipPose {
    pub pos: Vec2,
    pub angle: f32,
}

/// Points along each edge of a ground marker, corners included.
pub const MARK_SEGS: usize = 4;

/// A person-sized tile's outline, draped over whatever it lies on (ground, pier, deck): the
/// points run round the edge, `MARK_SEGS` to a side, each at the surface height under it.
#[derive(Clone, Debug)]
pub struct TileMark {
    pub tile: (i32, i32),
    pub ring: [Vec3; 4 * MARK_SEGS],
}

/// You on foot (the `--walk` demo): what the renderer needs to draw you and frame the camera.
#[derive(Clone, Debug, Default)]
pub struct WalkView {
    pub pos: Vec3,
    pub facing: f32,
    /// Stride phase and how much you're moving (0 standing .. 1 walking .. 2 running).
    pub phase: f32,
    pub moving: f32,
    /// Person-sized tiles round you to mark on the ground.
    pub tiles: Vec<TileMark>,
    /// Grass tufts on the ground round you: (spot, lean).
    pub grass: Vec<(Vec3, f32)>,
    /// Swinging an axe.
    pub chopping: bool,
    /// Where your boat is drawn up, when you're ashore on an island.
    pub landing: Option<Vec2>,
    /// The tile you're on and the one you're stepping to.
    pub here: (i32, i32),
    pub next: Option<(i32, i32)>,
    pub plank: Option<(Vec3, Vec3)>,
    /// Your ship, whose helm stands empty while you're ashore.
    pub ship: Option<u32>,
    /// How far back the camera can sit before it would be inside a building.
    pub cam_max: f32,
    /// In the sea: swimming at the surface, or down under it.
    pub swimming: bool,
    pub under: bool,
    /// Wearing the Cyclops-eye headdress.
    pub headdress: bool,
}

pub fn ship_pose(s: &Ship, alpha: f32) -> ShipPose {
    let (pos, angle) = s.pose(alpha);
    ShipPose { pos, angle }
}

pub struct Renderer {
    noise: Vec<f32>,
    pub fx: Fx,
    pub time: f32,
    /// The point on the water the camera looks at.
    pub cam: Vec2,
    /// Closer is bigger: camera distance is `13 * 1.25 / zoom` world units.
    pub zoom: f32,
    pub zoom_target: f32,
    pub minimap: Vec<Color>,
    /// This frame's camera.
    pub view: Camera,
    pub mode: CamMode,
    /// Camera heading (radians, 0 = north) and tilt below the horizon.
    pub yaw: f32,
    pub pitch: f32,
    /// Follow and deck modes: where the camera looks relative to straight ahead.
    pub yaw_offset: f32,
    /// Deck mode: how far below the horizon you look (negative looks up at the sails).
    pub deck_pitch: f32,
    /// This frame's horizon haze (objects fade into it too).
    haze_c: Color,
    /// How stormy it is where you are (0 fair .. 1 the heart of a storm), and where haze
    /// starts and closes in.
    storm: f32,
    fog_near: f32,
    fog_far: f32,
    /// How strongly the sun shows this frame (0 behind storm cloud or switched off .. 1).
    sun_k: f32,
    /// How dark it is this frame (0 day .. 1 night), and how much the moon shows.
    pub(crate) night: f32,
    moon_k: f32,
    /// How far into the current tick this frame is (for things that move between ticks).
    pub(crate) alpha: f32,
    /// On foot ashore, if you are (the walk demo).
    pub walk: Option<WalkView>,
    /// Every nearby ship's buoyancy springs: how she really moves on the water on screen.
    pub hulls: hulls::Hulls,
    /// Looking about with the right mouse button held (or swinging back after).
    pub free_look: Option<FreeLook>,
    /// A camera pinned in place for headless captures: (target, yaw, pitch, distance).
    pub pinned: Option<(Vec3, f32, f32, f32)>,
    /// The spyglass at your eye, if it is (`spyglass.rs`): the view through it.
    pub glass: Option<Glass>,
    /// How far the glass was drawn out when last lowered (it comes up the same).
    glass_zoom_last: f32,
    /// The camera's heading while you're on foot (arrows swing it).
    pub walk_yaw: f32,
    /// The on-foot camera's eased follow: the height it looks at (so a bumpy path doesn't
    /// jolt the view) and how far back it sits (pulled in at once from a wall, let out
    /// gently after).
    walk_follow: Option<(f32, f32)>,
    cam_init: bool,
    /// Terrain mesh data: heights at tile corners, land color per tile, and which 8x8 blocks
    /// have any land at all.
    corner_h: Vec<f32>,
    land_col: Vec<Color>,
    land_block: Vec<bool>,
    /// The size of the 3D frame being drawn.
    sw: f32,
    sh: f32,
    /// Ships to label this frame (nearest first), drawn on the HUD layer.
    plates: Vec<(u32, ShipPose)>,
    /// Half-resolution sea and sky.
    scratch: Canvas,
    /// The atmosphere pass's buffers (bloom, sun shafts).
    post: post::Post,
    /// The player's settings (quality, deck camera distance, weather effects).
    pub settings: crate::settings::Settings,
}

const NOISE_N: usize = 128;

/// The brightness setting over a finished world frame: a gamma curve, so it lifts (or sinks)
/// the shadows and midtones while black stays black and white stays white. 1.0 leaves it.
pub fn brighten(cv: &mut Canvas, brightness: f32) {
    if !brightness.is_finite() || (brightness - 1.0).abs() < 0.01 {
        return;
    }
    let g = 1.0 / brightness.clamp(0.25, 4.0);
    let mut lut = [0u8; 256];
    for (i, v) in lut.iter_mut().enumerate() {
        *v = (255.0 * (i as f32 / 255.0).powf(g)).round().clamp(0.0, 255.0) as u8;
    }
    par_rows(&mut cv.px, cv.w, |_, row| {
        for px in row.iter_mut() {
            let c = *px;
            let r = lut[((c >> 16) & 0xff) as usize] as u32;
            let g = lut[((c >> 8) & 0xff) as usize] as u32;
            let b = lut[(c & 0xff) as usize] as u32;
            *px = (c & 0xff00_0000) | (r << 16) | (g << 8) | b;
        }
    });
}

/// Run `f(y, row)` over every row of a framebuffer, spread across CPU cores (std only).
fn par_rows<F: Fn(i32, &mut [u32]) + Sync>(px: &mut [u32], w: i32, f: F) {
    par_rows_of(px, w, f)
}

/// `par_rows` over a buffer of any kind of cell (depths, light).
fn par_rows_of<T: Send, F: Fn(i32, &mut [T]) + Sync>(px: &mut [T], w: i32, f: F) {
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 16);
    let h = px.len() as i32 / w;
    let rows_per = ((h as usize + threads - 1) / threads).max(1);
    if threads == 1 {
        for (y, row) in px.chunks_mut(w as usize).enumerate() {
            f(y as i32, row);
        }
        return;
    }
    std::thread::scope(|sc| {
        for (k, chunk) in px.chunks_mut(rows_per * w as usize).enumerate() {
            let f = &f;
            sc.spawn(move || {
                for (r, row) in chunk.chunks_mut(w as usize).enumerate() {
                    f((k * rows_per + r) as i32, row);
                }
            });
        }
    });
}

impl Renderer {
    pub fn new(world: &World) -> Renderer {
        let mut noise = vec![0.0; NOISE_N * NOISE_N];
        for y in 0..NOISE_N {
            for x in 0..NOISE_N {
                // tileable-ish by sampling a torus
                let (fx, fy) = (x as f32 / NOISE_N as f32, y as f32 / NOISE_N as f32);
                let a = fx * std::f32::consts::TAU;
                let b = fy * std::f32::consts::TAU;
                noise[y * NOISE_N + x] = fbm(a.cos() * 2.0 + 10.0 + b.sin() * 0.3, a.sin() * 2.0 + b.cos() * 2.0 + 10.0, 3, 991);
            }
        }
        let mut r = Renderer {
            noise,
            fx: Fx::default(),
            time: 0.0,
            cam: v2(30.0, 30.0),
            zoom: 1.25,
            zoom_target: 1.25,
            minimap: Vec::new(),
            view: Camera::look(v3(30.0, 30.0, 0.0), 0.0, DEFAULT_PITCH, 13.0, FOV_Y, RENDER_W as f32, RENDER_H as f32),
            mode: CamMode::Deck,
            yaw: 0.0,
            pitch: DEFAULT_PITCH,
            yaw_offset: 0.0,
            deck_pitch: DECK_PITCH,
            haze_c: 0xa9c3d2,
            storm: 0.0,
            fog_near: 30.0,
            fog_far: FAR,
            sun_k: 1.0,
            night: 0.0,
            moon_k: 0.0,
            alpha: 0.0,
            walk: None,
            hulls: hulls::Hulls::default(),
            free_look: None,
            pinned: None,
            glass: None,
            glass_zoom_last: 0.0,
            walk_yaw: 0.0,
            walk_follow: None,
            cam_init: false,
            corner_h: Vec::new(),
            land_col: Vec::new(),
            land_block: Vec::new(),
            sw: RENDER_W as f32,
            sh: RENDER_H as f32,
            plates: Vec::new(),
            scratch: Canvas::new(1, 1),
            post: post::Post::default(),
            settings: crate::settings::Settings::default(),
        };
        r.build_minimap(world);
        r.build_land(world);
        r
    }

    /// Precompute the island meshes' heights and colors (the terrain never changes).
    pub fn build_land(&mut self, w: &World) {
        let t = &w.terrain;
        let n = (MAP + 1) as usize;
        self.corner_h = vec![0.0; n * n];
        for y in 0..=MAP {
            for x in 0..=MAP {
                self.corner_h[y as usize * n + x as usize] = t.height_at(v2(x as f32, y as f32));
            }
        }
        self.land_col = vec![0; (MAP * MAP) as usize];
        for y in 0..MAP {
            for x in 0..MAP {
                let p = v2(x as f32 + 0.5, y as f32 + 0.5);
                let h = t.h_tile(x, y);
                let (s0, s1, g0, g1, g2, rock) = palette(t.biome_at(p));
                let base = if h < 0.06 {
                    mix(s0, s1, (h / 0.06).max(0.0))
                } else if h < 0.14 {
                    mix(s1, g0, (h - 0.06) / 0.08)
                } else if h < 0.7 {
                    mix(g1, g2, (h - 0.14) / 0.56)
                } else {
                    mix(g2, rock, smoothstep(0.7, 0.85, h))
                };
                let base = zone_ground(t, p, base);
                self.land_col[(y * MAP + x) as usize] = shade(base, 0.93 + hash01(x, y, 0x1a7d) * 0.14);
            }
        }
        let nb = MAP / LAND_BLOCK;
        self.land_block = vec![false; (nb * nb) as usize];
        for by in 0..nb {
            for bx in 0..nb {
                let any = (0..=LAND_BLOCK)
                    .any(|dy| (0..=LAND_BLOCK).any(|dx| self.corner_h[((by * LAND_BLOCK + dy) as usize) * n + (bx * LAND_BLOCK + dx) as usize] > -0.03));
                self.land_block[(by * nb + bx) as usize] = any;
            }
        }
    }

    pub fn build_minimap(&mut self, w: &World) {
        let t = &w.terrain;
        self.minimap = vec![0; (MAP * MAP) as usize];
        for y in 0..MAP {
            for x in 0..MAP {
                let h = t.h_tile(x, y);
                let c = if h > 0.0 {
                    if h < 0.08 {
                        0xcdb985
                    } else {
                        0x5b8a43
                    }
                } else if t.in_lane(x, y) {
                    0x1f4f7a
                } else if t.in_crown(x, y) {
                    0x3f9aa6
                } else if t.current[(y * MAP + x) as usize] != 0 {
                    0x2a5f8f
                } else {
                    mix(0x234d73, 0x13304d, smoothstep(0.4, 0.9, -h))
                };
                self.minimap[(y * MAP + x) as usize] = c;
            }
        }
    }

    #[inline]
    fn noise_at(&self, x: f32, y: f32) -> f32 {
        let fx = x.rem_euclid(NOISE_N as f32);
        let fy = y.rem_euclid(NOISE_N as f32);
        // (rem_euclid can round a tiny negative up to exactly N)
        let x0 = fx as usize % NOISE_N;
        let y0 = fy as usize % NOISE_N;
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let x1 = (x0 + 1) % NOISE_N;
        let y1 = (y0 + 1) % NOISE_N;
        let n = &self.noise;
        let a = n[y0 * NOISE_N + x0];
        let b = n[y0 * NOISE_N + x1];
        let c = n[y1 * NOISE_N + x0];
        let d = n[y1 * NOISE_N + x1];
        let top = a + (b - a) * tx;
        let bot = c + (d - c) * tx;
        top + (bot - top) * ty
    }

    /// The sea at this instant between ticks, with the hulls as they're drawn this frame
    /// (for anything that stands on a deck, so it rides the same hull you see).
    pub fn sea_frame<'a>(&self, w: &'a World, alpha: f32) -> SeaFrame<'a> {
        let mut sea = w.sea.frame_at_tick(w.tick, alpha);
        sea.hulls = self.hulls.sway();
        sea
    }

    /// Consume sim events into visual effects.
    pub fn absorb(&mut self, events: &[Event]) {
        for e in events {
            self.fx.event(e, self.time);
        }
    }

    pub fn render(&mut self, cv: &mut Canvas, w: &World, alpha: f32, dt: f32) {
        self.time += dt;
        self.alpha = alpha;
        self.sw = cv.w as f32;
        self.sh = cv.h as f32;
        // The same sea the simulation sails on, sampled at this instant between ticks, with
        // every nearby hull riding it under her own weight.
        let mut sea = w.sea.frame_at_tick(w.tick, alpha);
        let eye = if self.cam_init { self.view.eye.xy() } else { w.player_ship().map(|s| s.center()).unwrap_or(self.cam) };
        self.hulls.step(w, &sea, alpha, dt, eye);
        sea.hulls = self.hulls.sway();
        self.update_camera(w, &sea, alpha, dt);
        self.fx.update(dt, &w.terrain);
        if self.walk.as_ref().map(|v| v.under).unwrap_or(false) {
            self.night = w.clock_night(alpha);
            self.render_under(cv, w, alpha);
            return;
        }
        cv.clear_depth();
        self.night = w.clock_night(alpha);
        let fog = self.haze(w);
        self.haze_c = fog;
        self.storm = self.storminess(w);
        // a storm closes the world in: rain and spray hide the horizon
        // (fair weather still has a sea haze: distance goes soft and blue-grey early)
        self.fog_near = 22.0 - 16.0 * self.storm;
        self.fog_far = FAR - 105.0 * self.storm;
        self.sun_k = if self.settings.sun { (1.0 - self.storm * 1.1).clamp(0.0, 1.0) } else { 0.0 };
        // the sun goes down (and the moon comes up) with the dark
        let clear = (1.0 - self.storm * 1.1).clamp(0.0, 1.0);
        self.sun_k *= 1.0 - smoothstep(0.0, 0.75, self.night);
        self.moon_k = smoothstep(0.45, 0.95, self.night) * clear;
        let prof = std::env::var("SG_PROF").is_ok();
        let t0 = std::time::Instant::now();
        let lap = |t: &mut f64| {
            let n = t0.elapsed().as_secs_f64() * 1000.0;
            let d = n - *t;
            *t = n;
            d
        };
        let mut t = 0.0;
        self.terrain(cv, w, &sea, fog);
        let waves = self.wave_prepare(cv, w, &sea);
        let a = lap(&mut t);
        self.land(cv, w, fog);
        if let Some(m) = &waves {
            self.wave_draw(cv, m);
        }
        let b = lap(&mut t);
        self.objects(cv, w, &sea, alpha);
        self.fx.draw_balls(cv, &self.view, w, alpha, self.time);
        self.fx.draw_top(cv, &self.view, self.time);
        let c = lap(&mut t);
        cv.depth = None;
        self.weather(cv, w);
        self.grade(cv);
        self.atmosphere(cv);
        let d = lap(&mut t);
        if prof {
            eprintln!("sea {a:.1}  land {b:.1}  objects {c:.1}  weather {d:.1} ms");
        }
    }

    // ------------------------------------------------------------------ terrain

    /// Islands as lit meshes over the heightfield, with level of detail by distance.
    fn land(&self, cv: &mut Canvas, w: &World, haze: Color) {
        let cam = &self.view;
        let n = (MAP + 1) as usize;
        let nb = MAP / LAND_BLOCK;
        let light = weather::SUN;
        let ll = light.len();
        let light = light * (1.0 / ll);
        let (sw, sh) = (self.sw, self.sh);
        let ch = |x: i32, y: i32| self.corner_h[y.clamp(0, MAP) as usize * n + x.clamp(0, MAP) as usize];
        let _ = w;
        for by in 0..nb {
            for bx in 0..nb {
                if !self.land_block[(by * nb + bx) as usize] {
                    continue;
                }
                let c = v2(((bx * LAND_BLOCK) as f32) + LAND_BLOCK as f32 * 0.5, ((by * LAND_BLOCK) as f32) + LAND_BLOCK as f32 * 0.5);
                let d = cam.depth(v3(c.x, c.y, 0.5));
                if d < -8.0 || d > FAR {
                    continue;
                }
                // quick reject: the block's bounding corners all off one side of the screen
                let pts: Vec<Vec2> = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)]
                    .iter()
                    .flat_map(|&(dx, dy)| {
                        let q = c + v2(dx, dy) * (LAND_BLOCK as f32 * 0.5);
                        [cam.to_screen(q, 0.0), cam.to_screen(q, 2.2)]
                    })
                    .collect();
                if d > 2.0 && (pts.iter().all(|p| p.x < 0.0) || pts.iter().all(|p| p.x > sw) || pts.iter().all(|p| p.y < 0.0) || pts.iter().all(|p| p.y > sh)) {
                    continue;
                }
                let step = if d < 40.0 {
                    1
                } else if d < 80.0 {
                    2
                } else {
                    4
                };
                // every corner of the block once: where it is, how far, and its color, lit by
                // the slope round it and hazed by its own distance (smooth-shaded, so hills
                // read as rounded and the haze has no seams between blocks)
                let nv = (LAND_BLOCK / step + 1) as usize;
                let zz = |x: i32, y: i32| ch(x, y).max(-0.3) * LAND_Z;
                let mut vd = [0.0f32; 81];
                let mut vs = [Vec2::ZERO; 81];
                let mut vc = [0u32; 81];
                let mut vland = [false; 81];
                for j in 0..nv {
                    for i in 0..nv {
                        let (x, y) = (bx * LAND_BLOCK + i as i32 * step, by * LAND_BLOCK + j as i32 * step);
                        let k = j * nv + i;
                        let h = ch(x, y);
                        vland[k] = h > -0.03;
                        let wp = v3(x as f32, y as f32, h.max(-0.3) * LAND_Z);
                        let dz = cam.depth(wp);
                        vd[k] = dz;
                        if dz <= cam.near {
                            continue;
                        }
                        vs[k] = cam.to_screen3(wp);
                        let gx = (zz(x + step, y) - zz(x - step, y)) * 0.5 / step as f32;
                        let gy = (zz(x, y + step) - zz(x, y - step)) * 0.5 / step as f32;
                        let nrm = v3(-gx, -gy, 1.0);
                        let lit = (nrm.dot(light) / nrm.len()).max(0.0);
                        let base = self.land_col[(y.clamp(0, MAP - 1) * MAP + x.clamp(0, MAP - 1)) as usize];
                        // a little patchiness, fixed to the ground
                        let n = sg_engine::math::hash01(x, y, 0x1a4d) - 0.5;
                        let col = shade(base, (0.5 + 0.72 * lit) * (1.0 + n * 0.09));
                        vc[k] = mix(col, haze, smoothstep(30.0, FAR, dz));
                    }
                }
                for j in 0..nv - 1 {
                    for i in 0..nv - 1 {
                        let ids = [j * nv + i, j * nv + i + 1, (j + 1) * nv + i + 1, (j + 1) * nv + i];
                        if !ids.iter().any(|&k| vland[k]) || !ids.iter().all(|&k| vd[k] > cam.near) {
                            continue;
                        }
                        let sp = ids.map(|k| vs[k]);
                        let dz = ids.map(|k| vd[k]);
                        let cc = ids.map(|k| vc[k]);
                        cv.tri_depth_shaded([sp[0], sp[1], sp[2]], [dz[0], dz[1], dz[2]], [cc[0], cc[1], cc[2]]);
                        cv.tri_depth_shaded([sp[0], sp[2], sp[3]], [dz[0], dz[2], dz[3]], [cc[0], cc[2], cc[3]]);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ objects

    fn on_screen(&self, p: Vec2, margin: f32) -> bool {
        self.view.visible(v3(p.x, p.y, 0.5), margin, self.sw, self.sh)
    }

    /// Height of the ground a prop stands on, as drawn.
    /// You, your gangplank, and OSRS-style markers on the person-sized tiles round you.
    fn draw_walk(r: &mut r3::R3, wv: &WalkView, time: f32) {
        if let Some((a, b)) = wv.plank {
            let d = (b - a).xy();
            let side = v2(-d.y, d.x).norm() * 0.06;
            let s3 = v3(side.x, side.y, 0.0);
            let lo = v3(0.0, 0.0, -0.015);
            r.block([a - s3 + lo, b - s3 + lo, b + s3 + lo, a + s3 + lo, a - s3, b - s3, b + s3, a + s3], 0x7a5a36, 0x9a7448);
        }
        // grass tufts: three blades each, swaying
        for &(p, lean) in &wv.grass {
            for k in 0..3 {
                let a = lean * 6.0 + k as f32 * 2.1;
                let o = v2(a.cos(), a.sin()) * 0.012;
                let sway = (time * 1.7 + lean * 9.0 + k as f32).sin() * 0.008;
                let base = p + v3(o.x, o.y, 0.0);
                let tip = base + v3(o.x * 1.6 + sway, o.y * 1.6, 0.045 + 0.02 * k as f32);
                let side = v3(-o.y, o.x, 0.0) * 0.5;
                r.tri(base - side, base + side, tip, [0x4f8f3a, 0x5fa045, 0x467f33][k]);
            }
        }
        let step = crate::walk::STEP;
        for m in &wv.tiles {
            let t = m.tile;
            let (col, inset) = if t == wv.here {
                (0x7ff0ff, 0.012)
            } else if Some(t) == wv.next {
                (0xffe070, 0.012)
            } else {
                (0x2c3a40, 0.0)
            };
            let mid = v2((t.0 as f32 + 0.5) * step, (t.1 as f32 + 0.5) * step);
            // pulled in toward the middle by `inset`, and lifted a hair so the ground can't
            // swallow the line where it bends between two of our points
            let pt = |p: Vec3| {
                let d = p.xy() - mid;
                let shrink = 1.0 - inset / (step * 0.5);
                Vec3::from2(mid + d * shrink, p.z + 0.004)
            };
            let n = m.ring.len();
            for k in 0..n {
                r.line_over(pt(m.ring[k]), pt(m.ring[(k + 1) % n]), col);
            }
        }
        if wv.swimming {
            underwater::draw_swimmer(r, wv.pos, wv.facing, wv.phase, wv.under, time);
            // rings spreading round you on the surface
            if !wv.under {
                for k in 0..2 {
                    let ph = (time * 0.6 + k as f32 * 0.5).fract();
                    r.disc(Vec3::from2(wv.pos.xy(), 0.012), 0.05 + 0.12 * ph, 0.05 + 0.12 * ph, v2(1.0, 0.0), 0xe8f4f4, (90.0 * (1.0 - ph)) as u32);
                }
            }
        } else {
            models::draw_walker(r, wv.pos, wv.facing, 0x24508f, 0x2f6fd0, true, wv.phase, wv.moving.min(2.0), time);
            if wv.headdress {
                monsters::draw_headdress(r, wv.pos, wv.facing, time);
            }
        }
        if wv.chopping {
            // the axe, rising and falling
            let swing = (time * 7.0).sin() * 0.5 + 0.5;
            let fwd = angle_vec(wv.facing);
            let side = v2(-fwd.y, fwd.x);
            let hand = wv.pos.xy() + fwd * 0.05 + side * 0.03;
            let grip = Vec3::from2(hand, wv.pos.z + 0.1 + swing * 0.06);
            let head = grip + Vec3::from2(fwd * (0.06 + 0.04 * (1.0 - swing)), 0.06 * swing);
            r.pole(grip, head, 0.006, 0x7a5434);
            r.ball(head, 0.014, 0x8a8a84);
        }
    }

    fn ground_z(w: &World, p: Vec2) -> f32 {
        w.terrain.height_at(p).max(0.0) * LAND_Z
    }

    fn objects(&mut self, cv: &mut Canvas, w: &World, sea: &SeaFrame, alpha: f32) {
        enum D<'a> {
            Prop(usize),
            Ship(&'a Ship, ShipPose),
            Wreck(usize),
            Crate(usize),
            CoveFlag(usize),
            /// A piece of a hub town (hub, piece), and someone about the town (hub, person).
            Town(usize, usize),
            Folk(usize, usize),
        }
        let cam = self.view;
        let depth = |p: Vec2, z: f32| cam.depth(v3(p.x, p.y, z));
        let eye = cam.eye.xy();
        // in view, or close enough to reach into it
        let near_or_seen = |p: Vec2, reach: f32, margin: f32| p.dist(eye) < reach + 1.0 || self.on_screen(p, margin);
        let mut list: Vec<(f32, D)> = Vec::new();
        let margin = 60.0;
        for (i, p) in w.terrain.props.iter().enumerate() {
            let d = depth(p.pos, 0.5);
            let reach = match p.kind {
                PropKind::House { w, d, .. } | PropKind::Store { w, d, .. } => (w + d) * 0.5 + 0.3,
                PropKind::Pier { len, .. } => len + 0.5,
                PropKind::Lighthouse => 1.0,
                _ => 0.8,
            };
            if d > FAR * 0.7 || d < -reach || !near_or_seen(p.pos, reach, margin) {
                continue;
            }
            list.push((d, D::Prop(i)));
        }
        // the hubs' towns and yards, and the Cove's stock and privateer hulls they show
        let mut cove: Vec<Option<crate::cove::CoveView>> = vec![None; w.terrain.towns.len()];
        for (k, town) in w.terrain.towns.iter().enumerate() {
            let Some(&isl) = w.terrain.hubs.get(k) else { continue };
            if w.terrain.islands[isl].center.dist(eye) > w.terrain.islands[isl].radius + FAR * 0.7 {
                continue;
            }
            for (i, pc) in town.pieces.iter().enumerate() {
                let reach = match pc.kind {
                    crate::cove::PieceKind::Slip(_) => 2.2,
                    crate::cove::PieceKind::Warehouse { w, .. } => w * 0.6 + 0.3,
                    crate::cove::PieceKind::Crane => 1.2,
                    crate::cove::PieceKind::YardGround => 2.5,
                    crate::cove::PieceKind::Bay(_) | crate::cove::PieceKind::SawPit => 0.9,
                    _ => 0.6,
                };
                let d = depth(pc.pos, 0.3);
                if d > FAR * 0.6 || d < -reach || !near_or_seen(pc.pos, reach, margin) {
                    continue;
                }
                list.push((d, D::Town(k, i)));
            }
            for (i, f) in town.folk.iter().enumerate() {
                let (p, _, _) = f.at(self.time);
                let d = depth(p, 0.1);
                if d < 30.0 && d > -0.3 && near_or_seen(p, 0.3, margin) {
                    list.push((d, D::Folk(k, i)));
                }
            }
            cove[k] = Some((w.cove_stock(k), w.cove_hulls(k)));
        }
        for (i, isl) in w.terrain.islands.iter().enumerate() {
            if matches!(isl.owner, Owner::Player | Owner::Npc(_)) && near_or_seen(isl.center, 2.0, margin) {
                list.push((depth(isl.center, 0.5), D::CoveFlag(i)));
            }
        }
        for s in &w.ships {
            if !s.alive || !w.visible(s) {
                continue;
            }
            let pose = ship_pose(s, alpha);
            // the glass looks out past your own ship when you're aboard her
            if self.glass.is_some() && s.id == w.player && pose.pos.dist(eye) < s.spec().length {
                continue;
            }
            let reach = s.spec().length * 0.6 + 1.2;
            if near_or_seen(pose.pos, reach, margin + s.spec().length * 30.0) {
                list.push((depth(pose.pos, 0.5), D::Ship(s, pose)));
            }
        }
        for (i, wr) in w.wrecks.iter().enumerate() {
            if near_or_seen(wr.pos, 1.5, margin) {
                list.push((depth(wr.pos, 0.2), D::Wreck(i)));
            }
        }
        for (i, c) in w.crates.iter().enumerate() {
            if near_or_seen(c.pos, 0.5, margin) {
                list.push((depth(c.pos, 0.1), D::Crate(i)));
            }
        }
        let shoals: Vec<usize> = (0..w.fishery.spots.len()).filter(|&i| near_or_seen(w.fishery.spots[i].pos, 4.0, margin)).collect();
        // far to near, so see-through things (sinking hulls, foam) blend over what's behind
        list.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

        // ground-level effects (wakes, splash rings) go under everything
        self.fx.draw_ground(cv, &cam, self.time);

        let time = self.time;
        cv.depth = None;
        let mut r = r3::R3::new(cv, &cam, (self.haze_c, self.fog_near, self.fog_far));
        for (_, item) in &list {
            match item {
                D::Prop(i) => {
                    let p = &w.terrain.props[*i];
                    let gz = match p.kind {
                        PropKind::Pier { .. } | PropKind::Buoy { .. } => 0.0,
                        _ => Self::ground_z(w, p.pos),
                    };
                    if w.terrain.cleared(*i) {
                        // cleared for the town's yard and stalls (or a house the hubs no longer have)
                    } else if w.land.felled(*i) && w.giants.uprooted.contains(i) {
                        monsters::draw_pit(&mut r, p.pos, gz);
                    } else if w.land.felled(*i) {
                        models::draw_stump(&mut r, p.pos, gz);
                    } else {
                        models::draw_prop(&mut r, p, gz, time);
                        if let Some(f) = w.land.fruit.get(i) {
                            if p.pos.dist(eye) < 24.0 {
                                models::draw_fruit(&mut r, p, gz, f.fruit, f.left);
                            }
                        }
                        if let Some(o) = w.land.veins.get(i) {
                            if p.pos.dist(eye) < 24.0 && !w.land.spent(*i) {
                                models::draw_vein(&mut r, p, gz, o.def().color);
                            }
                        }
                    }
                }
                D::Ship(s, pose) => {
                    let helmsman = self.walk.as_ref().and_then(|v| v.ship) != Some(s.id);
                    models::draw_ship(&mut r, s, *pose, w, sea, time, helmsman);
                    // by night, a lantern at her stern and one at the masthead
                    if self.night > 0.25 && s.sinking.is_none() && pose.pos.dist(eye) < 90.0 {
                        let f = models::Frame::of(s, *pose, sea);
                        let m = models::model(s.kind);
                        let k = smoothstep(0.25, 0.7, self.night);
                        let flick = 0.85 + 0.15 * (time * 7.0 + s.id as f32).sin();
                        // (not your own from the helm: it'd hang right in your eyes)
                        if !(self.mode == CamMode::Deck && s.id == w.player) {
                            let stern = f.p(-m.l * 0.5 + 0.06, 0.0, m.hd + 0.3);
                            r.ball(stern, 0.05, 0xffe8a0);
                            r.glow(stern, 0.3, 0xffc860, 0.22 * k * flick);
                        }
                        if let Some(&(u, h, _)) = m.masts.first() {
                            let top = f.p(u, 0.0, m.hd + h * 0.95);
                            r.ball(top, 0.035, 0xfff0c0);
                            r.glow(top, 0.16, 0xffd080, 0.14 * k);
                        }
                    }
                    if s.alive && s.sinking.is_none() {
                        self.fx.emit_wake(s, *pose, w, time);
                        if let Some(sw) = sea.sway(s.id) {
                            let half = s.spec().length * 0.4;
                            let slam = self.hulls.slam(s.id, half);
                            if slam > 0.12 {
                                let bow_z = models::Frame::of(s, *pose, sea).p(half, 0.0, 0.0).z.max(sw.heave);
                                self.fx.emit_slam(s, *pose, slam, bow_z, w.sea.wind.vec());
                            }
                        }
                        self.fx.emit_damage(s, *pose);
                    }
                }
                D::Wreck(i) => models::draw_wreck(&mut r, &w.wrecks[*i], time),
                D::Crate(i) => models::draw_crate(&mut r, &w.crates[*i], time),
                D::Town(k, i) => {
                    let pc = &w.terrain.towns[*k].pieces[*i];
                    let gz = Self::ground_z(w, pc.pos);
                    let (stock, hulls) = cove[*k].as_ref().map(|c| (&c.0[..], &c.1[..])).unwrap_or((&[], &[]));
                    let (fill, hull) = match pc.kind {
                        crate::cove::PieceKind::Bay(s) => (crate::cove::bay_fill(stock, s), None),
                        crate::cove::PieceKind::Warehouse { .. } => (crate::cove::overall_fill(stock), None),
                        crate::cove::PieceKind::Slip(n) => (0.0, hulls.get(n as usize).copied()),
                        _ => (0.0, None),
                    };
                    models::draw_piece(&mut r, pc, gz, fill, hull, self.night, time);
                }
                D::Folk(k, i) => {
                    let f = &w.terrain.towns[*k].folk[*i];
                    let (p, face, moving) = f.at(time);
                    let gz = Self::ground_z(w, p);
                    // yard hands swing a mallet at each end; everyone else just walks
                    let (phase, mv) = if moving {
                        (time * 7.0, 1.0)
                    } else if f.worker {
                        ((time * 3.0 + *i as f32).sin().max(0.0) * 2.0, 0.0)
                    } else {
                        (0.0, 0.0)
                    };
                    models::draw_walker(&mut r, Vec3::from2(p, gz), face, f.coat, f.sash, false, phase, mv, time);
                }
                D::CoveFlag(i) => {
                    let isl = &w.terrain.islands[*i];
                    let (col, fort) = match isl.owner {
                        Owner::Player => (Faction::Player.color(), false),
                        Owner::Npc(k) => (crate::terrain::NPC_CREWS[k as usize].1, true),
                        _ => (0xffffff, false),
                    };
                    let gz = Self::ground_z(w, isl.center);
                    if isl.owner == Owner::Player && w.afterlife.contested(*i) {
                        models::draw_contested_cove(&mut r, isl.center, gz, w.sea.wind.vec(), time);
                    } else {
                        models::draw_cove(&mut r, isl.center, gz, col, fort, w.sea.wind.vec(), time);
                    }
                }
            }
        }
        // each hub's slipway, the hull on it, and the shipwright
        for (k, h) in w.terrain.harbors.iter().enumerate() {
            if h.slip.dist(eye) > 40.0 {
                continue;
            }
            let gz = Self::ground_z(w, h.slip);
            let build = w.project(k).map(|p| (p.kind, p.progress()));
            models::draw_slip(&mut r, h.slip, gz, h.slip_facing.angle(), build, time);
            let face = h.slip - h.wright;
            models::draw_walker(&mut r, Vec3::from2(h.wright, Self::ground_z(w, h.wright)), face.x.atan2(-face.y), 0x6a5038, 0xb08850, false, 0.0, 0.0, time);
        }
        // pirate bands' hulls building on their home beaches, with a couple of them at work
        for b in &w.bands {
            let Some(bd) = &b.build else { continue };
            if bd.site.dist(eye) > 40.0 {
                continue;
            }
            let gz = Self::ground_z(w, bd.site);
            models::draw_slip(&mut r, bd.site, gz, bd.angle, Some((bd.kind, bd.progress(w.tick))), time);
            let side = sg_engine::math::v2(-bd.out.y, bd.out.x);
            for (k, sgn) in [(0u32, 1.0f32), (1, -1.0)] {
                let at = bd.site + side * (sgn * (bd.kind.spec().beam * 0.5 + 0.5)) - bd.out * (0.4 * k as f32);
                let face = bd.site - at;
                let swing = (time * 3.0 + k as f32 * 1.7).sin().max(0.0);
                models::draw_walker(&mut r, Vec3::from2(at, Self::ground_z(w, at)), face.x.atan2(-face.y), 0x5a1c1c, b.color, false, swing * 2.0, 0.0, time);
            }
        }
        // cancelled hulls swept off their slips: the swell rolls in, takes the lot, and she
        // tumbles out to sea and goes under
        for sw in &w.swept {
            if sw.at.dist(eye) > 50.0 {
                continue;
            }
            let t = sw.t(w.tick, alpha);
            let surge = crate::pirates::Swept::surge(t);
            let side = sg_engine::math::v2(-sw.out.y, sw.out.x);
            // the crest racing up the beach
            if t < 0.45 {
                let front = sw.at + sw.out * (6.0 * (1.0 - surge));
                let fade = 1.0 - smoothstep(0.25, 0.45, t);
                for k in -6..=6 {
                    let p = front + side * (k as f32 * 0.45) + sw.out * ((k as f32 * 1.3 + time * 5.0).sin() * 0.15);
                    let z = Self::ground_z(w, p) + 0.12 + 0.25 * surge;
                    r.glow(Vec3::from2(p, z), 0.32, 0xf4fbff, 0.75 * fade);
                    r.glow(Vec3::from2(p - sw.out * 0.3, z - 0.1), 0.25, 0x9fd4e8, 0.5 * fade);
                }
            }
            let (p, ang, afloat, sink) = sw.pose(t);
            let land = Self::ground_z(w, sw.at);
            let bob = (time * 4.0).sin() * 0.05 * afloat;
            let gz = land * (1.0 - afloat) + bob - sink;
            if sink < 1.3 {
                models::draw_slip(&mut r, p, gz, ang, Some((sw.kind, sw.progress)), time);
            }
            // foam round her as she goes, and bubbles where she went down
            for k in 0..6 {
                let a = k as f32 / 6.0 * std::f32::consts::TAU + time * 2.0;
                let rr = sw.kind.spec().length * 0.5 + 0.2 + sink * 0.4;
                let q = p + sg_engine::math::v2(a.cos(), a.sin()) * rr;
                r.glow(Vec3::from2(q, 0.05), 0.2 + 0.1 * sink, 0xeaf6fa, 0.5 * afloat.max(surge * 0.5));
            }
            if sink > 0.3 {
                for k in 0..5 {
                    let ph = (time * 1.3 + k as f32 * 0.37).fract();
                    let q = p + side * ((k as f32 - 2.0) * 0.3);
                    r.glow(Vec3::from2(q, ph * 0.4), 0.06 + ph * 0.05, 0xffffff, 0.7 * (1.0 - ph));
                }
            }
        }
        // pirate crews walking aboard (and rowing out from their island)
        for m in &w.musters {
            let Some(s) = w.ship(m.ship) else { continue };
            let ship_at = ship_pose(s, alpha).pos;
            if ship_at.dist(eye) > 40.0 {
                continue;
            }
            let t = (w.tick.saturating_sub(m.start)) as f32 + alpha;
            for k in 0..m.n.min(crate::pirates::MUSTER_SHOWN) {
                let Some((p, rowing, head)) = m.man(k, t, ship_at) else { continue };
                if rowing {
                    models::draw_rowboat(&mut r, p, 0.0, head);
                } else {
                    let gz = Self::ground_z(w, p).max(crate::terrain::PIER_Z);
                    models::draw_walker(&mut r, Vec3::from2(p, gz), head, 0x5a1c1c, 0x8a1c1c, k == 0, time * 9.0 + k as f32, 1.0, time);
                }
            }
        }
        // your hands at work ashore
        crew::draw_ashore(&mut r, w, alpha, time, |p| Self::ground_z(w, p));
        // the kraken, wrapped round its ship
        if let Some(k) = &w.kraken {
            match w.ship(k.target).filter(|s| s.alive) {
                Some(s) => {
                    let pose = ship_pose(s, alpha);
                    let f = models::Frame::of(s, pose, sea);
                    monsters::draw_kraken(&mut r, &f, sea, s.kind, k.reach(), k.second(), k.side, k.offset, time, k.dead());
                }
                // its prey has gone down: it sinks back where she was
                None => {
                    let f = models::Frame::flat(Vec3::from2(k.at, 0.0), 0.0);
                    monsters::draw_kraken(&mut r, &f, sea, crate::ship::HullKind::Sloop, k.reach(), k.second(), k.side, k.offset, time, k.dead());
                }
            }
        }
        // shoals, gulls wheeling over them
        for &i in &shoals {
            fishing::draw_shoal(&mut r, sea, &w.fishery.spots[i], time, w.tick as f32 + alpha);
        }
        // the sea serpent, hunting
        if let Some(sp) = &w.serpent {
            if sp.pos.dist(eye) < FAR {
                let prey = w.ship(sp.target).filter(|s| s.alive).map(|s| ship_pose(s, alpha).pos);
                monsters::draw_serpent(&mut r, sp, prey, sea, alpha, time);
            }
        }
        // blood in the water
        for s in &w.blood.slicks {
            if s.pos.dist(eye) < FAR * 0.6 {
                monsters::draw_slick(&mut r, s, sea, w.tick as f32 + alpha);
            }
        }
        // the Megalodon
        if let Some(m) = &w.megs.beast {
            if m.pos.dist(eye) < FAR {
                monsters::draw_megalodon(&mut r, m, sea, alpha, time);
            }
        }
        // the ghost ship, out of the mist
        if let Some(g) = &w.ghost.ship {
            if g.pos.dist(eye) < FAR {
                monsters::draw_ghost_ship(&mut r, g, w, sea, alpha, time);
            }
        }
        // whales, dolphins and sharks
        for c in &w.sealife {
            if c.pos.dist(eye) < FAR * 0.6 && cam.depth(Vec3::from2(c.pos, 0.0)) > -4.0 {
                models::draw_creature(&mut r, c, sea, alpha, time);
            }
        }
        // branches, stones, grass and berry bushes near you (bushes stay, picked or not)
        for f in &w.land.forage {
            let show = f.gone_until.is_none() || matches!(f.thing, crate::forage::Thing::Berries | crate::forage::Thing::Limes);
            if show && f.pos.dist(eye) < 14.0 && cam.depth(Vec3::from2(f.pos, 0.0)) > 0.0 {
                models::draw_forage(&mut r, f, Self::ground_z(w, f.pos));
            }
        }
        // your thrown spears, standing where they stuck in the ground
        for d in &w.land.dropped {
            if d.pos.dist(eye) < 14.0 && cam.depth(Vec3::from2(d.pos, 0.0)) > 0.0 {
                let gz = Self::ground_z(w, d.pos);
                let lean = angle_vec((d.pos.x * 37.0 + d.pos.y * 91.0).sin() * 6.0) * 0.05;
                let foot = Vec3::from2(d.pos, gz - 0.01);
                let butt = Vec3::from2(d.pos + lean, gz + 0.16);
                r.pole(foot, butt, 0.0055, 0xb89a68);
                // the lashing just above the buried head
                r.ball(Vec3::from2(d.pos + lean * 0.12, gz + 0.02), 0.008, 0x6a8a3a);
            }
        }
        // wild animals, sliding between ticks
        for a in &w.land.animals {
            if a.dead_until.is_some() || a.pos.dist(eye) > 22.0 || cam.depth(Vec3::from2(a.pos, 0.0)) < 0.0 {
                continue;
            }
            let p = a.prev + (a.pos - a.prev) * alpha;
            let moving = a.prev.dist(a.pos) > 0.001;
            models::draw_animal(&mut r, a.kind, Vec3::from2(p, Self::ground_z(w, p)), a.heading, time * 14.0, moving);
        }
        // the Cyclops's boulders, the giant itself, and whatever it has in the air
        for b in &w.giants.boulders {
            if b.pos.dist(eye) < 40.0 && cam.depth(Vec3::from2(b.pos, 0.0)) > -1.0 {
                monsters::draw_boulder(&mut r, b, Self::ground_z(w, b.pos));
            }
        }
        if let Some(c) = &w.giants.cyclops {
            if c.pos.dist(eye) < 60.0 {
                let p = c.prev + (c.pos - c.prev) * alpha;
                let moving = c.prev.dist(c.pos) > 0.001;
                let tree = match c.held {
                    Some(crate::monsters::cyclops::Held::Tree(i)) => Some(w.terrain.props[i].kind),
                    _ => None,
                };
                monsters::draw_cyclops(&mut r, c, Vec3::from2(p, Self::ground_z(w, p)), c.heading, moving, tree, time);
            }
        }
        for m in &w.giants.missiles {
            let (p, _) = m.at(alpha);
            let tree = match m.what {
                crate::monsters::cyclops::Held::Tree(i) => Some(w.terrain.props[i].kind),
                _ => None,
            };
            monsters::draw_missile(&mut r, m, Self::ground_z(w, m.to), Self::ground_z(w, p), tree, alpha, time);
        }
        // farm plots
        for p in &w.land.plots {
            if p.pos.dist(eye) < 30.0 {
                models::draw_plot(&mut r, p.pos, Self::ground_z(w, p.pos), p.growth(w.tick), p.compost);
            }
        }
        // crafting stations: the Crown's by every store, and any you put up
        for st in &w.workshops.sites {
            if st.pos.dist(eye) < 30.0 && cam.depth(Vec3::from2(st.pos, 0.0)) > -1.0 {
                models::draw_station(&mut r, st.station, st.pos, Self::ground_z(w, st.pos), time);
            }
        }
        // the fields on your coves
        for h in &w.estate.holdings {
            for f in &h.fields {
                if f.pos.dist(eye) < 60.0 {
                    models::draw_field(&mut r, f.pos, Self::ground_z(w, f.pos), f.growth(w.tick), f.crop.color(), f.rotting(w.tick));
                }
            }
        }
        // your boat on the beach while you're ashore
        if let Some(l) = self.walk.as_ref().and_then(|v| v.landing) {
            let isl = w.terrain.island_at(l).map(|i| w.terrain.islands[i].center).unwrap_or(l);
            let d = isl - l;
            models::draw_rowboat(&mut r, l, Self::ground_z(w, l).max(0.0), d.x.atan2(-d.y));
        }
        // (looking through the glass you don't see yourself)
        if let Some(wv) = self.walk.as_ref().filter(|_| self.glass.is_none()) {
            Self::draw_walk(&mut r, wv, time);
        }
        drop(r);
        cv.depth = None;
        // name plates and bars on top (nearest ships first so they keep their spot); on deck,
        // your own ship needs no label
        let own = if self.mode == CamMode::Deck { w.player_ship().map(|s| s.id) } else { None };
        self.plates.clear();
        for (_, d) in list.iter().rev() {
            if let D::Ship(s, pose) = d {
                if Some(s.id) != own {
                    self.plates.push((s.id, *pose));
                }
            }
        }
    }

    /// Name plates and floating numbers, on the HUD layer (so their text stays chunky).
    pub fn labels(&self, ui: &mut Canvas, w: &World) {
        let cam = self.view_for(ui.w);
        let mut taken = Vec::new();
        for (id, pose) in &self.plates {
            if let Some(s) = w.ship(*id) {
                hud::ship_plate(ui, &cam, s, *pose, w, &mut taken);
            }
        }
        self.sign_labels(ui, &cam, w, &mut taken);
        self.fx.draw_texts(ui, &cam);
    }

    /// The names on the hubs' signs and fingerposts, close up: what each board says.
    fn sign_labels(&self, ui: &mut Canvas, cam: &Camera, w: &World, taken: &mut Vec<(i32, i32, i32, i32)>) {
        const NEAR: f32 = 6.0;
        const FADE: f32 = 8.0;
        let eye = cam.eye.xy();
        for (k, town) in w.terrain.towns.iter().enumerate() {
            let Some(&isl) = w.terrain.hubs.get(k) else { continue };
            if w.terrain.islands[isl].center.dist(eye) > w.terrain.islands[isl].radius + FADE {
                continue;
            }
            for pc in &town.pieces {
                if pc.pos.dist(eye) > FADE {
                    continue;
                }
                let gz = Self::ground_z(w, pc.pos);
                for (at, place, post) in models::sign_spots(pc, gz) {
                    let d = at.xy().dist(eye);
                    if d > FADE || cam.depth(at) < cam.near {
                        continue;
                    }
                    let s = cam.to_screen3(at);
                    // a fingerpost's arm reads with the way it points
                    let t = match post.map(|p| cam.to_screen3(p)) {
                        Some(b) if s.x < b.x => format!("< {}", place.name()),
                        Some(_) => format!("{} >", place.name()),
                        None => place.name().to_string(),
                    };
                    let t = &t;
                    let tw = sg_engine::font::width(t);
                    let (x, y) = (s.x as i32 - tw / 2, s.y as i32 - 10);
                    if taken.iter().any(|&(ax, ay, aw, ah)| x < ax + aw && ax < x + tw && y < ay + ah && ay < y + 9) {
                        continue;
                    }
                    taken.push((x, y, tw, 9));
                    let col = if d < NEAR { place.color() } else { shade(place.color(), 0.7) };
                    ui.text_sh(x, y, t, col);
                }
            }
        }
    }
}

/// Lay the ground's zone (marsh, meadow, woods, heath, ash, snow...) over a land color,
/// blended between the four nearest tiles so zone edges stay soft.
pub fn zone_ground(t: &crate::terrain::Terrain, p: Vec2, base: Color) -> Color {
    use crate::landscape::Zone;
    let fx = p.x - 0.5;
    let fy = p.y - 0.5;
    let (x0, y0) = (fx.floor() as i32, fy.floor() as i32);
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let at = |x: i32, y: i32| -> Color {
        if !crate::terrain::in_bounds(x, y) {
            return base;
        }
        let i = crate::terrain::idx(x, y);
        let biome = crate::atlas::Biome::from_u8(t.biome[i]);
        let (col, k) = Zone::from_u8(t.zone[i]).tint(biome);
        if k <= 0.0 {
            base
        } else {
            mix(base, col, k)
        }
    };
    let top = mix(at(x0, y0), at(x0 + 1, y0), tx);
    let bot = mix(at(x0, y0 + 1), at(x0 + 1, y0 + 1), tx);
    mix(top, bot, ty)
}

/// Ground colors by biome: (wet sand, dry sand, low green, high green, uplands, rock).
pub fn palette(biome: u8) -> (Color, Color, Color, Color, Color, Color) {
    match biome {
        1 => (0xd8c48a, 0xf0e2b4, 0x64a046, 0x478c38, 0x2c6e2e, 0x8b8270), // tropical
        2 => (0xa8a08a, 0xc4bca6, 0x6a8a5a, 0x4f7048, 0x3a5a40, 0xc8ccd0), // boreal
        3 => (0x34302e, 0x4a4440, 0x5a7a3a, 0x4a6a30, 0x3a4a2a, 0x4a3a36), // volcanic
        4 => (0xd8c898, 0xece0b8, 0xb8b070, 0xa09a60, 0x8a8450, 0xe0dcd0), // arid / guano
        crate::terrain::BIOME_BREAKERS => (0x2e3236, 0x3a3e42, 0x3a3e42, 0x3a3e42, 0x2a2e32, 0x2a2e32),
        _ => (0xc4ad78, 0xdcc892, 0x72964a, 0x648c44, 0x426a34, 0x857e6e), // temperate
    }
}
