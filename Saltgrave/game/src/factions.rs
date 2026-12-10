//! Pirate factions. When a band settles an island within `region_radius` of another band's, the
//! two either make common cause (an alliance) or go to war for the region. Allies don't fight
//! each other, and a fleet under fire sends up a signal flare: every allied fleet within
//! `flare_radius` of it comes about and sails to its help, so a skirmish can draw in whole
//! alliances and turn into a full pirate war.
//!
//! Fleets keep their limits (5 ships to a fleet, one fleet to an island); an alliance is a pact
//! between fleets, not a bigger fleet. What stops everything ending up one great faction is
//! mutiny: once a day every ship in a fleet that belongs to an alliance rolls `mutiny_chance`
//! (5%). A mutinous escort breaks away under her own colours as a new band and makes for an
//! unclaimed island; a mutinous flagship overthrows the band's pact and takes the whole fleet
//! out of the alliance. Either way the mutineers are at war with the alliance they left.
//!
//! Factions roll their own dice (`Factions::rng`), so they never shift the rest of the world's.

use crate::ai::{Ai, Role};
use crate::clock::DAY_TICKS;
use crate::pirates::{band_color, secs, Band, Member, Stage};
use crate::ship::Faction;
use crate::world::{Event, MsgKind, World};
use sg_engine::math::Vec2;
use sg_engine::rng::Rng;

/// Tuning for factions. Times are in sim ticks (0.6 s each).
#[derive(Clone, Debug)]
pub struct FactionConfig {
    /// Bands whose home islands are closer than this share a region: they ally or go to war.
    pub region_radius: f32,
    /// Chance two neighbouring bands ally rather than go to war.
    pub ally_chance: f32,
    /// How far from a flare an allied fleet will come to help.
    pub flare_radius: f32,
    /// How long a flare's call stands (while the attacker is still afloat).
    pub flare_ticks: u64,
    /// A band sends up no new flare this soon after its last.
    pub flare_cooldown: u64,
    /// Chance, once a day, that a ship in an alliance's fleet mutinies.
    pub mutiny_chance: f32,
    /// Ticks between mutiny rolls (one sim day).
    pub mutiny_every: u64,
    /// Share of a ship's hands lost in the fight on deck when she mutinies.
    pub mutiny_losses: f32,
    /// Chance a band at war sends its next patrol to the nearest enemy island.
    pub war_hunt_chance: f32,
}

impl Default for FactionConfig {
    fn default() -> Self {
        FactionConfig {
            region_radius: 60.0,
            ally_chance: 0.5,
            flare_radius: 60.0,
            flare_ticks: secs(90),
            flare_cooldown: secs(45),
            mutiny_chance: 0.05,
            mutiny_every: DAY_TICKS,
            mutiny_losses: 0.2,
            war_hunt_chance: 0.35,
        }
    }
}

/// A pact between neighbouring bands. Always two or more bands; it dissolves when it's down to one.
#[derive(Clone, Debug)]
pub struct Alliance {
    pub id: u32,
    pub name: String,
    pub color: u32,
    /// Band ids, founders first.
    pub bands: Vec<u32>,
}

/// A band calling for help: a flare over one of its ships.
#[derive(Clone, Debug)]
pub struct Flare {
    pub band: u32,
    pub alliance: u32,
    pub pos: Vec2,
    /// Who they're fighting.
    pub attacker: u32,
    pub tick: u64,
    /// Bands that have come about to answer it.
    pub answered: Vec<u32>,
}

/// What factions have done this game (for tuning and the logs).
#[derive(Clone, Debug, Default)]
pub struct FactionLog {
    pub alliances: u32,
    pub joined: u32,
    pub wars: u32,
    pub flares: u32,
    pub answered: u32,
    pub mutinies: u32,
    /// Escorts that broke away as a band of their own.
    pub broke_away: u32,
    /// Flagships whose mutiny took the whole band out of its alliance.
    pub left: u32,
    pub dissolved: u32,
    pub biggest: usize,
}

#[derive(Clone, Debug)]
pub struct Factions {
    pub cfg: FactionConfig,
    pub alliances: Vec<Alliance>,
    /// Pairs of band ids at war (smaller id first).
    pub wars: Vec<(u32, u32)>,
    pub flares: Vec<Flare>,
    pub next_id: u32,
    pub rng: Rng,
    pub log: FactionLog,
}

