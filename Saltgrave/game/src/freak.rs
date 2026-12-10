//! Freak weather: the things the sea does without warning.
//!
//! - **Whirlpools** open in open water, spin up, and drag anything afloat round and in
//!   toward the eye. Out at the rim a ship under full sail can claw her way out; caught near
//!   the eye she's spun about, her hull wrenched, until the pool tires and lets her go.
//! - **White squalls** are sudden local wind spikes: a dark patch of water racing downwind
//!   that hits with four or five Beaufort steps more than the wind around it, tears canvas,
//!   lays ships over, and is gone in a minute or two.
//! - **Rogue waves** are lone walls of water two or three times the height of the sea around
//!   them, rolling in downwind with a hole in front of them. Taken bow-on, a ship climbs it
//!   and slams down into the trough; caught beam-on she's knocked flat: planks stove in,
//!   canvas torn and hands swept over the side, and she may be rolled clean over: a
//!   **capsize**. Beam-on that's a real chance (more in a small, tender hull, under a press of
//!   canvas, or already holed); bow- or stern-on it almost never happens. A capsized ship
//!   founders like any other ship that goes down (see `World::sink`): her captain gets away in
//!   the longboat, and a longboat rolled over is death (see `respawn.rs`).
//!
//! The captains react: an AI captain (and your mate, when you've left the wheel) brings her
//! bow round into a rogue wave they see coming and claws out of a whirlpool under full
//! sail (`World::brace_for_freaks`). At anchor a ship rides it out on her cable; a whirlpool
//! drags her anchor slowly, where it would carry a free ship off. A swimmer over the side is
//! carried too: dragged round a whirlpool and pulled under in its throat, tumbled by a rogue
//! wave breaking over them (unless they dive under it). Grapples part if the sea tears two
//! ships apart, and your own ship is spared while you're ashore or docked (nobody aboard to
//! see to her, and nobody to blame).
//!
//! What they *do* is simulated here on server ticks, deterministic from the world seed (with
//! dice of their own, so they never shift the rest of the simulation's rolls). The shapes
//! they put in the water (the whirlpool's funnel, the rogue wave's crest and trough) are an
//! analytic function of position and time, added to the wave field in `sea`, so a ship rides
//! exactly what the renderer draws. A squall adds to the wind wherever it is (`Sea::force_at`).

use crate::damage::{DamageSource, Hit};
use crate::sea::Sea;
use crate::ship::{Faction, Ship, TILE};
use crate::voyage::Station;
use crate::world::{Event, MsgKind, PlayerState, World, TICK_SECS};
use sg_engine::math::{smoothstep, v2, v3, Dir8, Vec2, Vec3};
use sg_engine::Rng;

/// How fast a rogue wave rolls (world units per second): a long, deep-water wave (~16 units,
/// 160 m crest to crest).
pub const ROGUE_C: f32 = 1.55;
/// Half-width of the rogue's crest (world units).
pub const ROGUE_W: f32 = 1.5;
/// How far ahead of a rogue's crest (world units) a captain sees it coming and brings her
/// bow round (~8 ticks at `ROGUE_C`): a nimble hull makes it, a galleon caught beam-on may not.
pub const BRACE_AHEAD: f32 = 7.5;
/// What fraction of a whirlpool's drag a ship riding to her anchor still feels (the anchor drags).
pub const ANCHOR_HOLD: f32 = 0.3;
/// What fraction of a whirlpool's drag a swimmer feels (in world units a tick; a swimmer makes
/// one person tile a tick, so at the rim they can swim out and near the eye they can't).
pub const SWIMMER_DRAG: f32 = 0.22;
/// The id a rogue wave remembers the swimmer by in `Rogue::struck` (no ship has it).
const SWIMMER: u32 = u32::MAX;

/// The chance a rogue wave capsizes a ship it breaks over. `beam` is 0 bow- or stern-on to 1
/// beam-on, `hgt` the wave's height (1 = a typical rogue). A small, tender hull is likelier to
/// go over than a big stiff one; canvas set aloft levers her over; water already in a holed
/// hull makes her loll. Bow-on it's ~1-2%, beam-on ~30-50% for a sloop, more in a longboat.
pub fn capsize_chance(s: &Ship, beam: f32, hgt: f32) -> f32 {
    let beam = beam.clamp(0.0, 1.0);
    let tender = (1.3 / s.spec().stability).clamp(0.5, 1.6);
    let canvas = [0.8, 1.0, 1.3][s.sail.min(2) as usize];
    let holed = 1.0 + 0.6 * (1.0 - s.hull_ratio());
    let lean = 0.015 + 0.33 * beam * beam;
    (lean * hgt.clamp(0.4, 1.6) * tender * canvas * holed).clamp(0.0, 0.85)
}

#[derive(Clone, Debug)]
pub struct Whirlpool {
    pub pos: Vec2,
    pub r: f32,
    /// Depth of the funnel at full strength (world units).
    pub depth: f32,
    /// +1 turns clockwise as seen from above, -1 anticlockwise.
    pub spin: f32,
    pub born: u64,
    pub life: u32,
}

