//! The building blocks every captain's brain is made of. A brain (`roles::ROLES`, and the
//! band, company, outpost and consort brains in their own modules) decides *what* she's about;
//! these decide *how*: when to give up on a target, who to pick next, how to fight a ship by
//! her [`Doctrine`], how to keep station on a leader, how to sweep a band's island for its ships.
//!
//! Each block rolls no dice of its own unless the caller hands it some, so a brain built from
//! them keeps a fixed seed playing out the same.

use super::{Ai, Plan, Role};
use crate::prizes::Aim;
use crate::ship::{Ammo, Ship};
use crate::world::World;
use sg_engine::math::{v2, Dir8, Vec2};

/// How a captain fights a ship once she's chosen one ([`World::engage`]). Each role's comes
/// from its row in `roles::ROLES`; [`World::doctrine`] is the one place anything about her
/// own ship (a refit, an upgrade) will change it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Doctrine {
    /// Below this share of her hull she breaks off and runs, firing as she goes.
    pub flee_below: f32,
    /// Whether she'll board. A captain who won't still closes as if to (she wants the kill),
    /// but loads round shot and never grapples.
    pub boards: bool,
    /// With no band's mind made up about the prize (`prizes.rs`), she boards a slowed ship
    /// when she has this many times her hands.
    pub board_odds: f32,
    /// Closing to board: full sail until she's this close.
    pub board_close: f32,
    /// Chain shot to strip a rig that's still above this share, when she outmans her.
    pub chain_above: f32,
    /// Further off than this she closes on where the target's going; nearer, she lies
    /// broadside on.
    pub close_in: f32,
    /// Broadside on, she edges away inside the first and in beyond the second.
    pub stand_off: (f32, f32),
    /// Broadside on, she shortens sail inside this.
    pub ease_inside: f32,
    /// With guns that outreach her target's (`upgrades::GUNS`), she holds off between their
    /// reach and her own and pounds her from where she can't answer.
    pub kites: bool,
}

impl Doctrine {
    /// Ship-to-ship in a line: run out the guns, strip the rig, then the hull, and board a
    /// slowed ship she outmans. Every role that fights by `engage` sails by it today.
    pub const LINE: Doctrine = Doctrine {
        flee_below: 0.25,
        boards: true,
        board_odds: 1.25,
        board_close: 4.0,
        chain_above: 0.45,
        close_in: 6.5,
        stand_off: (2.8, 5.0),
        ease_inside: 4.5,
        kites: true,
    };

    /// The line, but never boarding: she's paid to sink them, not take prizes.
    pub const SINK: Doctrine = Doctrine { boards: false, ..Doctrine::LINE };

    /// This doctrine for a ship whose guns reach `reach` times as far as stock and whose plate
    /// keeps `nerve` times the share of hull she'd run at.
    pub fn fitted(self, reach: f32, nerve: f32) -> Doctrine {
        Doctrine {
            flee_below: self.flee_below * nerve,
            close_in: self.close_in * reach,
            stand_off: (self.stand_off.0 * reach, self.stand_off.1 * reach),
            ease_inside: self.ease_inside * reach,
            ..self
        }
    }

    /// Whether she holds off out of `t`'s reach: she `kites`, and her guns outreach the target's.
    pub fn stands_off(&self, me: &Ship, t: &Ship) -> bool {
        self.kites && me.range_of(Ammo::Round) > t.range_of(Ammo::Round) * 1.06
    }

    /// Against this particular ship: `me` and `t` sized up by their guns and plate.
    ///
    /// - She **outreaches** her (and `kites`): she stands off just outside the target's reach
    ///   and inside her own, and closes only that far.
    /// - She's **outreached**: she closes fast and fights close, inside the long guns' best
    ///   range, where her own reach no longer matters.
    /// - The target is **plated**: round shot does less against her hull, so a captain strips
    ///   her rig longer with chain, and one who boards does it on shorter odds (the deck isn't
    ///   plated).
    pub fn against(self, me: &Ship, t: &Ship) -> Doctrine {
        let mut d = self;
        let mine = me.range_of(Ammo::Round);
        let theirs = t.range_of(Ammo::Round);
        if d.stands_off(me, t) {
            let lo = (theirs + 0.4).min(mine * 0.85);
            d.stand_off = (d.stand_off.0.max(lo), (mine * 0.92).max(lo + 0.6));
            d.close_in = d.close_in.max(mine * 0.95);
            d.ease_inside = d.ease_inside.max(lo);
        } else if theirs > mine * 1.06 {
            d.close_in = d.close_in.min(mine * 0.7);
            d.stand_off = (d.stand_off.0 * 0.8, d.stand_off.1 * 0.8);
        }
        let shot = t.plate_def().shot;
        d.chain_above *= shot;
        d.board_odds *= shot.sqrt();
        d
    }
}

/// When a captain gives up on her target ([`World::keep_target`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leash {
    /// She lets go once the target's further than this.
    pub range: f32,
    /// Ticks she keeps after a target out of reach before she lets go (0: at once).
    pub patience: u32,
    /// Strict: the target must still be able to fight back and be her enemy. Otherwise it's
    /// enough that she can still be shot at.
    pub strict: bool,
    /// When she lets go she forgets her route as well, and plans afresh.
    pub forget_route: bool,
}