impl Factions {
    pub fn new(seed: u64) -> Factions {
        Factions {
            cfg: FactionConfig::default(),
            alliances: Vec::new(),
            wars: Vec::new(),
            flares: Vec::new(),
            next_id: 1,
            rng: Rng::new(seed ^ 0xfac7_10e5),
            log: Default::default(),
        }
    }

    pub fn alliance(&self, id: u32) -> Option<&Alliance> {
        self.alliances.iter().find(|a| a.id == id)
    }

    /// The alliance a band belongs to (0 for none).
    pub fn alliance_of(&self, band: u32) -> u32 {
        if band == 0 {
            return 0;
        }
        self.alliances.iter().find(|a| a.bands.contains(&band)).map(|a| a.id).unwrap_or(0)
    }

    pub fn allied(&self, a: u32, b: u32) -> bool {
        a != b && a != 0 && b != 0 && {
            let fa = self.alliance_of(a);
            fa != 0 && fa == self.alliance_of(b)
        }
    }

    pub fn at_war(&self, a: u32, b: u32) -> bool {
        let k = (a.min(b), a.max(b));
        self.wars.contains(&k)
    }

    /// Everyone a band is at war with.
    pub fn enemies(&self, band: u32) -> Vec<u32> {
        self.wars
            .iter()
            .filter_map(|&(a, b)| {
                if a == band {
                    Some(b)
                } else if b == band {
                    Some(a)
                } else {
                    None
                }
            })
            .collect()
    }

    /// A band and its allies.
    pub fn side(&self, band: u32) -> Vec<u32> {
        match self.alliance(self.alliance_of(band)) {
            Some(a) => a.bands.clone(),
            None => vec![band],
        }
    }

    fn add_war(&mut self, a: u32, b: u32) {
        if a == b || self.at_war(a, b) {
            return;
        }
        self.wars.push((a.min(b), a.max(b)));
    }

    /// War between two bands and everyone allied to either.
    pub fn declare_war(&mut self, a: u32, b: u32) {
        let (sa, sb) = (self.side(a), self.side(b));
        for &x in &sa {
            for &y in &sb {
                self.add_war(x, y);
            }
        }
    }

    /// A band joins an alliance and takes up its wars; the alliance takes up the band's.
    fn join(&mut self, band: u32, alliance: u32) {
        let Some(ai) = self.alliances.iter().position(|a| a.id == alliance) else { return };
        let members = self.alliances[ai].bands.clone();
        let theirs: Vec<u32> = members.iter().flat_map(|&m| self.enemies(m)).collect();
        let mine = self.enemies(band);
        for e in theirs {
            self.add_war(band, e);
        }
        for e in mine {
            for &m in &members {
                self.add_war(m, e);
            }
        }
        self.alliances[ai].bands.push(band);
        let n = self.alliances[ai].bands.len();
        self.log.biggest = self.log.biggest.max(n);
    }

    /// A band leaves its alliance (keeping the wars it had). An alliance down to one band
    /// dissolves. Returns the alliance it left, if any.
    pub fn leave(&mut self, band: u32) -> Option<Alliance> {
        let ai = self.alliances.iter().position(|a| a.bands.contains(&band))?;
        self.alliances[ai].bands.retain(|&b| b != band);
        let left = self.alliances[ai].clone();
        if self.alliances[ai].bands.len() < 2 {
            self.alliances.remove(ai);
            self.log.dissolved += 1;
        }
        Some(left)
    }

    /// A band is finished: it drops out of every pact and war.
    fn forget(&mut self, band: u32) {
        self.leave(band);
        self.wars.retain(|&(a, b)| a != band && b != band);
        self.flares.retain(|f| f.band != band);
    }
}

/// How two neighbours settled things.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pact {
    Allied,
    War,
}

impl World {
    /// Whether two bands are allied (never true for a band and itself, or band 0).
    pub fn allied(&self, a: u32, b: u32) -> bool {
        self.factions.allied(a, b)
    }

    /// Bands are at war (a feud for the region, or mutineers and the alliance they left).
    pub fn at_war(&self, a: u32, b: u32) -> bool {
        self.factions.at_war(a, b)
    }

    /// The alliance a band sails under, if any.
    pub fn band_alliance(&self, band: u32) -> Option<&crate::factions::Alliance> {
        self.factions.alliance(self.factions.alliance_of(band))
    }