#[derive(Clone, Debug)]
pub struct Rogue {
    /// Where the crest was when it was born, and the way it rolls (unit).
    pub origin: Vec2,
    pub dir: Vec2,
    /// Crest height above mean sea level (world units).
    pub h: f32,
    /// How far the crest runs either side of its middle (world units).
    pub half_len: f32,
    pub born: u64,
    pub life: u32,
    /// Ships it has already broken over.
    pub struck: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Squall {
    pub origin: Vec2,
    /// World units per tick (it races downwind).
    pub vel: Vec2,
    pub r: f32,
    /// Beaufort steps it adds at its heart.
    pub peak: f32,
    pub born: u64,
    pub life: u32,
    /// Ships it has hit (for the "it hits!" message).
    pub hit: Vec<u32>,
}

/// Envelope over a life: ramps up over `up` ticks, fades over the last `down`.
fn envelope(age: f32, life: f32, up: f32, down: f32) -> f32 {
    if age < 0.0 || age > life {
        return 0.0;
    }
    smoothstep(0.0, up, age) * (1.0 - smoothstep(life - down, life, age))
}

impl Whirlpool {
    /// Strength 0..1 at a time (in ticks, may be fractional).
    pub fn k(&self, t: f32) -> f32 {
        envelope(t - self.born as f32, self.life as f32, 60.0, 80.0)
    }
}

impl Rogue {
    pub fn k(&self, t: f32) -> f32 {
        envelope(t - self.born as f32, self.life as f32, 20.0, 30.0)
    }
    /// The middle of the crest at a time (ticks).
    pub fn crest(&self, t: f32) -> Vec2 {
        self.origin + self.dir * (ROGUE_C * TICK_SECS * (t - self.born as f32).max(0.0))
    }
}

impl Squall {
    pub fn k(&self, t: f32) -> f32 {
        envelope(t - self.born as f32, self.life as f32, 12.0, 35.0)
    }
    pub fn pos(&self, t: f32) -> Vec2 {
        self.origin + self.vel * (t - self.born as f32).max(0.0)
    }
    /// How far into the squall a point is, 0..1, at a time.
    pub fn at(&self, p: Vec2, t: f32) -> f32 {
        let k = self.k(t);
        if k <= 0.0 {
            return 0.0;
        }
        k * (1.0 - smoothstep(self.r * 0.55, self.r, p.dist(self.pos(t))))
    }
}

/// What the freak weather adds to the sea surface at a point.
#[derive(Clone, Copy, Debug, Default)]
pub struct Extra {
    /// Height and its gradient (world units).
    pub h: f32,
    pub grad: Vec2,
    /// Broken white water (0..1): the rogue's breaking crest, the whirlpool's churning arms.
    pub foam: f32,
    /// How much darker the water is (0..1): the whirlpool's throat, the hole before a rogue,
    /// a squall's shadow.
    pub dark: f32,
}

/// The freak weather on the sea right now, and the dice that bring it.
#[derive(Clone, Debug)]
pub struct Freaks {
    pub whirlpools: Vec<Whirlpool>,
    pub rogues: Vec<Rogue>,
    pub squalls: Vec<Squall>,
    /// The simulation tick (mirrored from the world each tick, for `Sea::force_at`).
    pub now: u64,
    /// Whether it happens on its own (a setting); the debug summons work either way.
    pub on: bool,
    /// Multiplier on how often (1 = as designed).
    pub rarity: f32,
    /// Multiplier on the chance a rogue wave capsizes a ship (1 = as designed, 0 = never).
    pub capsize: f32,
    pub(crate) rng: Rng,
    /// Fractional drag a whirlpool has put on each ship, until it moves her a tile.
    pub(crate) carry: Vec<(u32, Vec2)>,
}

impl Freaks {
    pub fn new(seed: u64) -> Freaks {
        Freaks {
            whirlpools: Vec::new(),
            rogues: Vec::new(),
            squalls: Vec::new(),
            now: 0,
            on: true,
            rarity: 1.0,
            capsize: 1.0,
            rng: Rng::new(seed ^ 0xf7ea_c5ea),
            carry: Vec::new(),
        }
    }

    pub fn any(&self) -> bool {
        !(self.whirlpools.is_empty() && self.rogues.is_empty() && self.squalls.is_empty())
    }

    /// Extra wind (Beaufort steps) from squalls at a point and time (ticks).
    pub fn squall_force(&self, p: Vec2, t: f32) -> f32 {
        self.squalls.iter().map(|s| s.at(p, t) * s.peak).fold(0.0, f32::max)
    }

