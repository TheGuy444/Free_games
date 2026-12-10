//! Fishing. While you're out sailing, shoals come up here and there: a patch of boiling water
//! with gulls wheeling over it, there for a few minutes before the fish go down and the birds
//! move on. Sail onto one and press [G]: the anchor goes over the bow, and your crew line the
//! rails and cast their lines. They pull fish in on their own while you lie there.
//!
//! The captain can fish too. With the anchor down, [R] casts your own rod. Watch the float;
//! when it goes under ("Bite!"), [R] again strikes, and if you're quick you land something
//! bigger than the crew do. Too slow and it throws the hook.
//!
//! Like any work at sea, setting sail ([W]) or [G] again weighs anchor and ends it.
//!
//! Shoals use their own random stream, so where they come up never changes anything else in
//! the simulation (a given seed and command stream still plays out the same everywhere else).

use crate::items::Item;
use crate::skills::Skill;
use crate::world::{Event, MsgKind, PlayerState, Work, World};
use sg_engine::math::{v2, Vec2};
use sg_engine::Rng;

/// At most this many shoals up at once.
pub const MAX_SHOALS: usize = 3;
/// How close the ship's center must be to a shoal to anchor on it (world units, ~10 m each).
pub const SHOAL_R: f32 = 3.2;
/// Shoals come up this far from you (world units).
const SPAWN_MIN: f32 = 14.0;
const SPAWN_MAX: f32 = 30.0;
/// Ticks between shoals coming up (a tick is 0.6 s).
const SPAWN_CD: (i32, i32) = (50, 120);
/// How long a shoal stays up if nobody fishes it.
const SHOAL_TTL: (i32, i32) = (450, 800);
/// Shoals this far from you go down (you've sailed away).
const FORGET_R: f32 = 90.0;
/// Ticks for the gulls to scatter once a shoal is gone.
pub const SCATTER_TICKS: u32 = 8;
/// Ticks for the anchor to go down and the lines to go over before anything bites.
pub const ANCHOR_TICKS: u32 = 2;
/// Most lines the crew put over (one per hand shown on deck).
pub const MAX_LINES: usize = 4;
/// Ticks you have to strike once the float goes under.
pub const BITE_WINDOW: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shoal {
    /// Inshore, in Crown waters: plenty of small fish, easy to catch.
    Mackerel,
    /// Out in the Deep.
    Tuna,
    /// Far out in the Deep: few, slow to bite, big.
    Swordfish,
}

/// The water a shoal comes up in (by the distance past the Crown's waters, `sd_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Water {
    /// Crown waters, inshore.
    Inshore,
    /// The Deep.
    Deep,
    /// Far out in the Deep (more than [`FAR_DEEP`] past the Crown's waters).
    FarDeep,
}

/// How far past the Crown's waters the far Deep begins.
pub const FAR_DEEP: f32 = 40.0;

impl Water {
    pub fn at(sd: f32) -> Water {
        if sd < 0.0 {
            Water::Inshore
        } else if sd > FAR_DEEP {
            Water::FarDeep
        } else {
            Water::Deep
        }
    }
}

/// Everything the game knows about one kind of shoal. One row per [`Shoal`] in [`SHOALS`].
#[derive(Clone, Copy, Debug)]
pub struct ShoalDef {
    pub shoal: Shoal,
    pub name: &'static str,
    /// Fishing level it takes to work it.
    pub level: u32,
    /// Fish (the hold item) one catch is worth.
    pub yield_each: u32,
    /// Chance a tick that one crew line takes a fish (before skill).
    pub bite: f32,
    pub xp: u32,
    /// Catches in a fresh shoal (low, high).
    pub stock: (i32, i32),
    /// A landed fish's weight in pounds, just for the log (low, high).
    pub pounds: (i32, i32),
    /// How often a shoal that comes up is this kind, in percent, in each [`Water`] (inshore,
    /// Deep, far Deep). Each column adds up to 100 (a test checks).
    pub odds: [u8; 3],
}