    /// A band has reached its island and laid claim to it: settle things with every settled
    /// band whose island is in the same region, nearest first. Each one, they either ally or go
    /// to war. Bands already at war stay at war, and a band only belongs to one alliance, so
    /// two bands already in different alliances can only fight.
    pub fn band_settled(&mut self, band: u32) {
        let Some(me) = self.band(band) else { return };
        let here = self.terrain.islands[me.home].center;
        let r = self.factions.cfg.region_radius;
        let mut near: Vec<(u32, f32)> = self
            .bands
            .iter()
            .filter(|o| o.id != band && o.settled)
            .map(|o| (o.id, self.terrain.islands[o.home].center.dist(here)))
            .filter(|&(_, d)| d < r)
            .collect();
        near.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        for (other, _) in near {
            if self.factions.allied(band, other) || self.factions.side(other).iter().any(|&o| self.factions.at_war(band, o)) {
                continue;
            }
            let ally = self.factions.rng.chance(self.factions.cfg.ally_chance);
            self.settle_pact(band, other, if ally { Pact::Allied } else { Pact::War });
        }
    }

    /// Settle two bands as allies or enemies. Bands in two different alliances can't ally: they
    /// go to war instead. Returns what came of it.
    pub fn settle_pact(&mut self, a: u32, b: u32, want: Pact) -> Pact {
        let (fa, fb) = (self.factions.alliance_of(a), self.factions.alliance_of(b));
        let pact = if want == Pact::Allied && (fa == 0 || fb == 0 || fa == fb) && !self.factions.at_war(a, b) { Pact::Allied } else { Pact::War };
        let name = |w: &World, id: u32| w.band(id).map(|x| x.name.clone()).unwrap_or_default();
        let (na, nb) = (name(self, a), name(self, b));
        let at = self.band(a).map(|x| self.terrain.islands[x.home].center);
        let heard = at.map(|p| self.player_ship().map(|s| s.center().dist(p) < 80.0).unwrap_or(false)).unwrap_or(false);
        if pact == Pact::War {
            self.factions.declare_war(a, b);
            self.factions.log.wars += 1;
            if heard {
                self.msg(format!("{} and {} have claimed islands in the same waters: it's war for the region", na, nb), MsgKind::Warn);
            }
            return pact;
        }
        match (fa, fb) {
            (0, 0) => {
                let id = self.factions.next_id;
                self.factions.next_id += 1;
                let isl = self.band(b).map(|x| self.terrain.islands[x.home].name.clone()).unwrap_or_default();
                let color = band_color(b);
                // the founder's wars are the alliance's now
                self.factions.alliances.push(Alliance { id, name: format!("the Brethren of {}", isl), color, bands: vec![b] });
                self.factions.join(a, id);
                self.factions.log.alliances += 1;
                if heard {
                    self.msg(format!("{} and {} make common cause: {}", na, nb, self.factions.alliance(id).unwrap().name), MsgKind::Warn);
                }
            }
            (0, f) | (f, 0) => {
                let joiner = if fa == 0 { a } else { b };
                self.factions.join(joiner, f);
                self.factions.log.joined += 1;
                if heard {
                    let (jn, an) = (name(self, joiner), self.factions.alliance(f).map(|x| x.name.clone()).unwrap_or_default());
                    self.msg(format!("{} throw in with {}", jn, an), MsgKind::Warn);
                }
            }
            _ => {}
        }
        pact
    }

    /// The flare an allied band has sent up that this band could answer from `c`: (where it
    /// went up, who they're fighting). Nearest first.
    pub(crate) fn flare_call(&self, band: &Band, c: Vec2) -> Option<(Vec2, u32)> {
        let r = self.factions.cfg.flare_radius;
        self.factions
            .flares
            .iter()
            .filter(|f| f.band != band.id && self.factions.allied(f.band, band.id) && f.pos.dist(c) < r)
            .filter(|f| self.ship(f.attacker).map(|t| t.can_fight() && t.band != band.id && !self.allied(t.band, band.id)).unwrap_or(false))
            .min_by(|a, b| a.pos.dist(c).partial_cmp(&b.pos.dist(c)).unwrap())
            .map(|f| (f.pos, f.attacker))
    }

    /// A band comes about for an ally's flare (counted once per flare).
    pub(crate) fn answer_flare(&mut self, band: u32, pos: Vec2, c: Vec2) {
        let Some(f) = self.factions.flares.iter_mut().find(|f| f.pos == pos) else { return };
        if f.answered.contains(&band) {
            return;
        }
        f.answered.push(band);
        let caller = f.band;
        self.factions.log.answered += 1;
        if self.player_ship().map(|s| s.center().dist(c) < 40.0 || s.center().dist(pos) < 40.0).unwrap_or(false) {
            let (bn, cn) = (self.band(band).map(|x| x.name.clone()).unwrap_or_default(), self.band(caller).map(|x| x.name.clone()).unwrap_or_default());
            self.msg(format!("{} see the flare and come about to help {}", bn, cn), MsgKind::Bad);
        }
    }