    /// How deep in a squall a point is, 0..1.
    pub fn squall_k(&self, p: Vec2, t: f32) -> f32 {
        self.squalls.iter().map(|s| s.at(p, t)).fold(0.0, f32::max)
    }
}

impl Sea {
    /// The freak weather's shapes in the water at a point and time (`t` in seconds), on top of
    /// swell and chop. Cheap when there's none about.
    pub fn extra(&self, p: Vec2, t: f32) -> Extra {
        let fr = &self.freaks;
        let mut e = Extra::default();
        if fr.whirlpools.is_empty() && fr.rogues.is_empty() && fr.squalls.is_empty() {
            return e;
        }
        let tk = t / TICK_SECS;
        for w in &fr.whirlpools {
            let v = p - w.pos;
            let d = v.len();
            if d >= w.r {
                continue;
            }
            let k = w.k(tk);
            if k <= 0.0 {
                continue;
            }
            let x = d / w.r;
            let dd = w.depth * k;
            let out = if d > 1e-4 { v * (1.0 / d) } else { Vec2::ZERO };
            // the funnel: steep in the throat, easing out to the rim
            e.h -= dd * (1.0 - x) * (1.0 - x);
            e.grad += out * (2.0 * dd * (1.0 - x) / w.r);
            // spiral arms of churned water winding in toward the eye, turning with the pool
            let theta = v.y.atan2(v.x);
            let phase = 3.0 * theta * w.spin + 9.0 * x - t * 1.3;
            let ring = (x * 4.0).min(1.0) * (1.0 - x);
            let s = phase.sin();
            e.h += 0.06 * k * ring * s;
            let arm = smoothstep(0.35, 0.95, s) * ring * 1.6;
            let lip = (1.0 - ((x - 0.14) / 0.07).abs()).max(0.0);
            e.foam = e.foam.max((arm.min(1.0) * 0.8 + lip * 0.9) * k);
            e.dark = e.dark.max(k * (1.0 - smoothstep(0.0, 0.45, x)) * 0.85);
        }
        for r in &fr.rogues {
            let k = r.k(tk);
            if k <= 0.0 {
                continue;
            }
            let rel = p - r.crest(tk);
            let u = rel.dot(r.dir);
            if u < -4.0 * ROGUE_W || u > 6.0 * ROGUE_W {
                continue;
            }
            let side = r.dir.perp();
            let v = rel.dot(side);
            if v.abs() > r.half_len * 1.8 {
                continue;
            }
            let lat = (-(v / r.half_len).powi(2) * 1.4).exp();
            let open = smoothstep(0.15, 0.55, self.open_at(p));
            let a = r.h * k * open;
            let w = ROGUE_W;
            let crest = (-(u / w).powi(2)).exp();
            // the hole in the sea that runs ahead of it
            let tw = 1.3 * w;
            let tu = u - 2.1 * w;
            let trough = (-(tu / tw).powi(2)).exp();
            let shape = crest - 0.42 * trough;
            e.h += a * shape * lat;
            let dh_du = a * lat * (crest * (-2.0 * u / (w * w)) - 0.42 * trough * (-2.0 * tu / (tw * tw)));
            let dh_dv = a * shape * lat * (-2.8 * v / (r.half_len * r.half_len));
            e.grad += r.dir * dh_du + side * dh_dv;
            // the crest breaks along its front face; spray blows off the top
            let face = smoothstep(-0.4 * w, 0.1 * w, u) * (1.0 - smoothstep(0.3 * w, 1.0 * w, u));
            e.foam = e.foam.max(((crest * 1.4 - 0.4).max(0.0) * 0.6 + face * crest * 0.9) * lat * k * open);
            e.dark = e.dark.max(trough * lat * k * open * 0.55);
        }
        for s in &fr.squalls {
            e.dark = e.dark.max(s.at(p, tk) * 0.4);
        }
        e
    }
}

impl World {
    /// Freak weather, once a tick (before the wind and sea are advanced).
    pub(crate) fn freak_tick(&mut self) {
        self.sea.freaks.now = self.tick;
        let now = self.tick as f32;
        let fr = &mut self.sea.freaks;
        fr.whirlpools.retain(|w| now < (w.born + w.life as u64) as f32);
        fr.rogues.retain(|r| now < (r.born + r.life as u64) as f32);
        fr.squalls.retain(|s| now < (s.born + s.life as u64) as f32);
        let live: Vec<u32> = self.ships.iter().filter(|s| s.alive).map(|s| s.id).collect();
        self.sea.freaks.carry.retain(|c| live.contains(&c.0));
        if self.sea.freaks.on {
            self.freak_spawn();
        }
        self.whirlpools_on_ships();
        self.squalls_on_ships();
        self.rogues_on_ships();
    }

    /// Where the player is at sea, if they are (freak weather comes to where it'll be seen).
    fn at_sea(&self) -> Option<Vec2> {
        if self.pstate != PlayerState::Sailing {
            return None;
        }
        self.player_ship().filter(|s| s.alive && s.sinking.is_none()).map(|s| s.center())
    }

    /// Ships the freak weather leaves alone: the Crown's, anything already going down, and your
    /// own while you're ashore, docked or taken (nobody aboard her to answer for her).
    fn spared(&self, s: &Ship) -> bool {
        !s.alive || s.sinking.is_some() || s.faction == Faction::Crown || (s.id == self.player && self.pstate != PlayerState::Sailing)
    }