/// Every shoal, in [`Shoal`] order (a test checks). To add one: a [`Shoal`] variant, its row
/// here (and take its share of the `odds` from the others), its name in `save/types.rs`, and
/// its look in `render/fishing.rs`.
pub const SHOALS: [ShoalDef; 3] = [
    ShoalDef { shoal: Shoal::Mackerel, name: "mackerel", level: 1, yield_each: 1, bite: 0.14, xp: 10, stock: (50, 70), pounds: (1, 3), odds: [85, 30, 30] },
    ShoalDef { shoal: Shoal::Tuna, name: "tuna", level: 5, yield_each: 2, bite: 0.09, xp: 18, stock: (30, 40), pounds: (20, 90), odds: [15, 70, 35] },
    ShoalDef {
        shoal: Shoal::Swordfish,
        name: "swordfish",
        level: 12,
        yield_each: 4,
        bite: 0.05,
        xp: 32,
        stock: (14, 20),
        pounds: (120, 400),
        odds: [0, 0, 35],
    },
];

impl Shoal {
    /// Its row in [`SHOALS`].
    #[inline]
    pub fn def(self) -> &'static ShoalDef {
        &SHOALS[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    /// Fishing level it takes to work this shoal.
    pub fn level(self) -> u32 {
        self.def().level
    }
    /// Fish (the hold item) one catch is worth.
    pub fn yield_each(self) -> u32 {
        self.def().yield_each
    }
    /// Chance a tick that one crew line takes a fish (before skill).
    fn bite_chance(self) -> f32 {
        self.def().bite
    }
    fn xp(self) -> u32 {
        self.def().xp
    }
    /// Catches in a fresh shoal.
    fn stock(self, rng: &mut Rng) -> u32 {
        let (lo, hi) = self.def().stock;
        rng.range_i(lo, hi) as u32
    }
    /// A landed fish's weight in pounds (just for the log).
    fn weight(self, rng: &mut Rng) -> u32 {
        let (lo, hi) = self.def().pounds;
        rng.range_i(lo, hi) as u32
    }
    /// The shoal that comes up in this water for a roll `r` in 0..1: the rows' `odds`, walked
    /// in [`SHOALS`] order.
    pub fn roll_for(water: Water, r: f32) -> Shoal {
        let mut upto = 0u32;
        let mut last = Shoal::Mackerel;
        for d in SHOALS.iter().filter(|d| d.odds[water as usize] > 0) {
            upto += d.odds[water as usize] as u32;
            last = d.shoal;
            if r < upto as f32 / 100.0 {
                return d.shoal;
            }
        }
        last
    }
}

/// A shoal: boiling water and gulls wheeling over it.
#[derive(Clone, Debug)]
pub struct FishingSpot {
    pub id: u32,
    pub pos: Vec2,
    pub kind: Shoal,
    /// Catches left before the fish go down.
    pub stock: u32,
    pub max_stock: u32,
    /// Ticks until it goes down on its own (paused while you're anchored on it).
    pub ttl: u32,
    /// The tick it came up (the gulls gather as it gets going).
    pub born: u64,
    /// Fished out or gone down: the gulls scatter for this many more ticks, then it's removed.
    pub scatter: Option<u32>,
}

impl FishingSpot {
    /// Still worth fishing.
    pub fn live(&self) -> bool {
        self.scatter.is_none() && self.stock > 0
    }
}

/// The captain's own rod.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rod {
    /// Not fishing (at the helm).
    Stowed,
    /// Line in the water; ticks until something takes it.
    Cast(u32),
    /// The float's gone under: ticks left to strike.
    Bite(u32),
}

/// Lying at anchor over a shoal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub ship: u32,
    pub spot: u32,
    /// Ticks since the anchor was let go.
    pub down: u32,
    /// How many crew lines are over the side.
    pub lines: usize,
}

/// Everything fishing: the shoals that are up, where you're anchored, the captain's rod.
#[derive(Clone, Debug)]
pub struct Fishery {
    pub spots: Vec<FishingSpot>,
    pub anchor: Option<Anchor>,
    pub rod: Rod,
    /// The tick each crew line last brought a fish up (for the renderer: a fish on the line).
    pub hauled: [u64; MAX_LINES],
    /// The tick the captain last landed one.
    pub landed: u64,
    /// Whether shoals come up on their own (tests turn this off).
    pub enabled: bool,
    pub(crate) next_id: u32,
    pub(crate) cd: u32,
    pub(crate) rng: Rng,
}