/// A recent shot from this ship counts for this many ticks.
const SHOT_US_TICKS: u64 = 60;

impl World {
    /// The fighting doctrine of the ship at `si`, sailing in `role`: the role's own, fitted to
    /// her guns and plate (`upgrades`). Guns that reach further fight from further off; plate
    /// keeps her in the fight longer. Stock guns and bare planking leave it as the role has it.
    pub(crate) fn doctrine(&self, si: usize, role: Role) -> Doctrine {
        let base = role.def().doctrine.unwrap_or(Doctrine::LINE);
        let s = &self.ships[si];
        base.fitted(s.gun_def().range, s.plate_def().nerve)
    }

    /// Who shot at her lately, if anyone.
    pub(crate) fn shot_us(&self, me: &Ship) -> Option<u32> {
        me.last_hit_by.filter(|_| self.tick.saturating_sub(me.last_hit_tick) < SHOT_US_TICKS)
    }

    /// Keep her target on a leash: let it go when it's gone, out of reach, no longer worth it
    /// (by `leash`), or the brain says she's strayed too far (`in_bounds` false: let go at once).
    pub(crate) fn keep_target(&self, si: usize, ai: &mut Ai, leash: Leash, in_bounds: bool) {
        let Some(t) = ai.target else { return };
        let me = &self.ships[si];
        let c = me.center();
        let target = self.ship(t);
        let keep = target
            .map(|t| (!leash.strict || (t.can_fight() && self.hostile(me, t))) && self.attackable(t) && t.center().dist(c) < leash.range)
            .unwrap_or(false)
            && in_bounds;
        if keep {
            if leash.patience > 0 {
                ai.lost_target = 0;
            }
            return;
        }
        let drop = if leash.patience == 0 {
            true
        } else {
            ai.lost_target += 1;
            ai.lost_target > leash.patience || target.is_none() || !in_bounds
        };
        if drop {
            ai.target = None;
            if leash.patience > 0 {
                ai.lost_target = 0;
            }
            if leash.forget_route {
                ai.goal = None;
                ai.path.clear();
            }
        }
    }

    /// The best ship for her to fight: of those afloat, able to fight back, hostile and in
    /// reach of her guns that `wants` (given the ship, how far off, and whether it shot at her
    /// lately), the nearest, with `shot_bonus` off the distance of whoever shot at her.
    pub(crate) fn pick_target(&self, si: usize, shot_bonus: f32, wants: impl Fn(&Ship, f32, bool) -> bool) -> Option<u32> {
        let me = &self.ships[si];
        let c = me.center();
        let shooter = self.shot_us(me);
        let mut best: Option<(u32, f32)> = None;
        for t in &self.ships {
            if t.id == me.id || !t.can_fight() || !self.attackable(t) || !self.hostile(me, t) {
                continue;
            }
            let d = t.center().dist(c);
            let shot = shooter == Some(t.id);
            if !wants(t, d, shot) {
                continue;
            }
            let score = d - if shot { shot_bonus } else { 0.0 };
            if best.map(|b| score < b.1).unwrap_or(true) {
                best = Some((t.id, score));
            }
        }
        best.map(|b| b.0)
    }

    /// Fight a chosen ship by `doc`: run when beaten, board when she's slowed and outmanned,
    /// otherwise chain her rig and then round-shot her hull from a broadside.
    pub(crate) fn engage(&mut self, si: usize, tid: u32, doc: Doctrine) -> Plan {
        let mut plan = self.engage_line(si, tid, doc);
        if !doc.boards && plan.board.take().is_some() {
            plan.ammo = Ammo::Round;
        }
        plan
    }