    /// The swimmer off your ship, if there is one: where, and whether they're under.
    fn swimmer(&self) -> Option<(Vec2, bool)> {
        (self.pstate == PlayerState::Sailing && self.voyage.station == Station::Overboard && self.diver.swimming).then_some((self.diver.pos, self.diver.under))
    }

    /// After the sea has moved or spun ship `i`: if she was grappled and it's torn her clear of
    /// the other hull, the grapples part.
    fn tear_grapples(&mut self, i: usize) {
        let Some(other) = self.ships[i].boarding else { return };
        let Some(oi) = self.ship_idx(other) else { return };
        if World::adjacent(&self.ships[i], &self.ships[oi]) {
            return;
        }
        let id = self.ships[i].id;
        self.boardings.retain(|b| !(b.a == id || b.b == id));
        self.ships[i].boarding = None;
        self.ships[oi].boarding = None;
        if id == self.player || other == self.player {
            self.msg("The sea tears the hulls apart and the grapples part!", MsgKind::Warn);
        }
    }

    fn freak_spawn(&mut self) {
        let Some(pc) = self.at_sea() else { return };
        let rarity = self.sea.freaks.rarity;
        let crown = self.terrain.sd_at(pc) < 0.0;
        // whirlpools: out of Crown waters, in open water
        if self.tick % 40 == 7 && !crown && self.sea.freaks.whirlpools.is_empty() {
            let p = 0.012 * rarity;
            if self.sea.freaks.rng.chance(p) {
                self.spawn_whirlpool_near(pc, 16.0, 28.0);
            }
        }
        // squalls: anywhere but the harbors, likelier as the wind rises
        if self.tick % 30 == 11 && self.sea.freaks.squalls.is_empty() {
            let f = self.sea.force;
            let p = (0.008 + 0.022 * smoothstep(3.0, 7.0, f)) * rarity * if crown { 0.4 } else { 1.0 };
            if self.sea.freaks.rng.chance(p) {
                self.spawn_squall_toward(pc);
            }
        }
        // rogue waves: open water, much likelier in a big sea and in storms
        if self.tick % 30 == 23 && !crown && self.sea.freaks.rogues.is_empty() && self.sea.open_at(pc) > 0.45 {
            let f = self.sea.force_at(pc);
            let p = (0.003 + 0.03 * smoothstep(5.0, 10.0, f)) * rarity;
            if self.sea.freaks.rng.chance(p) {
                self.spawn_rogue_toward(pc);
            }
        }
    }

    /// Open a whirlpool somewhere `lo..hi` units from `c`, in open water. True if it found room.
    pub fn spawn_whirlpool_near(&mut self, c: Vec2, lo: f32, hi: f32) -> bool {
        for _ in 0..24 {
            let rng = &mut self.sea.freaks.rng;
            let a = rng.range_f(0.0, std::f32::consts::TAU);
            let d = rng.range_f(lo, hi);
            let r = rng.range_f(7.0, 10.0);
            let p = c + v2(a.cos(), a.sin()) * d;
            if self.whirlpool_room(p, r) {
                self.open_whirlpool(p, r);
                return true;
            }
        }
        false
    }

    /// Whether a whirlpool of radius `r` fits at `p`: open water, no land under it.
    fn whirlpool_room(&self, p: Vec2, r: f32) -> bool {
        if self.terrain.sd_at(p) < 0.0 || self.sea.open_at(p) < 0.5 {
            return false;
        }
        (0..16).all(|i| {
            let a = i as f32 / 16.0 * std::f32::consts::TAU;
            self.terrain.height_at(p + v2(a.cos(), a.sin()) * r) < -0.1
        }) && self.terrain.height_at(p) < -0.2
    }

    /// Open a whirlpool at `p` (debug, tests, and the dice).
    pub fn open_whirlpool(&mut self, p: Vec2, r: f32) {
        let rng = &mut self.sea.freaks.rng;
        let spin = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let life = rng.range_i(480, 820) as u32;
        let depth = rng.range_f(0.9, 1.3);
        self.sea.freaks.whirlpools.push(Whirlpool { pos: p, r, depth, spin, born: self.tick, life });
        if let Some(pc) = self.at_sea() {
            let d = pc.dist(p);
            if d < self.vision() + r + 6.0 {
                let bearing = Dir8::from_vec(p - pc).name();
                self.msg(format!("The sea starts to turn to the {}! A whirlpool is opening — keep clear of it.", bearing), MsgKind::Warn);
            }
        }
    }