impl Fishery {
    pub fn new(seed: u64) -> Fishery {
        Fishery {
            spots: Vec::new(),
            anchor: None,
            rod: Rod::Stowed,
            hauled: [0; MAX_LINES],
            landed: 0,
            enabled: true,
            next_id: 1,
            cd: 40,
            rng: Rng::new(seed ^ SALT),
        }
    }
    pub fn spot(&self, id: u32) -> Option<&FishingSpot> {
        self.spots.iter().find(|s| s.id == id)
    }
    /// The ship lying at anchor over a shoal (if any), and the shoal.
    pub fn anchored(&self, ship: u32) -> Option<&Anchor> {
        self.anchor.as_ref().filter(|a| a.ship == ship)
    }
    /// The live shoal under a point, if any.
    pub fn spot_at(&self, p: Vec2) -> Option<&FishingSpot> {
        self.spots.iter().filter(|s| s.live() && s.pos.dist(p) < SHOAL_R).min_by(|a, b| a.pos.dist(p).total_cmp(&b.pos.dist(p)))
    }
}

/// Salt for the shoals' own random stream.
const SALT: u64 = 0xf154_0fd5_ea11_0001;

impl World {
    /// Bring a shoal up at a point (tests and debugging). Returns its id.
    pub fn spawn_fishing_spot(&mut self, pos: Vec2, kind: Shoal) -> u32 {
        let fy = &mut self.fishery;
        let id = fy.next_id;
        fy.next_id += 1;
        let stock = kind.stock(&mut fy.rng);
        let ttl = fy.rng.range_i(SHOAL_TTL.0, SHOAL_TTL.1) as u32;
        fy.spots.push(FishingSpot { id, pos, kind, stock, max_stock: stock, ttl, born: self.tick, scatter: None });
        id
    }

    /// Open water a ship can get to, clear of land, currents and harbors.
    fn fishable(&self, p: Vec2) -> bool {
        let (x, y) = (p.x as i32, p.y as i32);
        (-2..=2).all(|dy| (-2..=2).all(|dx| self.terrain.passable(x + dx, y + dy, false) && self.terrain.current_at(x + dx, y + dy).is_none()))
            && self.terrain.island_near(p, 3.0).is_none()
            && !self.in_dock_zone(p)
            && self.harbor_at(p).is_none()
    }

    /// Anchor over the shoal under the player's ship: crew to the rails with their lines.
    /// Called from `toggle_work` when there is one; false if not.
    pub(crate) fn start_fishing_spot(&mut self) -> bool {
        let Some(p) = self.player_ship() else { return false };
        let (c, id) = (p.center(), p.id);
        let Some(spot) = self.fishery.spot_at(c) else { return false };
        let (sid, kind) = (spot.id, spot.kind);
        let lvl = self.captain.skills.level(Skill::Fishing);
        if lvl < kind.level() {
            self.msg(format!("You need Fishing level {} to work a {} shoal", kind.level(), kind.name()), MsgKind::Warn);
            return true;
        }
        let s = self.ship_mut(id).unwrap();
        s.sail = 0;
        let crew_n = ((s.crew / s.spec().crew.max(1.0)).clamp(0.0, 1.0) * 6.0).ceil() as usize;
        let lines = crew_n.clamp(1, MAX_LINES);
        let bow = s.center() + s.facing.vec() * (s.spec().length * 0.5);
        self.work = Some(Work::Shoal(sid));
        self.fishery.anchor = Some(Anchor { ship: id, spot: sid, down: 0, lines });
        self.fishery.rod = Rod::Stowed;
        self.events.push(Event::Splash { pos: bow });
        self.msg(format!("Let go the anchor! {} lines over the side for the {}. [R] cast your own", lines, kind.name()), MsgKind::Info);
        true
    }