    fn engage_line(&mut self, si: usize, tid: u32, doc: Doctrine) -> Plan {
        let me = self.ships[si].clone();
        let c = me.center();
        let mut plan = Plan::under(2);
        let Some(t) = self.ship(tid).cloned() else { return plan };
        // sized up against her guns and plate
        let doc = doc.against(&me, &t);
        let tc = t.center();
        let rel = tc - c;
        let d = rel.len();

        // flee when badly hurt
        if me.hull_ratio() < doc.flee_below && !t.is_longboat() {
            plan.steer = Some(c - rel.norm() * 10.0);
            plan.sail = 2;
            plan.fire_at = Some(tid);
            return plan;
        }

        let target_slow = t.speed_now < 0.45 || t.sail == 0 || t.sail_ratio() < 0.35;
        // a band has made up its mind to sink her or take her (`prizes.rs`); anyone else boards
        // when she's slowed and they outnumber her
        let aim = self.prize_aim(&me, &t);
        let odds = self.prizes.cfg.board_odds;
        let want_board = t.is_longboat()
            || t.crew < 1.0
            || match aim {
                None => target_slow && me.crew >= t.crew * doc.board_odds,
                Some(Aim::Sink) => false,
                Some(Aim::Take) => target_slow && me.crew >= t.crew * odds,
            };
        if want_board {
            plan.steer = Some(tc + t.facing.vec() * 0.8);
            plan.sail = if d > doc.board_close { 2 } else { 1 };
            plan.ammo = Ammo::Grape;
            plan.board = Some(tid);
            plan.fire_at = if t.is_longboat() { None } else { Some(tid) };
            return plan;
        }
        // shoot to slow, then to kill; or, out to take her, slow her, thin her crew and spare
        // her hull
        plan.ammo = match aim {
            Some(Aim::Take) if !target_slow => Ammo::Chain,
            Some(Aim::Take) if t.hull_ratio() < self.prizes.cfg.spare_below || me.crew < t.crew * odds => Ammo::Grape,
            Some(Aim::Take) => Ammo::Round,
            Some(Aim::Sink) => Ammo::Round,
            None if t.sail_ratio() > doc.chain_above && me.crew > t.crew => Ammo::Chain,
            None => Ammo::Round,
        };
        // standing off, she may be past where chain and grape carry: round shot, then
        if doc.stands_off(&me, &t) && d > me.range_of(plan.ammo) && d <= me.range_of(Ammo::Round) {
            plan.ammo = Ammo::Round;
        }
        plan.fire_at = Some(tid);
        if d > doc.close_in {
            plan.steer = Some(tc + t.facing.vec() * (t.speed_now * 3.0));
            plan.sail = 2;
        } else {
            // present a broadside: steer perpendicular to the target bearing
            let h1 = Dir8::from_vec(rel.perp());
            let h2 = h1.rot(4);
            let score = |h: Dir8| self.wind_factor(h) - 0.15 * Dir8::steps_between(h, me.facing) as f32;
            let h = if score(h1) >= score(h2) { h1 } else { h2 };
            let mut dirv = h.vec();
            if d < doc.stand_off.0 {
                dirv = (dirv - rel.norm() * 0.8).norm();
            } else if d > doc.stand_off.1 {
                dirv = (dirv + rel.norm() * 0.5).norm();
            }
            plan.steer = Some(c + dirv * 6.0);
            plan.sail = if d < doc.ease_inside { 1 } else { 2 };
        }
        plan
    }

    /// Her station in a line abreast-and-astern of `leader`: `slot` 1 and 2 off her quarters,
    /// 3 and 4 a little further back, and so on (a band's escorts, your consorts).
    pub(crate) fn station_off(leader: &Ship, slot: usize) -> Vec2 {
        let side = if slot % 2 == 0 { -1.0 } else { 1.0 };
        let k = crate::ship::HULL_SCALE;
        let back = leader.spec().length * 0.5 + (2.5 + 2.0 * ((slot - 1) / 2) as f32) * k;
        leader.center() - leader.facing.vec() * back + leader.facing.rot(2).vec() * (1.8 * k * side)
    }

    /// Keep `station` on `leader`: make for it, and once there, sail along with her.
    /// Returns (steer to, sail).
    pub(crate) fn hold_station(&self, si: usize, station: Vec2, leader: &Ship) -> (Vec2, u8) {
        let c = self.ships[si].center();
        let d = station.dist(c);
        if d > 2.0 {
            (station, if d > 5.0 { 2 } else { 1 })
        } else {
            (c + leader.facing.vec() * 4.0, leader.sail.min(1))
        }
    }

    /// Sweep a band's island for its ships: make for the nearest of them lying near it, or, with
    /// none there, for open water round it (a fresh spot, at the bearing `roll` gives, each time
    /// she gets where she was going or finds herself far from it). Returns (steer to, sail).
    pub(crate) fn sweep_island(&mut self, si: usize, ai: &mut Ai, band: u32, island: usize, roll: fn(&mut World) -> f32) -> (Option<Vec2>, u8) {
        let me = &self.ships[si];
        let (c, kind) = (me.center(), me.kind);
        let isl = &self.terrain.islands[island];
        let (home, home_r) = (isl.center, isl.radius);
        let near: Option<Vec2> = self
            .band(band)
            .map(|b| b.members.iter().filter_map(|m| self.ship(m.ship)).map(|s| s.center()).filter(|p| p.dist(home) < home_r + 30.0))
            .and_then(|it| it.min_by(|a, b| a.dist(c).partial_cmp(&b.dist(c)).unwrap()));
        let goal = match near {
            Some(p) => Some((p.x as i32, p.y as i32)),
            None => {
                let reached = ai.goal.map(|g| self.arrived(si, g, 4.0)).unwrap_or(true);
                if reached || ai.goal.map(|g| v2(g.0 as f32, g.1 as f32).dist(home) > home_r + 30.0).unwrap_or(true) {
                    let a = roll(self) * std::f32::consts::TAU;
                    self.sea_room_near(home + v2(a.cos(), a.sin()) * (home_r + 8.0), kind, 10.0)
                } else {
                    ai.goal
                }
            }
        };
        let steer = goal.and_then(|g| self.follow_path(si, ai, g));
        (steer, if c.dist(home) < home_r + 20.0 { 1 } else { 2 })
    }
}