    /// Bring a squall down on `c` from upwind.
    pub fn spawn_squall_toward(&mut self, c: Vec2) {
        let wind = self.sea.wind.vec();
        let rng = &mut self.sea.freaks.rng;
        let r = rng.range_f(10.0, 15.0);
        let peak = rng.range_f(3.5, 5.5);
        let dist = rng.range_f(26.0, 34.0);
        let off = rng.range_f(-0.35, 0.35) * r;
        let speed = (0.45 + 0.08 * self.sea.force) * TICK_SECS * 1.6;
        // long enough to cross the player and blow on past
        let life = ((dist + 2.0 * r) / speed) as u32 + 40;
        let origin = c - wind * dist + wind.perp() * off;
        self.sea.freaks.squalls.push(Squall { origin, vel: wind * speed, r, peak, born: self.tick, life, hit: Vec::new() });
        if self.at_sea().map(|pc| pc.dist(c) < 1.0).unwrap_or(false) {
            let from = self.sea.wind.rot(4).name();
            self.msg(format!("A white squall darkens the water to the {} and races down on you! Shorten sail [S].", from), MsgKind::Warn);
        }
    }

    /// Send a rogue wave rolling down on `c` from upwind.
    pub fn spawn_rogue_toward(&mut self, c: Vec2) {
        let wind = self.sea.wind.vec();
        let (sw, _) = self.sea.heights_at(c);
        let rng = &mut self.sea.freaks.rng;
        let dist = rng.range_f(30.0, 38.0);
        // it doesn't always come straight down the wind
        let skew = rng.range_f(-0.35, 0.35);
        let dir = (wind + wind.perp() * skew).norm();
        let off = rng.range_f(-3.0, 3.0);
        let half_len = rng.range_f(10.0, 15.0);
        let h = (sw * 2.6).max(0.75).min(1.6) * rng.range_f(0.95, 1.15);
        let per_tick = ROGUE_C * TICK_SECS;
        let life = ((dist + 22.0) / per_tick) as u32;
        let origin = c - dir * dist + dir.perp() * off;
        self.sea.freaks.rogues.push(Rogue { origin, dir, h, half_len, born: self.tick, life, struck: Vec::new() });
        if self.at_sea().map(|pc| pc.dist(c) < 1.0).unwrap_or(false) {
            let from = Dir8::from_vec(dir * -1.0).name();
            self.msg(format!("ROGUE WAVE! A wall of water rolling in from the {}. Turn her bow into it!", from), MsgKind::Bad);
        }
    }

    /// Debug: clear all freak weather off the sea.
    pub fn clear_freaks(&mut self) {
        let fr = &mut self.sea.freaks;
        fr.whirlpools.clear();
        fr.rogues.clear();
        fr.squalls.clear();
        fr.carry.clear();
    }

    /// Damage from freak weather, through the shared damage API (scars, wreckage, sinking).
    /// `at` is where it struck in the ship's frame (x to the bow, y to starboard, z up).
    fn freak_hurt(&mut self, i: usize, source: DamageSource, hull: f32, sails: f32, crew: f32, at: Option<Vec3>) -> bool {
        let mut hit = Hit::new(source).hull(hull).sails(sails).crew(crew);
        if let Some(a) = at {
            hit = hit.at(a);
        }
        self.damage_ship(i, hit)
    }

    /// Move a ship by whole tiles toward an accumulated drift, as far as she fits.
    fn shove(&mut self, i: usize, by: Vec2) -> Vec2 {
        let mut rest = by;
        let mut guard = 0;
        while (rest.x.abs() >= TILE || rest.y.abs() >= TILE) && guard < 16 {
            guard += 1;
            let dx = if rest.x.abs() >= TILE { rest.x.signum() as i32 } else { 0 };
            let dy = if rest.y.abs() >= TILE { rest.y.signum() as i32 } else { 0 };
            let s = &self.ships[i];
            let np = (s.pos.0 + dx, s.pos.1 + dy);
            if !self.fits(s.kind, np, s.facing) || self.blocked(s.id, s.kind, np, s.facing) {
                return Vec2::ZERO;
            }
            self.ships[i].pos = np;
            rest -= v2(dx as f32 * TILE, dy as f32 * TILE);
        }
        rest
    }

