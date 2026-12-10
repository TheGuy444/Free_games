//! Prizes: whether a pirate band means to sink a ship or take her, how a boarding ends, and
//! where a band finds the hands to man what it takes.
//!
//! - **Sink or take.** The first time a band sets on a ship it decides, once, for the whole
//!   fleet: shoot her to the bottom, or cripple her and board. A band with a real ship and
//!   room in its fleet wants her (60%), more so if she's a bigger hull than one they already
//!   sail (+15%); a full fleet only boards to plunder (25%); a small rig rarely tries (10%);
//!   and a band that can't spare a prize crew halves its odds. See [`PrizeConfig`].
//! - **Taking her.** Chain shot until she's slowed, then grape to thin her crew, holding
//!   round shot once her hull is low so she doesn't go down under them, and grapple once
//!   they outnumber her. If it drags on two minutes without a grapple, or their own hull
//!   falls under 45%, or the boarders are thrown back, they give up on her and sink her.
//! - **The boarding.** Crews fight it out on deck. Between pirates, a crew that's lost two
//!   thirds of its hands and is outnumbered two to one **strikes its colours**; boarders that
//!   have lost three fifths of theirs and are outnumbered **cut the grapples** and fall back.
//!   Fights with you aboard either ship go on to the last hand, as before.
//! - **Manning her.** Half the hands who struck are **pressed** into the winners' service. The
//!   prize needs a **prize crew** of 30% of her complement to sail: pressed men first, then
//!   hands drafted from the winner and the band's ships close by, none going below 60% of
//!   its own crew. She sails home under it to be manned.
//! - **Home island.** Every band's island keeps a pool of idle hands, drifters out of the
//!   Crown who wash up there: 30 on an Islet, 50 on an Isle, 80 on a Stronghold, half full
//!   when the band settles and filling from empty in 30 minutes. Ships refitting at home and
//!   new hulls coming off the slip draw their hands from it. NPC bands never pay or feed them.
//!   When the pool runs dry a ship lies **laid up** at home until it's at least 70% manned.

use crate::pirates::{secs, Stage};
use crate::ship::{Faction, Ship};
use crate::terrain::IslandKind;
use crate::world::{MsgKind, World};

/// Tuning for prizes, boarding and manning. Times are in sim ticks (0.6 s each).
#[derive(Clone, Debug)]
pub struct PrizeConfig {
    /// Chance a band means to take a ship rather than sink her, for a band ship of the medium
    /// tier or bigger with room in its fleet.
    pub take_chance: f32,
    /// The same with the fleet full: she'd only be stripped and scuttled, so it's for plunder.
    pub take_chance_full: f32,
    /// The same for a small rig, which can't keep a prize either.
    pub take_chance_small: f32,
    /// Added when she's a bigger hull than the smallest ship in the band's fleet.
    pub bigger_bonus: f32,
    /// Odds are multiplied by this when the band can't spare her a prize crew.
    pub short_handed: f32,
    /// A ship out to take her stops firing round shot once her hull is under this share.
    pub spare_below: f32,
    /// They grapple once they have this many hands for each of hers.
    pub board_odds: f32,
    /// Ticks of a fight to take her without a grapple before they give up and sink her.
    pub give_up_after: u64,
    /// Own hull share under which a ship stops trying to take her and fights to sink.
    pub give_up_hull: f32,
    /// Between pirates: a crew strikes when it's down to this share of the hands it had at the
    /// grapple and the other side has `strike_odds` times as many.
    pub strike_below: f32,
    pub strike_odds: f32,
    /// Boarders cut loose when they're down to this share of the hands they boarded with and
    /// the defenders outnumber them.
    pub repel_below: f32,
    /// Share of a crew that struck who join the winners.
    pub press_share: f32,
    /// Share of her complement a prize needs aboard to sail home (at least 2).
    pub prize_crew: f32,
    /// A band ship won't give up hands for a prize crew below this share of her own crew.
    pub donor_floor: f32,
    /// How far from the prize the band's other ships can send hands across.
    pub donor_radius: f32,
    /// Idle hands an island can hold: Islet, Isle, Stronghold.
    pub pool_cap: [f32; 3],
    /// Share of the pool there when the band settles.
    pub pool_start: f32,
    /// Ticks for an empty pool to fill.
    pub pool_fill_ticks: u64,
    /// With the pool dry, a ship waiting at home for hands puts to sea at this share.
    pub lay_up_crew: f32,
}