    /// The nearest island of a band this one is at war with, for a patrol that goes hunting.
    pub(crate) fn war_target(&mut self, band: u32, from: Vec2) -> Option<Vec2> {
        let enemies = self.factions.enemies(band);
        if enemies.is_empty() || !self.factions.rng.chance(self.factions.cfg.war_hunt_chance) {
            return None;
        }
        self.bands
            .iter()
            .filter(|o| o.settled && enemies.contains(&o.id))
            .map(|o| self.terrain.islands[o.home].center)
            .min_by(|a, b| a.dist(from).partial_cmp(&b.dist(from)).unwrap())
    }

    pub(crate) fn factions_tick(&mut self) {
        // finished bands drop out of their pacts and wars
        let gone: Vec<u32> = {
            let f = &self.factions;
            let mut ids: Vec<u32> = f.alliances.iter().flat_map(|a| a.bands.iter().copied()).collect();
            ids.extend(f.wars.iter().flat_map(|&(a, b)| [a, b]));
            ids.sort();
            ids.dedup();
            ids.into_iter().filter(|&id| self.band(id).is_none()).collect()
        };
        for id in gone {
            self.factions.forget(id);
        }
        self.flare_tick();
        let every = self.factions.cfg.mutiny_every.max(1);
        if self.tick > 0 && self.tick % every == 0 {
            self.mutiny_roll();
        }
    }

    /// A band in an alliance with a ship just hit by an enemy sends up a flare over her. Flares
    /// burn out after `flare_ticks`, or as soon as the ship they're fighting is gone.
    fn flare_tick(&mut self) {
        let now = self.tick;
        let cfg = self.factions.cfg.clone();
        let live = |w: &World, f: &Flare| now < f.tick + cfg.flare_ticks && w.ship(f.attacker).map(|t| t.can_fight()).unwrap_or(false);
        let keep: Vec<bool> = self.factions.flares.iter().map(|f| live(self, f)).collect();
        let mut k = keep.into_iter();
        self.factions.flares.retain(|_| k.next().unwrap());
        let mut fire = Vec::new();
        for band in &self.bands {
            let alliance = self.factions.alliance_of(band.id);
            if alliance == 0 {
                continue;
            }
            let last = self.factions.flares.iter().filter(|f| f.band == band.id).map(|f| f.tick).max();
            if last.map(|t| now < t + cfg.flare_cooldown).unwrap_or(false) {
                continue;
            }
            for m in &band.members {
                let Some(s) = self.ship(m.ship) else { continue };
                let Some(by) = s.last_hit_by else { continue };
                if now.saturating_sub(s.last_hit_tick) > 1 {
                    continue;
                }
                let Some(t) = self.ship(by) else { continue };
                if t.band == band.id || !t.can_fight() || !self.hostile(s, t) {
                    continue;
                }
                fire.push(Flare { band: band.id, alliance, pos: s.center(), attacker: by, tick: now, answered: Vec::new() });
                break;
            }
        }
        for f in fire {
            self.factions.log.flares += 1;
            self.events.push(Event::Flare { pos: f.pos });
            if self.player_ship().map(|s| s.center().dist(f.pos) < cfg.flare_radius).unwrap_or(false) {
                let bn = self.band(f.band).map(|x| x.name.clone()).unwrap_or_default();
                let an = self.factions.alliance(f.alliance).map(|x| x.name.clone()).unwrap_or_default();
                let them = if f.attacker == self.player { "you" } else { "their attackers" };
                self.msg(format!("A red flare goes up over {}: they're calling {} down on {}", bn, an, them), MsgKind::Bad);
            }
            self.factions.flares.push(f);
        }
    }

    /// Once a day: every ship in an alliance's fleet rolls for mutiny.
    fn mutiny_roll(&mut self) {
        let p = self.factions.cfg.mutiny_chance;
        let mut hits = Vec::new();
        for band in &self.bands {
            if self.factions.alliance_of(band.id) == 0 {
                continue;
            }
            for m in &band.members {
                // (rolled for every ship, so one ship's state never shifts another's dice)
                let roll = self.factions.rng.chance(p);
                let busy = matches!(m.stage, Stage::Mustering | Stage::Swapping | Stage::Recruiting);
                let ok = self.ship(m.ship).map(|s| s.alive && s.sinking.is_none() && s.boarding.is_none() && s.crew >= 1.0).unwrap_or(false);
                if roll && !busy && ok {
                    hits.push((band.id, m.ship));
                }
            }
        }
        for (band, ship) in hits {
            self.mutiny(band, ship);
        }
    }