    /// The captain's rod: cast, strike, or reel in.
    pub(crate) fn rod_action(&mut self) {
        let Some(a) = self.fishery.anchor.filter(|a| a.ship == self.player) else {
            self.msg("Anchor over a shoal first — look for the gulls", MsgKind::Warn);
            return;
        };
        match self.fishery.rod {
            Rod::Stowed => {
                self.recast(a);
                self.msg("You leave the helm and cast your line — watch the float", MsgKind::Info);
            }
            Rod::Cast(_) => {
                self.fishery.rod = Rod::Stowed;
                self.msg("You reel in and go back to the helm", MsgKind::Info);
            }
            Rod::Bite(_) => self.land_captains_fish(a),
        }
    }

    /// Line back in the water: something will take it in a few ticks.
    fn recast(&mut self, a: Anchor) {
        let kind = self.fishery.spot(a.spot).map(|s| s.kind).unwrap_or(Shoal::Mackerel);
        let wait = self.fishery.rng.range_i(3, 8 + 2 * kind.yield_each() as i32) as u32;
        self.fishery.rod = Rod::Cast(wait);
    }

    fn land_captains_fish(&mut self, a: Anchor) {
        // you bait up and cast again straight away ([R] while waiting reels in)
        self.recast(a);
        let Some(si) = self.fishery.spots.iter().position(|s| s.id == a.spot) else { return };
        let Some(pi) = self.ship_idx(a.ship) else { return };
        let kind = self.fishery.spots[si].kind;
        let lvl = self.captain.skills.level(Skill::Fishing);
        // the captain's fish is a good one: twice a crew catch, more with skill
        let n = kind.yield_each() * 2 + lvl / 10;
        let got = self.ships[pi].stow(Item::Fish, n);
        let c = self.ships[pi].center();
        if got == 0 {
            self.msg("No room in the hold — you let it go", MsgKind::Warn);
            return;
        }
        let lb = self.fishery.rng_weight(kind);
        let sp = &mut self.fishery.spots[si];
        sp.stock = sp.stock.saturating_sub(1);
        self.fishery.landed = self.tick;
        self.spill_blood(c, crate::blood::CHUM * 2.0);
        self.events.push(Event::Float { pos: c, text: format!("+{} Fish", got), color: 0xffe08a });
        self.msg(format!("You land a {} lb {}! (+{} fish)", lb, kind.name(), got), MsgKind::Good);
        self.xp(Skill::Fishing, kind.xp() * 2);
    }

    /// Work::Shoal: the crew's lines. Called from `work_tick` with the ship index.
    pub(crate) fn shoal_work(&mut self, pi: usize, sid: u32) {
        let c = self.ships[pi].center();
        let Some(si) = self.fishery.spots.iter().position(|s| s.id == sid) else {
            self.work = None;
            return;
        };
        if !self.fishery.spots[si].live() || self.fishery.spots[si].pos.dist(c) > SHOAL_R + 1.0 {
            self.work = None;
            return;
        }
        let Some(mut a) = self.fishery.anchor.filter(|a| a.spot == sid) else {
            self.work = None;
            return;
        };
        a.down += 1;
        self.fishery.anchor = Some(a);
        if a.down <= ANCHOR_TICKS {
            return;
        }
        let kind = self.fishery.spots[si].kind;
        let lvl = self.captain.skills.level(Skill::Fishing);
        let chance = kind.bite_chance() * (1.0 + 0.03 * lvl as f32);
        for line in 0..a.lines {
            if !self.fishery.rng.chance(chance) || self.fishery.spots[si].stock == 0 {
                continue;
            }
            let got = self.ships[pi].stow(Item::Fish, kind.yield_each());
            if got == 0 {
                break;
            }
            self.fishery.spots[si].stock -= 1;
            self.fishery.hauled[line] = self.tick;
            // gutted and the guts thrown back: chum in the water
            self.spill_blood(c, crate::blood::CHUM);
            self.events.push(Event::Float { pos: c + v2(0.0, -0.3 * line as f32), text: format!("+{} {}", got, cap(kind.name())), color: 0x9fd0ff });
            self.xp(Skill::Fishing, kind.xp());
        }
        if self.fishery.spots[si].stock == 0 {
            self.fishery.spots[si].scatter = Some(SCATTER_TICKS);
            self.work = None;
            self.msg(format!("The {} shoal is fished out — the gulls move on", kind.name()), MsgKind::Info);
        }
    }