impl Default for PrizeConfig {
    fn default() -> Self {
        PrizeConfig {
            take_chance: 0.60,
            take_chance_full: 0.25,
            take_chance_small: 0.10,
            bigger_bonus: 0.15,
            short_handed: 0.5,
            spare_below: 0.35,
            board_odds: 1.25,
            give_up_after: secs(120),
            give_up_hull: 0.45,
            strike_below: 0.5,
            strike_odds: 1.5,
            repel_below: 0.4,
            press_share: 0.5,
            prize_crew: 0.3,
            donor_floor: 0.6,
            donor_radius: 25.0,
            pool_cap: [30.0, 50.0, 80.0],
            pool_start: 0.5,
            pool_fill_ticks: secs(30 * 60),
            lay_up_crew: 0.7,
        }
    }
}

/// What a band means to do with a ship it has set on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aim {
    Sink,
    Take,
}

/// One band's decision about one ship.
#[derive(Clone, Debug)]
pub struct Intent {
    pub band: u32,
    pub target: u32,
    pub aim: Aim,
    /// When they set on her, whether they've grappled her yet, and when they last fought her.
    pub since: u64,
    pub grappled: bool,
    pub seen: u64,
}

/// Running counts of how pirate fights end, for the labs and the world sims.
#[derive(Clone, Debug, Default)]
pub struct PrizeLog {
    /// Decisions made: out to take her, out to sink her.
    pub aimed_take: u32,
    pub aimed_sink: u32,
    /// Fights to take her that turned into fights to sink her.
    pub gave_up: u32,
    /// Boardings that ended with a crew striking, and boarders thrown back.
    pub struck: u32,
    pub repelled: u32,
    /// Prizes taken into a fleet, and prizes stripped and scuttled.
    pub kept: u32,
    pub scuttled: u32,
    /// Hands pressed from beaten crews, drafted across to prize crews, and drawn from island
    /// pools.
    pub pressed: u32,
    pub drafted: u32,
    pub recruited: u32,
    /// Ship-ticks spent laid up at home waiting on an empty pool.
    pub laid_up: u64,
}

/// The state of the prize rules: tuning, decisions in force, and the log.
#[derive(Clone, Debug, Default)]
pub struct Prizes {
    pub cfg: PrizeConfig,
    pub intents: Vec<Intent>,
    pub log: PrizeLog,
}

impl PrizeConfig {
    /// How many idle hands an island of this kind can hold.
    pub fn pool_cap(&self, kind: IslandKind) -> f32 {
        match kind {
            IslandKind::Stronghold => self.pool_cap[2],
            IslandKind::Isle => self.pool_cap[1],
            _ => self.pool_cap[0],
        }
    }

    /// Hands a prize of this complement needs aboard to sail.
    pub fn prize_crew_for(&self, complement: f32) -> f32 {
        (complement * self.prize_crew - 1e-3).ceil().max(2.0).min(complement)
    }
}

impl World {
    /// What `me`'s band means to do with `t`: None for a ship that isn't in a band (the old
    /// rule applies), otherwise the band's standing decision, made now if it's new.
    pub(crate) fn prize_aim(&mut self, me: &Ship, t: &Ship) -> Option<Aim> {
        if me.band == 0 || me.faction != Faction::Pirate || t.is_longboat() {
            return None;
        }
        let now = self.tick;
        if let Some(i) = self.prizes.intents.iter_mut().find(|i| i.band == me.band && i.target == t.id) {
            i.seen = now;
            let cfg = &self.prizes.cfg;
            // taking her has dragged on, or it's costing them too dear: sink her instead
            let slow = !i.grappled && now.saturating_sub(i.since) > cfg.give_up_after;
            if i.aim == Aim::Take && (slow || me.hull_ratio() < cfg.give_up_hull) {
                i.aim = Aim::Sink;
                self.prizes.log.gave_up += 1;
            }
            return Some(i.aim);
        }
        let p = self.take_odds(me, t);
        let aim = if self.rng.chance(p) { Aim::Take } else { Aim::Sink };
        match aim {
            Aim::Take => self.prizes.log.aimed_take += 1,
            Aim::Sink => self.prizes.log.aimed_sink += 1,
        }
        self.prizes.intents.push(Intent { band: me.band, target: t.id, aim, since: now, grappled: false, seen: now });
        Some(aim)
    }