    /// A ship of an alliance's fleet mutinies. On the flagship (or a band's only ship), the
    /// crew throw over their captain's pact: the whole band leaves the alliance and is at war
    /// with its old allies. On an escort, the mutineers break away under their own colours as a
    /// new band, make for an unclaimed island, and are at war with the whole alliance (their
    /// old fleet-mates included). If there's no island left to claim they turn free pirate.
    /// Either way the fight on deck costs her `mutiny_losses` of her hands.
    pub fn mutiny(&mut self, band: u32, ship: u32) {
        let Some(b) = self.bands.iter().position(|x| x.id == band) else { return };
        let Some(m) = self.bands[b].member(ship) else { return };
        let Some(old) = self.band_alliance(band).cloned() else { return };
        self.factions.log.mutinies += 1;
        let losses = self.factions.cfg.mutiny_losses;
        let (at, sname, bname) = {
            let s = self.ship_mut(ship).unwrap();
            s.crew = (s.crew * (1.0 - losses)).max(1.0).floor();
            (s.center(), s.name.clone(), self.bands[b].name.clone())
        };
        self.events.push(Event::Clash { pos: at });
        self.events.push(Event::Float { pos: at, text: "mutiny!".into(), color: 0xff7040 });
        let heard = self.player_ship().map(|s| s.center().dist(at) < 60.0).unwrap_or(false);
        if m == 0 {
            self.factions.leave(band);
            for o in old.bands.iter().filter(|&&o| o != band) {
                self.factions.declare_war(band, *o);
            }
            self.factions.log.left += 1;
            if heard {
                self.msg(format!("Mutiny aboard the {}! {} tear down the colours of {} and turn on their old allies", sname, bname, old.name), MsgKind::Warn);
            }
            return;
        }
        // an escort breaks away: out of the old fleet, under colours of her own
        self.member_lost(b, m);
        self.factions.log.broke_away += 1;
        let home = self.home_candidates(at).into_iter().next();
        let ai = self.ais.iter_mut().find(|a| a.ship == ship);
        if let Some(ai) = ai {
            ai.target = None;
            ai.goal = None;
            ai.path.clear();
        }
        let Some(home) = home else {
            // nowhere to go: free pirates, at every band's throat
            if let Some(s) = self.ship_mut(ship) {
                s.band = 0;
            }
            self.ais.retain(|a| a.ship != ship);
            self.ais.push(Ai::new(ship, Role::Pirate));
            if heard {
                self.msg(format!("Mutiny aboard the {}! She breaks away from {} and turns free pirate", sname, bname), MsgKind::Warn);
            }
            return;
        };
        let id = self.next_band;
        self.next_band += 1;
        let hub = self.bands[b].hub;
        if let Some(s) = self.ship_mut(ship) {
            s.band = id;
            s.faction = Faction::Pirate;
        }
        self.bands.push(Band {
            id,
            name: format!("the {} mutineers", sname),
            color: band_color(id),
            hub,
            home,
            members: vec![Member::new(ship, Stage::Outbound)],
            build: None,
            settled: false,
            hands: self.fresh_pool(home),
        });
        for o in &old.bands {
            self.factions.add_war(id, *o);
        }
        if heard {
            let isl = self.terrain.islands[home].name.clone();
            self.msg(format!("Mutiny aboard the {}! She hoists her own colours, breaks away from {} and runs for {}", sname, bname, isl), MsgKind::Warn);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wars_follow_alliances() {
        let mut f = Factions::new(1);
        f.alliances.push(Alliance { id: 1, name: "a".into(), color: 0, bands: vec![1, 2] });
        f.declare_war(3, 1);
        assert!(f.at_war(3, 1) && f.at_war(2, 3), "war on one ally is war on both");
        f.join(4, 1);
        assert!(f.at_war(4, 3), "a new ally takes up the alliance's wars");
        assert!(f.allied(1, 4) && !f.allied(1, 1) && !f.allied(0, 0));
        f.leave(1);
        f.leave(2);
        assert!(f.alliances.is_empty(), "an alliance of one dissolves");
    }
}
