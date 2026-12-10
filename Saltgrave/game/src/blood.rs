//! Blood in the water. Anything that bleeds into the sea leaves a slick: hands cut down on a
//! ship's deck or plucked over the side, a ship holed badly enough that her wounded are bleeding
//! into the bilge and out through the shot holes, a ship going down with her people in the water,
//! a swimmer a shark has had a go at, the fish the crew gut and throw back as they fish, and
//! above all a monster killed (the serpent, and most of all the kraken).
//!
//! Slicks spread a scent. Sharks round the player smell the nearer and fresher ones and come in
//! to circle them, and more of them come up out of the deep when there's blood about. The
//! Megalodon smells blood from much further off (see `monsters::megalodon`).
//!
//! No dice are rolled here, so blood never shifts the rest of the simulation; slicks fade on
//! their own (half gone in about a minute and three quarters).

use crate::world::World;
use sg_engine::math::Vec2;

/// One patch of blood on the water.
#[derive(Clone, Debug)]
pub struct Slick {
    pub pos: Vec2,
    /// How much blood: about 2 for a hand cut down, 150 for a dead kraken.
    pub amount: f32,
    /// The tick it was first spilled (the renderer spreads it as it ages).
    pub born: u64,
    pub seed: u32,
}

/// All the blood in the water, and who's still bleeding.
#[derive(Clone, Debug, Default)]
pub struct Blood {
    pub slicks: Vec<Slick>,
    /// Ticks the captain keeps bleeding into the water after a bite.
    pub swimmer_bleed: u32,
    pub(crate) next_seed: u32,
}

/// Each tick a slick keeps this much of itself (half gone in ~170 ticks, ~100 s).
pub const DECAY: f32 = 0.996;
/// Below this a slick has gone.
pub const GONE: f32 = 0.25;
/// Blood spilled this close to an existing slick joins it.
pub const MERGE_R: f32 = 1.2;
/// Most slicks kept (the faintest go first).
pub const MAX_SLICKS: usize = 64;

/// A hand cut down, crushed or plucked over the side.
pub const PER_HAND: f32 = 2.0;
/// A swimmer bitten.
pub const BITE: f32 = 3.0;
/// The fish gutted and thrown back for one catch.
pub const CHUM: f32 = 0.35;
/// A ship going down (more with more hands aboard her).
pub const SINKING: f32 = 4.0;
/// A sea serpent killed.
pub const SERPENT_DEATH: f32 = 30.0;
/// The kraken killed: the sea goes red for a long way round.
pub const KRAKEN_DEATH: f32 = 150.0;
/// A ship with her hull under this share of whole, and hands aboard, trails blood.
pub const BLEED_HULL: f32 = 0.5;
/// Every this many ticks a wounded ship (or bitten swimmer) bleeds again.
pub const BLEED_EVERY: u64 = 5;
/// What a ship at the very end of her strength leaves each time (less the less hurt she is).
pub const BLEED_SHIP: f32 = 0.8;
/// What a bitten swimmer leaves each time.
pub const BLEED_SWIMMER: f32 = 0.6;
/// Ticks a swimmer keeps bleeding after a shark's bite.
pub const SWIMMER_BLEED_TICKS: u32 = 60;

/// How far off a shark smells a slick of this much blood (world units, ~10 m each).
pub fn shark_reach(amount: f32) -> f32 {
    6.0 + 2.5 * amount.max(0.0).sqrt()
}

/// How far off the Megalodon smells a slick of this much blood.
pub fn megalodon_reach(amount: f32) -> f32 {
    20.0 + 12.0 * amount.max(0.0).sqrt()
}

impl World {
    /// Bleed into the sea at a point. On land it soaks away and draws nothing.
    pub fn spill_blood(&mut self, p: Vec2, amount: f32) {
        if amount <= 0.0 || self.terrain.height_at(p) >= 0.0 {
            return;
        }
        let tick = self.tick;
        let b = &mut self.blood;
        if let Some(s) = b.slicks.iter_mut().find(|s| s.pos.dist(p) < MERGE_R) {
            // the new blood pulls the slick toward where it's coming from
            let w = amount / (s.amount + amount);
            s.pos = s.pos + (p - s.pos) * w;
            s.amount += amount;
            return;
        }
        if b.slicks.len() >= MAX_SLICKS {
            if let Some(i) = (0..b.slicks.len()).min_by(|&x, &y| b.slicks[x].amount.total_cmp(&b.slicks[y].amount)) {
                b.slicks.swap_remove(i);
            }
        }
        b.next_seed = b.next_seed.wrapping_add(0x9e37_79b9);
        b.slicks.push(Slick { pos: p, amount, born: tick, seed: b.next_seed });
    }

    /// Blood in the water within `r` of a point (the slicks' amounts added up).
    pub fn blood_near(&self, p: Vec2, r: f32) -> f32 {
        self.blood.slicks.iter().filter(|s| s.pos.dist(p) < r).map(|s| s.amount).sum()
    }

    /// The slick a creature at `p` smells strongest, given how far off it can smell a slick of
    /// a given size. Nearer and bigger is stronger.
    pub fn strongest_blood(&self, p: Vec2, reach: fn(f32) -> f32) -> Option<&Slick> {
        self.blood.slicks.iter().filter(|s| s.pos.dist(p) < reach(s.amount)).max_by(|a, b| scent(a, p).total_cmp(&scent(b, p)))
    }

    /// Whether a ship is bleeding into the water: hurt badly enough, with people aboard.
    pub fn ship_bleeding(&self, id: u32) -> bool {
        self.ship(id).is_some_and(|s| s.alive && s.crew >= 1.0 && s.hull_hp < s.spec().hull * BLEED_HULL)
    }

    /// The captain has been bitten in the water: they bleed for a while.
    pub(crate) fn swimmer_bitten(&mut self, p: Vec2) {
        self.spill_blood(p, BITE);
        self.blood.swimmer_bleed = SWIMMER_BLEED_TICKS;
    }

    pub(crate) fn blood_tick(&mut self) {
        for s in &mut self.blood.slicks {
            s.amount *= DECAY;
        }
        self.blood.slicks.retain(|s| s.amount >= GONE);
        if self.tick % BLEED_EVERY != 0 {
            self.blood.swimmer_bleed = self.blood.swimmer_bleed.saturating_sub(1);
            return;
        }
        // the wounded aboard a badly holed ship bleed out through her, and leave a trail
        let wounded: Vec<(Vec2, f32)> = self
            .ships
            .iter()
            .filter(|s| s.alive && s.crew >= 1.0 && !s.is_longboat())
            .filter_map(|s| {
                let frac = (s.hull_hp / s.spec().hull).max(0.0);
                (frac < BLEED_HULL).then(|| (s.center(), BLEED_SHIP * (1.0 - frac / BLEED_HULL).max(0.25)))
            })
            .collect();
        for (p, a) in wounded {
            self.spill_blood(p, a);
        }
        // a bitten swimmer, while they're still in the water
        if self.blood.swimmer_bleed > 0 {
            self.blood.swimmer_bleed = self.blood.swimmer_bleed.saturating_sub(1);
            if self.diver.swimming {
                let p = self.diver.pos;
                self.spill_blood(p, BLEED_SWIMMER);
            } else {
                self.blood.swimmer_bleed = 0;
            }
        }
    }
}

/// How strongly a slick draws something at `p`.
fn scent(s: &Slick, p: Vec2) -> f32 {
    s.amount / (1.0 + s.pos.dist(p) * 0.1)
}