    /// The chance `me`'s band sets out to take `t` rather than sink her.
    pub fn take_odds(&self, me: &Ship, t: &Ship) -> f32 {
        let cfg = &self.prizes.cfg;
        let Some(band) = self.band(me.band) else { return 0.0 };
        let tiers: Vec<u8> = band.members.iter().filter_map(|m| self.ship(m.ship)).map(|s| self.pirate_cfg.tier_of(s.kind)).collect();
        let best = tiers.iter().copied().max().unwrap_or(0);
        let room = band.members.len() < self.pirate_cfg.max_fleet;
        let mut p = if best == 0 {
            cfg.take_chance_small
        } else if room {
            cfg.take_chance
        } else {
            cfg.take_chance_full
        };
        let theirs = self.pirate_cfg.tier_of(t.kind);
        if best >= 1 && room && tiers.iter().any(|&x| x < theirs) {
            p += cfg.bigger_bonus;
        }
        if best >= 1 && room && self.spare_hands(me.band, me.center()) < cfg.prize_crew_for(t.spec().crew) {
            p *= cfg.short_handed;
        }
        p.clamp(0.0, 1.0)
    }

    /// Hands the band's ships near `at` could send across to a prize without going under the
    /// donor floor.
    pub fn spare_hands(&self, band: u32, at: sg_engine::math::Vec2) -> f32 {
        let Some(b) = self.band(band) else { return 0.0 };
        let floor = self.prizes.cfg.donor_floor;
        b.members
            .iter()
            .filter_map(|m| self.ship(m.ship))
            .filter(|s| s.center().dist(at) < self.prizes.cfg.donor_radius && self.pirate_cfg.tier_of(s.kind) >= 1)
            .map(|s| (s.crew - (s.spec().crew * floor).ceil()).max(0.0).floor())
            .sum()
    }

    /// A band ship has grappled `target`.
    pub(crate) fn note_grapple(&mut self, a: u32, target: u32) {
        let Some(band) = self.ship(a).map(|s| s.band) else { return };
        if let Some(i) = self.prizes.intents.iter_mut().find(|i| i.band == band && i.target == target) {
            i.grappled = true;
        }
    }

    /// Boarders from `a` were thrown back off `target`: the band will sink her now.
    pub(crate) fn note_repelled(&mut self, a: u32, target: u32) {
        self.prizes.log.repelled += 1;
        let Some(band) = self.ship(a).map(|s| s.band) else { return };
        if let Some(i) = self.prizes.intents.iter_mut().find(|i| i.band == band && i.target == target) {
            if i.aim == Aim::Take {
                i.aim = Aim::Sink;
                self.prizes.log.gave_up += 1;
            }
        }
    }

    /// Whether a boarding between pirates ends early, given the crews each side grappled with:
    /// Some((winner, loser, struck)) where `struck` means the loser struck its colours (rather
    /// than the boarders falling back, which isn't a capture at all: winner is then the ship
    /// that held). Fights with the player aboard either ship go to the last hand.
    pub(crate) fn boarding_breaks(&self, a: u32, b: u32, a0: f32, b0: f32) -> Option<(u32, u32, bool)> {
        if a == self.player || b == self.player {
            return None;
        }
        let (sa, sb) = (self.ship(a)?, self.ship(b)?);
        let cfg = &self.prizes.cfg;
        if sb.crew < b0 * cfg.strike_below && sa.crew >= sb.crew * cfg.strike_odds {
            return Some((a, b, true));
        }
        if sa.crew < a0 * cfg.repel_below && sb.crew > sa.crew {
            return Some((b, a, false));
        }
        None
    }