    fn whirlpools_on_ships(&mut self) {
        if self.sea.freaks.whirlpools.is_empty() {
            return;
        }
        let now = self.tick as f32;
        self.whirlpool_on_swimmer(now);
        for i in 0..self.ships.len() {
            let s = &self.ships[i];
            if self.spared(s) {
                continue;
            }
            let (id, c) = (s.id, s.center());
            let mine = id == self.player;
            // at anchor she rides to her cable, and the pool only drags the anchor slowly
            let anchored = self.at_anchor(id);
            // the strongest pull on her
            let Some((wp, x, k)) = self
                .sea
                .freaks
                .whirlpools
                .iter()
                .filter_map(|w| {
                    let d = c.dist(w.pos);
                    let k = w.k(now);
                    (d < w.r && k > 0.0).then(|| (w.clone(), d / w.r, k))
                })
                .max_by(|a, b| (a.2 * (1.0 - a.1)).total_cmp(&(b.2 * (1.0 - b.1))))
            else {
                continue;
            };
            let v = c - wp.pos;
            let out = if v.len() > 1e-4 { v.norm() } else { v2(1.0, 0.0) };
            // round (with the spin) and in toward the eye, hardest in the throat
            let tangent = out.perp() * wp.spin;
            let pull = 1.0 - x;
            let vt = 0.7 * k * pull.sqrt();
            let vr = 0.5 * k * pull;
            let drag = (tangent * vt - out * vr) * if anchored { ANCHOR_HOLD } else { 1.0 };
            let ci = match self.sea.freaks.carry.iter().position(|c| c.0 == id) {
                Some(ci) => ci,
                None => {
                    self.sea.freaks.carry.push((id, Vec2::ZERO));
                    self.sea.freaks.carry.len() - 1
                }
            };
            let acc = self.sea.freaks.carry[ci].1 + drag;
            let rest = self.shove(i, acc);
            self.sea.freaks.carry[ci].1 = rest;
            // she's spun about: a point at a time, quicker near the eye (slower on her cable)
            let every = (2.0 + 10.0 * x / k.max(0.2)) as u64 * if anchored { 3 } else { 1 };
            if self.tick % every.max(2) == 0 {
                let s = &self.ships[i];
                let nf = s.facing.rot(if wp.spin > 0.0 { 1 } else { -1 });
                if self.fits(s.kind, s.pos, nf) && !self.blocked(s.id, s.kind, s.pos, nf) {
                    self.ships[i].set_facing(nf);
                    self.ships[i].move_acc *= 0.5;
                    self.ships[i].way *= 0.7;
                }
            }
            self.tear_grapples(i);
            // in the throat, the sea wrenches her hull and rig
            if x < 0.35 && !self.ships[i].is_longboat() {
                let sp = self.ships[i].spec();
                let wrench = k * (1.0 - x / 0.35);
                let hull = sp.hull * 0.008 * wrench;
                let sails = if self.ships[i].sail > 0 { sp.sails * 0.004 * wrench } else { 0.0 };
                if self.freak_hurt(i, DamageSource::Whirlpool, hull, sails, 0.0, None) && mine {
                    self.msg("The whirlpool drags her under...", MsgKind::Bad);
                    continue;
                }
            }
            if mine && self.tick % 20 == 0 {
                let m = if anchored {
                    "The whirlpool has her! She's dragging her anchor round and in. Weigh it [K] and make sail to claw out!"
                } else if x < 0.35 {
                    "She's in the whirlpool's throat! Her timbers groan — crowd on sail and claw out [W]!"
                } else {
                    "The whirlpool has her! It's dragging her round and in. Full sail and steer out [W]!"
                };
                self.msg(m, MsgKind::Bad);
            }
        }
    }

    /// A swimmer off your ship in a whirlpool: dragged round and in like a ship but weaker,
    /// and in the throat pulled under (where their breath runs down, `dive_tick`).
    fn whirlpool_on_swimmer(&mut self, now: f32) {
        let Some((p, under)) = self.swimmer() else { return };
        let Some((wp, x, k)) = self
            .sea
            .freaks
            .whirlpools
            .iter()
            .filter_map(|w| {
                let d = p.dist(w.pos);
                let k = w.k(now);
                (d < w.r && k > 0.0).then(|| (w.clone(), d / w.r, k))
            })
            .max_by(|a, b| (a.2 * (1.0 - a.1)).total_cmp(&(b.2 * (1.0 - b.1))))
        else {
            return;
        };
        let v = p - wp.pos;
        let out = if v.len() > 1e-4 { v.norm() } else { v2(1.0, 0.0) };
        let pull = 1.0 - x;
        let drag = out.perp() * wp.spin * (0.7 * k * pull.sqrt()) - out * (0.5 * k * pull);
        self.diver.drift += drag * SWIMMER_DRAG;
        if x < 0.35 && k > 0.4 {
            if !under {
                self.diver.under = true;
                self.diver.hurt = 8;
                self.msg("The whirlpool sucks you under! Swim outward, hard!", MsgKind::Bad);
            }
        } else if self.tick % 15 == 0 {
            self.msg("The whirlpool has you, dragging you round and in! Swim outward!", MsgKind::Bad);
        }
    }

    /// A rogue wave breaking over a swimmer off your ship: it knocks the wind out of them and
    /// carries them off downwind. Dive under it and it rolls over you.
    fn rogue_on_swimmer(&mut self, ri: usize, now: f32) {
        let Some((p, under)) = self.swimmer() else { return };
        let r = &self.sea.freaks.rogues[ri];
        if r.struck.contains(&SWIMMER) {
            return;
        }
        let rel = p - r.crest(now);
        if rel.dot(r.dir).abs() > ROGUE_W * 0.9 || rel.dot(r.dir.perp()).abs() > r.half_len {
            return;
        }
        let (dir, k) = (r.dir, r.k(now));
        let h = r.h * k * (-(rel.dot(r.dir.perp()) / r.half_len).powi(2) * 1.4).exp();
        self.sea.freaks.rogues[ri].struck.push(SWIMMER);
        if under {
            self.diver.drift += dir * (0.1 * h);
            self.msg("The rogue wave rolls over you with a roar, and you come up behind it.", MsgKind::Warn);
            return;
        }
        self.diver.drift += dir * (0.9 * h);
        self.lose_breath((22.0 * h) as u32, "The rogue wave breaks over you and tumbles you under! You come up gasping, far from where you were.");
    }