    /// Every tick: shoals come and go, the anchor comes up when the work stops, the rod.
    pub(crate) fn fishing_tick(&mut self) {
        // the anchor comes up once the work's over (sail set, [G] again, docked, boarded...)
        if let Some(a) = self.fishery.anchor {
            let still = matches!(self.work, Some(Work::Shoal(id)) if id == a.spot) && self.player == a.ship;
            if !still {
                self.fishery.anchor = None;
                self.fishery.rod = Rod::Stowed;
                if self.ship(a.ship).is_some_and(|s| s.alive) && self.pstate == PlayerState::Sailing {
                    self.msg("Lines in — anchor's aweigh", MsgKind::Info);
                }
            }
        }
        // the captain's float
        if self.fishery.anchor.is_some_and(|a| a.down > ANCHOR_TICKS) {
            match self.fishery.rod {
                Rod::Cast(0) => {
                    self.fishery.rod = Rod::Bite(BITE_WINDOW);
                    if let Some(p) = self.player_ship() {
                        let pos = p.center();
                        self.events.push(Event::Float { pos, text: "Bite!".into(), color: 0xffe08a });
                    }
                    self.msg("Bite! [R] strike!", MsgKind::Warn);
                }
                Rod::Cast(t) => self.fishery.rod = Rod::Cast(t - 1),
                Rod::Bite(0) => {
                    if let Some(a) = self.fishery.anchor {
                        self.recast(a);
                    }
                    self.msg("Too slow — it threw the hook. You cast again", MsgKind::Info);
                }
                Rod::Bite(t) => self.fishery.rod = Rod::Bite(t - 1),
                Rod::Stowed => {}
            }
        }
        // shoals going down, gulls scattering
        let me = self.player_ship().map(|s| s.center());
        let held = self.fishery.anchor.map(|a| a.spot);
        for s in &mut self.fishery.spots {
            match s.scatter.as_mut() {
                Some(t) => *t = t.saturating_sub(1),
                None => {
                    if held != Some(s.id) {
                        s.ttl = s.ttl.saturating_sub(1);
                    }
                    let far = me.map(|m| m.dist(s.pos) > FORGET_R).unwrap_or(true);
                    if s.ttl == 0 || (far && held != Some(s.id)) {
                        s.scatter = Some(SCATTER_TICKS);
                    }
                }
            }
        }
        self.fishery.spots.retain(|s| s.scatter != Some(0));
        // a new one, now and then, somewhere about you while you're out sailing
        if !self.fishery.enabled || self.pstate != PlayerState::Sailing {
            return;
        }
        let Some(p) = self.player_ship().filter(|s| !s.is_longboat()) else { return };
        let (c, fwd) = (p.center(), p.facing.vec());
        if self.in_dock_zone(c) {
            return;
        }
        if self.fishery.cd > 0 {
            self.fishery.cd -= 1;
            return;
        }
        self.fishery.cd = self.fishery.rng.range_i(SPAWN_CD.0, SPAWN_CD.1) as u32;
        if self.fishery.spots.iter().filter(|s| s.live()).count() >= MAX_SHOALS {
            return;
        }
        for _ in 0..12 {
            // mostly somewhere ahead, where you'll see the gulls
            let off = self.fishery.rng.range_f(-1.9, 1.9);
            let ang = fwd.y.atan2(fwd.x) + off;
            let d = self.fishery.rng.range_f(SPAWN_MIN, SPAWN_MAX);
            let q = c + angle_vec_xy(ang) * d;
            if !self.fishable(q) || self.fishery.spots.iter().any(|s| s.pos.dist(q) < 12.0) {
                continue;
            }
            let sd = self.terrain.sd_at(q);
            let roll = self.fishery.rng.f32();
            // (the shoals' `odds` in `SHOALS`, by the water)
            let kind = Shoal::roll_for(Water::at(sd), roll);
            self.spawn_fishing_spot(q, kind);
            return;
        }
    }
}

impl Fishery {
    fn rng_weight(&mut self, k: Shoal) -> u32 {
        k.weight(&mut self.rng)
    }
}

/// Unit vector at an angle measured from +x toward +y (world axes).
fn angle_vec_xy(a: f32) -> Vec2 {
    v2(a.cos(), a.sin())
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