    /// A band ship has taken `prize` with `survivors` of her crew still standing. Press some of
    /// them, and put a prize crew aboard from them and from the band's ships close by.
    /// Returns the hands aboard her.
    pub(crate) fn man_prize(&mut self, winner: u32, prize: u32, survivors: f32) -> f32 {
        let cfg = self.prizes.cfg.clone();
        let (Some(_), Some(pi)) = (self.ship_idx(winner), self.ship_idx(prize)) else { return 0.0 };
        let pressed = self.rng.round_stochastic(survivors * cfg.press_share) as f32;
        let complement = self.ships[pi].spec().crew;
        let need = cfg.prize_crew_for(complement);
        let mut aboard = pressed.min(complement);
        self.prizes.log.pressed += aboard as u32;
        // the winner first, then the rest of the band close by, the best-manned first
        let at = self.ships[pi].center();
        let band = self.ship(winner).map(|s| s.band).unwrap_or(0);
        let mut donors: Vec<u32> =
            self.band(band).map(|b| b.members.iter().map(|m| m.ship).filter(|&s| s != prize && s != winner).collect()).unwrap_or_default();
        donors.sort_by(|x, y| {
            let r = |id: u32| self.ship(id).map(|s| s.crew_ratio()).unwrap_or(0.0);
            r(*y).partial_cmp(&r(*x)).unwrap()
        });
        donors.insert(0, winner);
        for d in donors {
            if aboard >= need {
                break;
            }
            let Some(di) = self.ship_idx(d) else { continue };
            let s = &self.ships[di];
            // the winner's alongside her; the rest send boats if they're close and can spare them
            if d != winner && (s.center().dist(at) > cfg.donor_radius || self.pirate_cfg.tier_of(s.kind) == 0) {
                continue;
            }
            let keep = (s.spec().crew * cfg.donor_floor).ceil().max(1.0);
            let give = (s.crew - keep).floor().max(0.0).min(need - aboard);
            self.ships[di].crew -= give;
            aboard += give;
            self.prizes.log.drafted += give as u32;
        }
        let aboard = aboard.max(1.0);
        self.ships[pi].crew = aboard;
        aboard
    }

    /// Hands from a band's island pool for a ship that's short: up to `want`, as many as the
    /// pool has. Returns how many came.
    pub(crate) fn draw_hands(&mut self, band: usize, want: f32) -> f32 {
        let have = self.bands[band].hands.floor();
        let n = want.max(0.0).min(have).floor();
        self.bands[band].hands -= n;
        self.prizes.log.recruited += n as u32;
        n
    }

    /// The island pool for a band settling `island`, before it's been touched.
    pub fn fresh_pool(&self, island: usize) -> f32 {
        let cfg = &self.prizes.cfg;
        cfg.pool_cap(self.terrain.islands[island].kind) * cfg.pool_start
    }

    /// Whether a ship lying off home is manned enough to go back out: full, or at the lay-up
    /// share with the pool dry.
    pub(crate) fn manned_enough(&self, band: usize, crew: f32, full: f32) -> bool {
        crew >= full - 0.01 || (self.bands[band].hands < 1.0 && crew >= full * self.prizes.cfg.lay_up_crew - 0.01)
    }

    /// Fill the island pools and forget decisions about ships no longer being fought.
    pub(crate) fn prizes_tick(&mut self) {
        let fill = self.prizes.cfg.pool_fill_ticks.max(1) as f32;
        for b in 0..self.bands.len() {
            if !self.bands[b].settled {
                continue;
            }
            let cap = self.prizes.cfg.pool_cap(self.terrain.islands[self.bands[b].home].kind);
            let h = &mut self.bands[b].hands;
            *h = (*h + cap / fill).min(cap);
            let laid_up = self.bands[b].members.iter().filter(|m| m.stage == Stage::Repairing).count();
            if self.bands[b].hands < 1.0 {
                self.prizes.log.laid_up += laid_up as u64;
            }
        }
        if self.tick % 20 == 0 {
            let now = self.tick;
            let live: Vec<u32> = self.bands.iter().map(|b| b.id).collect();
            let ships = &self.ships;
            self.prizes.intents.retain(|i| {
                live.contains(&i.band)
                    && now.saturating_sub(i.seen) < 120
                    && ships.iter().any(|s| s.id == i.target && s.alive && s.sinking.is_none() && s.band != i.band)
            });
        }
    }

    /// Say so if the player is close.
    pub(crate) fn prize_news(&mut self, at: sg_engine::math::Vec2, text: String) {
        if self.player_ship().map(|s| s.center().dist(at) < 40.0).unwrap_or(false) {
            self.msg(text, MsgKind::Info);
        }
    }
}