    /// After the AI captains and the mate have given their orders: a captain who sees a rogue
    /// wave about to break on her brings her bow round into it, and one caught in a whirlpool
    /// crowds on sail and steers out. Your ship only when the mate has her (you've left the
    /// wheel, not at anchor). Rolls no dice.
    pub(crate) fn brace_for_freaks(&mut self) {
        let fr = &self.sea.freaks;
        if fr.rogues.is_empty() && fr.whirlpools.is_empty() {
            return;
        }
        let now = self.tick as f32;
        for i in 0..self.ships.len() {
            let s = &self.ships[i];
            if self.spared(s) || s.derelict || s.crew < 0.5 || s.boarding.is_some() || self.at_anchor(s.id) {
                continue;
            }
            if s.id == self.player && (self.voyage.station == Station::Helm || self.crew.mutiny.is_some()) {
                continue;
            }
            let c = s.center();
            // a whirlpool: steer straight out, all the canvas she has
            let pool = self.sea.freaks.whirlpools.iter().find(|w| c.dist(w.pos) < w.r && w.k(now) > 0.0).map(|w| w.pos);
            if let Some(eye) = pool {
                let away = c + (c - eye).norm() * 20.0;
                let t = self.steer_turn(i, away);
                let s = &mut self.ships[i];
                s.ctl_turn = t;
                if s.sails_hp > 0.0 {
                    s.sail = 2;
                }
                continue;
            }
            // a rogue wave about to break on her: bow into it
            let coming = self.sea.freaks.rogues.iter().find(|r| {
                let rel = c - r.crest(now);
                let u = rel.dot(r.dir);
                r.k(now) > 0.0 && u > 0.0 && u < BRACE_AHEAD && rel.dot(r.dir.perp()).abs() < r.half_len
            });
            if let Some(r) = coming {
                if self.sea.open_at(c) < 0.15 {
                    continue;
                }
                // bow into it, or stern to it if that's nearer: anything but her beam
                let bow = Dir8::from_vec(r.dir * -1.0);
                let s = &mut self.ships[i];
                let (to_bow, to_stern) = (s.facing.signed_to(bow), s.facing.signed_to(bow.rot(4)));
                let turn = if to_bow.abs() <= to_stern.abs() { to_bow } else { to_stern };
                s.ctl_turn = turn.signum() as i8;
            }
        }
    }

    fn squalls_on_ships(&mut self) {
        if self.sea.freaks.squalls.is_empty() {
            return;
        }
        let now = self.tick as f32;
        for i in 0..self.ships.len() {
            let s = &self.ships[i];
            if self.spared(s) {
                continue;
            }
            let (id, c) = (s.id, s.center());
            let Some(si) = self.sea.freaks.squalls.iter().position(|q| q.at(c, now) > 0.6) else { continue };
            if self.sea.freaks.squalls[si].hit.contains(&id) {
                continue;
            }
            self.sea.freaks.squalls[si].hit.push(id);
            let f = self.sea.force_at(c);
            let s = &self.ships[i];
            // the first blow: canvas set to it splits, the rest is weather_on_rigs' business
            if s.sail > 0 && !s.is_longboat() {
                let sails = s.spec().sails * [0.0, 0.05, 0.12][s.sail.min(2) as usize] * smoothstep(6.0, 10.0, f);
                self.freak_hurt(i, DamageSource::Storm, 0.0, sails, 0.0, None);
            }
            if id == self.player {
                let m = if self.ships[i].sail == 2 {
                    format!("The squall hits! Force {:.0} all at once — she's laid over on her beam ends, canvas splitting!", f)
                } else {
                    format!("The squall hits! Force {:.0}, the sea flattened white around her.", f)
                };
                self.msg(m, MsgKind::Bad);
            }
        }
    }

    fn rogues_on_ships(&mut self) {
        if self.sea.freaks.rogues.is_empty() {
            return;
        }
        let now = self.tick as f32;
        for ri in 0..self.sea.freaks.rogues.len() {
            let r = self.sea.freaks.rogues[ri].clone();
            let k = r.k(now);
            if k < 0.3 {
                continue;
            }
            let crest = r.crest(now);
            self.rogue_on_swimmer(ri, now);
            for i in 0..self.ships.len() {
                let s = &self.ships[i];
                if self.spared(s) || r.struck.contains(&s.id) {
                    continue;
                }
                let rel = s.center() - crest;
                let u = rel.dot(r.dir);
                let v = rel.dot(r.dir.perp());
                // it breaks over her as the crest reaches her middle
                if u.abs() > ROGUE_W * 0.9 || v.abs() > r.half_len {
                    continue;
                }
                let (id, name) = (s.id, s.name.clone());
                self.sea.freaks.rogues[ri].struck.push(id);
                let open = smoothstep(0.15, 0.55, self.sea.open_at(s.center()));
                let h = r.h * k * open * (-(v / r.half_len).powi(2) * 1.4).exp();
                if h < 0.25 {
                    continue;
                }
                let fwd = s.facing.vec();
                // 0 = bow or stern into it, 1 = beam-on
                let beam = 1.0 - fwd.dot(r.dir).abs();
                let bow_on = fwd.dot(r.dir) < 0.0;
                let sp = s.spec();
                let small = (1.3 / sp.stability).min(1.5);
                let hgt = h / 1.1;
                let hull = sp.hull * hgt * small * (0.05 + 0.2 * beam * beam);
                let sails = if s.sail > 0 { sp.sails * hgt * (0.04 + 0.16 * beam) * s.sail as f32 * 0.5 } else { 0.0 };
                let washed = if beam > 0.6 && s.crew > 2.0 { self.sea.freaks.rng.round_stochastic(hgt * beam * small * 1.4) as f32 } else { 0.0 };
                let mine = id == self.player;
                let c = s.center();
                // beam-on it breaks over the side it comes from; otherwise over the bow (or stern)
                let at = if beam > 0.6 {
                    let side = if crate::sea::right_of(fwd).dot(r.dir) < 0.0 { 1.0 } else { -1.0 };
                    v3(0.0, side * sp.beam * 0.5, sp.freeboard)
                } else {
                    v3(if bow_on { sp.length * 0.45 } else { -sp.length * 0.45 }, 0.0, sp.freeboard)
                };
                // she's knocked over away from the side it hits (heel + = starboard down)
                let roll = if crate::sea::right_of(fwd).dot(r.dir) > 0.0 { 1.0 } else { -1.0 };
                let p_capsize = capsize_chance(s, beam, hgt) * self.sea.freaks.capsize;
                let sunk = self.freak_hurt(i, DamageSource::Wave, hull, sails, washed, Some(at));
                // the dice are rolled whatever the damage, so they don't shift with it
                let capsized = self.sea.freaks.rng.chance(p_capsize) && !sunk;
                self.events.push(Event::Splash { pos: c });
                if capsized {
                    // over she goes onto her beam ends, and keeps going as she founders (`Ship::ease_jolt`)
                    let s = &mut self.ships[i];
                    s.heel = roll * 1.0;
                    s.hull_hp = 0.0;
                    self.begin_sinking(i);
                    self.events.push(Event::Float { pos: c, text: "capsized!".into(), color: 0xbfe8ff });
                    if mine {
                        self.msg("The rogue wave rolls her clean over! She's capsized and going down. Abandon ship!", MsgKind::Bad);
                    } else if self.at_sea().map(|pc| pc.dist(c) < self.vision()).unwrap_or(false) {
                        self.msg(format!("A rogue wave rolls the {} clean over! She's capsized.", name), MsgKind::Bad);
                    }
                    continue;
                }
                // knocked down: laid right over, and she comes back up
                self.ships[i].heel = roll * (0.15 + 0.75 * beam) * hgt.min(1.2);
                if washed >= 1.0 {
                    self.events.push(Event::Float { pos: c, text: format!("{} swept overboard!", washed as u32), color: 0xbfe8ff });
                }
                // beam-on, she's thrown round and carried bodily to leeward
                if beam > 0.6 && !sunk {
                    let s = &self.ships[i];
                    let toward = Dir8::from_vec(r.dir);
                    let turn = if s.facing.rot(1).vec().dot(toward.vec()) > s.facing.rot(-1).vec().dot(toward.vec()) { 1 } else { -1 };
                    let nf = s.facing.rot(turn);
                    if self.fits(s.kind, s.pos, nf) && !self.blocked(s.id, s.kind, s.pos, nf) {
                        self.ships[i].set_facing(nf);
                    }
                    self.shove(i, r.dir * (1.2 * hgt));
                    self.ships[i].move_acc = 0.0;
                    self.ships[i].way *= 0.3;
                    self.tear_grapples(i);
                }
                if mine {
                    let m = if sunk {
                        "The rogue wave rolls her right over. She's going down...".to_string()
                    } else if beam > 0.6 {
                        if washed >= 1.0 {
                            format!(
                                "The rogue wave breaks clean over her beam! She's knocked flat, planks stove in — {} hand{} swept over the side!",
                                washed as u32,
                                if washed >= 2.0 { "s" } else { "" }
                            )
                        } else {
                            "The rogue wave breaks clean over her beam! She's knocked flat and her planks stove in!".to_string()
                        }
                    } else if bow_on {
                        "She climbs the rogue wave bow-first, hangs on the crest, and slams down into the trough!".to_string()
                    } else {
                        "The rogue wave lifts her stern and she surfs, broaching, down its face!".to_string()
                    };
                    self.msg(m, MsgKind::Bad);
                } else if sunk && self.at_sea().map(|pc| pc.dist(c) < self.vision()).unwrap_or(false) {
                    self.msg(format!("A rogue wave rolls the {} over and she goes down!", name), MsgKind::Bad);
                }
            }
        }
    }
}
