//! Boarding, prizes, and what happens to a captain who is taken.

use super::*;
use crate::crew::{DeckMove, Mutineer, Mutiny};

/// The fewest and most men who come at you in a boarding you fight on deck.
pub const DECK_FOES_MIN: usize = 1;
pub const DECK_FOES_MAX: usize = 6;
/// How hard the two crews press each other along the rail while you fight, against a boarding
/// fought by the numbers alone (1.0).
const DECK_PRESS: f32 = 0.15;
/// Share of their hands who fall as you cut down their fighters; the rest strike.
const DECK_FALL_SHARE: f32 = 0.6;
/// Share of your hands who fall with each cut you take.
const DECK_HANDS_PER_CUT: f32 = 0.06;
/// Share of your hands lost when you're cut down on their deck and your boarders fall back.
const DECK_ROUT_LOSS: f32 = 0.2;

/// How many men come at you on deck, for your boarding strength and theirs: two against an
/// even crew, more the more they outnumber you.
pub fn deck_foes(yours: f32, theirs: f32) -> usize {
    let n = (1.0 + theirs / yours.max(0.5)).round() as usize;
    n.clamp(DECK_FOES_MIN, DECK_FOES_MAX)
}

const BOARDER_NAMES: [&str; 16] = [
    "Grell Hask",
    "Moll Brack",
    "Teague Varn",
    "Ossie Kell",
    "Brand Coyle",
    "Ina Rusk",
    "Fen Dorrow",
    "Lark Bastion",
    "Cobb Harrow",
    "Rue Tamsin",
    "Wick Mallory",
    "Saul Penhale",
    "Dree Collis",
    "Jago Strand",
    "Hettie Quill",
    "Orrin Blythe",
];

impl World {
    /// Ships close enough to grapple.
    pub fn adjacent(a: &Ship, b: &Ship) -> bool {
        // within a grapnel's throw (~5 m) of her hull
        if a.center().dist(b.center()) > (a.spec().length + b.spec().length) * 0.5 + 0.6 {
            return false;
        }
        a.footprint().iter().any(|&p| Ship::covers(b.kind, b.pos, b.facing, p, 0.5))
    }

    /// Something the player could board or interact with right now.
    pub fn board_candidate(&self) -> Option<u32> {
        let p = self.player_ship()?;
        self.ships
            .iter()
            .filter(|t| {
                t.id != p.id
                    && t.alive
                    && t.sinking.is_none()
                    && t.faction != Faction::Crown
                    && (t.faction != Faction::Hunter || self.company_foe(t))
                    && World::adjacent(p, t)
            })
            .min_by(|a, b| a.center().dist(p.center()).partial_cmp(&b.center().dist(p.center())).unwrap())
            .map(|t| t.id)
    }

    pub fn can_board(&self, a: &Ship, b: &Ship) -> Result<(), &'static str> {
        if a.is_longboat() && !b.derelict {
            return Err("You can't board from a longboat");
        }
        if b.faction == a.faction && b.derelict {
            return Ok(()); // re-crewing your own prize
        }
        if !self.attackable(a) || !self.attackable(b) {
            return Err("No boarding actions in safe water");
        }
        if b.is_longboat() || b.derelict || b.crew < 0.5 {
            return Ok(());
        }
        let slow = b.speed_now < 0.45 || b.sail == 0 || b.sail_ratio() < 0.35;
        if !slow {
            return Err("She's too fast to grapple — shred her sails with chain shot first");
        }
        Ok(())
    }

    pub(super) fn try_board(&mut self) {
        let pid = self.player;
        // cutting loose
        if let Some(bi) = self.boardings.iter().position(|b| b.a == pid || b.b == pid) {
            let b = self.boardings.remove(bi);
            for id in [b.a, b.b] {
                if let Some(s) = self.ship_mut(id) {
                    s.boarding = None;
                }
            }
            self.msg("You cut the grapples and break away", MsgKind::Warn);
            return;
        }
        let Some(tid) = self.board_candidate() else {
            self.msg("Nothing alongside to board", MsgKind::Warn);
            return;
        };
        let (p, t) = (self.ship(pid).unwrap().clone(), self.ship(tid).unwrap().clone());
        let (p, t) = (&p, &t);
        if t.faction == Faction::Player {
            self.msg("That's your own ship — [T] to take command", MsgKind::Info);
            return;
        }
        if let Err(e) = self.can_board(p, t) {
            self.msg(e, MsgKind::Warn);
            return;
        }
        if t.is_longboat() {
            self.pstate = PlayerState::Captor { prisoner: tid };
            let cap = t.captain.clone();
            self.msg(format!("You catch Captain {} in their longboat", cap), MsgKind::Good);
            return;
        }
        self.start_boarding(pid, tid);
    }

    pub fn start_boarding(&mut self, a: u32, b: u32) {
        let ok = match (self.ship(a), self.ship(b)) {
            (Some(x), Some(y)) => !x.is_longboat() && !y.is_longboat() && x.boarding.is_none() && y.boarding.is_none(),
            _ => false,
        };
        if !ok {
            return;
        }
        let (an, bn) = (self.ship(a).unwrap().name.clone(), self.ship(b).unwrap().name.clone());
        for (id, other) in [(a, b), (b, a)] {
            if let Some(s) = self.ship_mut(id) {
                s.boarding = Some(other);
                s.sail = 0;
            }
        }
        let (a0, b0) = (self.ship(a).unwrap().crew, self.ship(b).unwrap().crew);
        let fight = self.deck_fight_for(a, b);
        let fought = fight.is_some();
        self.boardings.push(Boarding { a, b, ticks: 0, a0, b0, fight });
        self.note_grapple(a, b);
        if a == self.player {
            if fought {
                self.msg(format!("Grapples away! Over the rail onto the {}: [Space] swing  [Shift] guard", bn), MsgKind::Warn);
            } else {
                self.msg(format!("Grapples away! Boarding the {}", bn), MsgKind::Warn);
            }
        } else if b == self.player {
            self.msg(format!("The {} is boarding you! Repel boarders! [Space] swing  [Shift] guard  [B] cut loose", an), MsgKind::Bad);
        }
    }

    /// A ship's strength in a boarding: her hands, fed or not, and for you your cutlass and
    /// armor; the side being boarded holds a little better.
    fn boarding_strength(&self, i: usize, defending: bool) -> f32 {
        let s = &self.ships[i];
        let mut st = s.crew * if s.fed { 1.0 } else { 0.8 };
        if s.id == self.player {
            let cutlass = self.captain.skills.level(Skill::Cutlass) as f32;
            st *= (1.0 + 0.02 * cutlass) * (1.0 + 0.03 * self.guard() as f32);
        } else {
            st *= 1.08;
        }
        if defending {
            st *= 1.1;
        }
        st
    }

    /// The fight on deck when you're one side of a boarding and the other side is manned: the
    /// more hands they have against yours, the more men come at you (`DECK_FOES_MIN` to
    /// `DECK_FOES_MAX`, never more than they have aboard). Fights between other ships, and a
    /// boarding of an empty or derelict ship, are left to the numbers.
    fn deck_fight_for(&self, a: u32, b: u32) -> Option<DeckFight> {
        let pid = self.player;
        if a != pid && b != pid {
            return None;
        }
        let (ai, bi) = (self.ship_idx(a)?, self.ship_idx(b)?);
        let (you, foe) = if a == pid { (ai, bi) } else { (bi, ai) };
        let f = &self.ships[foe];
        if f.derelict || f.crew < 0.5 {
            return None;
        }
        let (sy, sf) = (self.boarding_strength(you, b == pid), self.boarding_strength(foe, a == pid));
        let n = deck_foes(sy, sf).min(f.crew.ceil().max(1.0) as usize);
        let fid = f.id as usize;
        let names: Vec<String> = (0..n).map(|k| BOARDER_NAMES[(fid * 5 + k * 7) % BOARDER_NAMES.len()].to_string()).collect();
        let men = (0..n).map(|k| Mutineer::new(k, 6.0 + k as f32 * 2.0)).collect();
        let first = names[0].clone();
        let last = if a == pid { format!("{} meets you at the rail", first) } else { format!("{} comes over the rail", first) };
        let melee = Mutiny::new(men, last, self.tick);
        Some(DeckFight { melee, names, hands_each: f.crew * DECK_FALL_SHARE / n as f32, hands_per_cut: (self.ships[you].crew * DECK_HANDS_PER_CUT).max(0.25) })
    }

    /// The boarding you're fighting on deck, if any.
    pub fn deck_fight(&self) -> Option<&Boarding> {
        let pid = self.player;
        self.boardings.iter().find(|b| (b.a == pid || b.b == pid) && b.fight.is_some())
    }

    /// One tick of the boarding you're fighting: `mv` is what you do. Each man
    /// you cut down takes some of their hands with him, and each cut you take costs you some of
    /// yours. Cut them all down and the deck is yours: she's taken, or her boarders are thrown
    /// back. Fall and it's theirs: they take your ship, or your boarders fall back beaten.
    pub(super) fn deck_fight_tick(&mut self, mv: DeckMove) {
        let pid = self.player;
        let Some(bi) = self.boardings.iter().position(|b| (b.a == pid || b.b == pid) && b.fight.is_some()) else { return };
        let attacking = self.boardings[bi].a == pid;
        let foe = if attacking { self.boardings[bi].b } else { self.boardings[bi].a };
        self.boardings[bi].ticks += 1;
        let mut df = self.boardings[bi].fight.take().unwrap();
        if let Some(s) = self.ship_mut(pid) {
            s.ctl_turn = 0;
            s.ctl_fire = [false, false];
        }
        let before = df.melee.standing();
        let cuts = self.deck_round(&mut df.melee, &df.names, mv);
        let downed = before - df.melee.standing();
        // the hands fighting behind you, and behind them: the men you cut down take some of
        // theirs with them, the cuts you take cost some of yours, and all along the rail the
        // two crews wear each other down, so a crew that badly outnumbers yours overwhelms it
        let (Some(pi), Some(fi)) = (self.ship_idx(pid), self.ship_idx(foe)) else {
            self.boardings.remove(bi);
            return;
        };
        let sp = self.boarding_strength(pi, !attacking);
        let sf = self.boarding_strength(fi, attacking);
        let lp = sf * self.rng.range_f(0.05, 0.11) * DECK_PRESS + df.hands_per_cut * cuts as f32;
        let lf = sp * self.rng.range_f(0.05, 0.11) * DECK_PRESS + df.hands_each * downed as f32;
        self.ships[pi].crew = (self.ships[pi].crew - lp).max(0.0);
        self.ships[fi].crew = (self.ships[fi].crew - lf).max(0.0);
        let overwhelmed = self.ships[pi].crew < 0.5;
        let routed = self.ships[fi].crew < 0.5;
        let mid = self.ships[pi].center().lerp(self.ships[fi].center(), 0.5);
        self.events.push(Event::Clash { pos: mid });
        self.spill_blood(mid, (lp + lf) * crate::blood::PER_HAND * 0.5);
        let (fname, pname) = (self.ship(foe).map(|s| s.name.clone()).unwrap_or_default(), self.ship(pid).map(|s| s.name.clone()).unwrap_or_default());
        if df.melee.standing() == 0 || (routed && !overwhelmed) {
            // the deck is yours, and the spears you threw on it
            self.boardings.remove(bi);
            self.recover_thrown(&df.melee);
            self.xp(Skill::Command, 20);
            if attacking {
                self.capture(pid, foe);
            } else {
                for id in [pid, foe] {
                    if let Some(s) = self.ship_mut(id) {
                        s.boarding = None;
                    }
                }
                self.note_repelled(foe, pid);
                self.msg(format!("You throw the {}'s boarders back over the rail!", fname), MsgKind::Good);
            }
        } else if df.melee.you_hp <= 0.0 || overwhelmed {
            self.boardings.remove(bi);
            if overwhelmed {
                self.msg(format!("The {}'s hands overwhelm yours", fname), MsgKind::Bad);
            }
            if attacking {
                // beaten back to your own ship, with the hands that can still climb
                for id in [pid, foe] {
                    if let Some(s) = self.ship_mut(id) {
                        s.boarding = None;
                    }
                }
                if let Some(s) = self.ship_mut(pid) {
                    s.crew = (s.crew * (1.0 - DECK_ROUT_LOSS)).max(1.0);
                }
                self.msg(format!("Cut down on the {}'s deck, your boarders drag you back aboard the {} and cut the grapples", fname, pname), MsgKind::Bad);
            } else {
                self.capture(foe, pid);
            }
        } else {
            self.boardings[bi].fight = Some(df);
        }
    }

    pub(super) fn boarding_tick(&mut self) {
        let mut done: Vec<(u32, u32, bool)> = Vec::new();
        let pid = self.player;
        for bi in 0..self.boardings.len() {
            if self.boardings[bi].fight.is_some() {
                continue; // you're fighting this one on deck (`deck_fight_tick`)
            }
            let (a, b) = (self.boardings[bi].a, self.boardings[bi].b);
            self.boardings[bi].ticks += 1;
            let (Some(ai), Some(bi_)) = (self.ship_idx(a), self.ship_idx(b)) else { continue };
            // your armor steadies the whole boarding party behind you (`crafting::Armor`)
            let sa = self.boarding_strength(ai, false);
            let sb = self.boarding_strength(bi_, true);
            let la = sb * self.rng.range_f(0.05, 0.11) + 0.15;
            let lb = sa * self.rng.range_f(0.05, 0.11) + 0.15;
            if self.ships[bi_].crew >= 0.5 {
                self.ships[ai].crew = (self.ships[ai].crew - la).max(0.0);
                self.ships[bi_].crew = (self.ships[bi_].crew - lb).max(0.0);
            }
            let mid = self.ships[ai].center().lerp(self.ships[bi_].center(), 0.5);
            self.events.push(Event::Clash { pos: mid });
            // the dead and wounded going over the side between the hulls
            self.spill_blood(mid, (la + lb) * crate::blood::PER_HAND * 0.5);
            if a == pid || b == pid {
                self.xp(Skill::Cutlass, 4);
            }
            if self.ships[bi_].crew < 0.5 {
                done.push((a, b, true));
            } else if self.ships[ai].crew < 0.5 {
                done.push((b, a, true));
            } else if let Some((w, l, struck)) = self.boarding_breaks(a, b, self.boardings[bi].a0, self.boardings[bi].b0) {
                // between pirates a beaten crew strikes, and beaten boarders fall back (`prizes.rs`)
                if struck {
                    self.prizes.log.struck += 1;
                }
                done.push((w, l, struck));
            }
        }
        for (winner, loser, taken) in done {
            self.boardings.retain(|x| !(x.a == winner || x.b == winner || x.a == loser || x.b == loser));
            if taken {
                self.capture(winner, loser);
            } else {
                // the boarders cut the grapples and fall back to their own ship
                for id in [winner, loser] {
                    if let Some(s) = self.ship_mut(id) {
                        s.boarding = None;
                    }
                }
                self.note_repelled(loser, winner);
                let at = self.ship(winner).map(|s| s.center()).unwrap_or_default();
                let (wn, ln) = (self.ship(winner).map(|s| s.name.clone()).unwrap_or_default(), self.ship(loser).map(|s| s.name.clone()).unwrap_or_default());
                self.prize_news(at, format!("The {} throws the {}'s boarders back over the rail", wn, ln));
            }
        }
    }

    /// GDD: taking the deck captures the whole ship and its hold.
    pub fn capture(&mut self, winner: u32, loser: u32) {
        let (Some(wi), Some(li)) = (self.ship_idx(winner), self.ship_idx(loser)) else { return };
        self.ships[wi].boarding = None;
        self.ships[li].boarding = None;
        if self.ships[li].is_longboat() || self.ships[wi].is_longboat() {
            return; // longboats are caught (ransom/plank), never captured as prizes
        }
        let lose_ship = self.ships[li].clone();
        let wf = self.ships[wi].faction;
        // hands still standing aboard her when she's taken (a crew that struck)
        let survivors = lose_ship.crew;
        // the losing captain rows away
        if !lose_ship.derelict {
            let lb = self.spawn_longboat(&lose_ship);
            if loser == self.player {
                self.player = lb;
                self.captain.ships_lost += 1;
                self.work = None;
                self.msg(format!("The {} is taken! You escape in the longboat. She's not gone: take her back.", lose_ship.name), MsgKind::Bad);
                // she stays afloat under her new colours, hold and all (`respawn.rs`)
                let by = self.sailed_by(winner);
                self.ship_taken(loser, by);
            }
        }
        // the winners' ships stop shooting at her
        for a in self.ais.iter_mut().filter(|a| a.target == Some(loser)) {
            a.target = None;
        }
        // prize crew: a band mans her by its own rules (`prizes.rs`), anyone else sends 35%
        let band_win = wf == Faction::Pirate && self.ships[wi].band != 0;
        let prize_crew = if band_win { 0.0 } else { (self.ships[wi].crew * 0.35).ceil().max(1.0).min(self.ships[li].spec().crew) };
        if !band_win {
            self.ships[wi].crew = (self.ships[wi].crew - prize_crew).max(1.0);
        }
        let wcap = self.ships[wi].captain.clone();
        let l = &mut self.ships[li];
        l.faction = wf;
        l.band = 0;
        l.crew = prize_crew;
        l.sail = 0;
        l.cover = 0;
        l.captain = wcap;
        self.ais.retain(|a| a.ship != loser);
        if wf == Faction::Player {
            self.ships[li].derelict = true;
            if !self.ship_retaken(loser) {
                self.msg(format!("The {} is yours! [T] take command  [U] plunder hold  [X] scuttle", lose_ship.name), MsgKind::Good);
            }
            self.xp(Skill::Command, 60);
            self.complete(2);
        } else {
            self.ships[li].derelict = false;
            if self.ships[wi].band != 0 {
                // a pirate band: into the fleet, or stripped and scuttled
                self.band_takes_prize(winner, loser, survivors);
            } else {
                self.ais.push(Ai::new(loser, crate::ai::Role::Pirate));
            }
        }
    }

    pub(crate) fn adjacent_own_prize(&self) -> Option<usize> {
        let p = self.player_ship()?;
        self.ships.iter().position(|t| t.id != p.id && t.faction == Faction::Player && t.derelict && t.alive && t.sinking.is_none() && World::adjacent(p, t))
    }

    pub(super) fn take_command(&mut self) {
        if self.adjacent_own_prize().is_none() && self.shift_flag() {
            return;
        }
        let Some(ti) = self.adjacent_own_prize() else {
            self.msg("No ship of yours alongside", MsgKind::Warn);
            return;
        };
        let Some(pi) = self.ship_idx(self.player) else { return };
        let total = self.ships[ti].crew + self.ships[pi].crew;
        let tmax = self.ships[ti].spec().crew;
        let new_crew = (total - 1.0).min(tmax).max(1.0);
        let old_longboat = self.ships[pi].is_longboat();
        self.ships[ti].crew = new_crew;
        self.ships[ti].derelict = false;
        self.ships[ti].captain = self.captain.name.clone();
        self.ships[pi].crew = (total - new_crew).max(0.0);
        self.ships[pi].derelict = true;
        self.ships[pi].sail = 0;
        let name = self.ships[ti].name.clone();
        self.player = self.ships[ti].id;
        if old_longboat {
            self.ships[pi].alive = false;
        }
        self.msg(format!("You take command of the {} ({})", name, self.ships[ti].spec().name), MsgKind::Good);
    }

    pub(super) fn plunder(&mut self) {
        let Some(ti) = self.adjacent_own_prize() else {
            self.msg("No prize alongside to plunder", MsgKind::Warn);
            return;
        };
        let Some(pi) = self.ship_idx(self.player) else { return };
        let mut moved = 0;
        for item in ALL_ITEMS {
            let q = self.ships[ti].hold.get(item);
            if q == 0 {
                continue;
            }
            let fit = self.ships[pi].stow(item, q);
            self.ships[ti].hold.take(item, fit);
            moved += fit;
        }
        if moved > 0 {
            self.msg(format!("Plundered {} goods into your hold", moved), MsgKind::Good);
        } else {
            self.msg("Your hold is full (or hers is empty)", MsgKind::Warn);
        }
    }

    pub(super) fn scuttle(&mut self) {
        let Some(ti) = self.adjacent_own_prize() else {
            self.msg("No prize alongside to scuttle", MsgKind::Warn);
            return;
        };
        self.ships[ti].hull_hp = 0.0;
        self.ships[ti].last_hit_by = Some(self.player);
        self.begin_sinking(ti);
    }

    pub(super) fn captive_check(&mut self) {
        if self.pstate != PlayerState::Sailing {
            return;
        }
        let Some(p) = self.player_ship() else { return };
        if !p.is_longboat() || !self.attackable(p) {
            return;
        }
        let pid = p.id;
        let captor = self
            .ships
            .iter()
            .find(|t| {
                t.faction == Faction::Pirate
                    && t.can_fight()
                    && !t.is_longboat()
                    && World::adjacent(p, t)
                    && self.ais.iter().any(|a| a.ship == t.id && a.target == Some(pid))
            })
            .cloned();
        if let Some(c) = captor {
            let cid = c.id;
            let ransom = self.ransom_terms();
            let (cap, name) = (c.captain.clone(), c.name.clone());
            self.pstate = PlayerState::Captive { captor: cid, ransom };
            self.msg(format!("Captain {} of the {} hauls you aboard at sword-point", cap, name), MsgKind::Bad);
        }
    }

    /// Ransom is paid in goods from your hub storage, through hub escrow.
    pub(super) fn ransom_terms(&mut self) -> Inv {
        let st = &self.captain.storage[self.captain.home];
        let mut items: Vec<(Item, u32)> = st.iter().collect();
        items.sort_by(|a, b| (b.0.npc_value() * b.1 as f32).partial_cmp(&(a.0.npc_value() * a.1 as f32)).unwrap());
        let mut r = Inv::new();
        for (it, q) in items.into_iter().take(2) {
            r.add(it, ((q as f32 * 0.3).ceil() as u32).max(1).min(q));
        }
        r
    }

    pub fn pay_ransom(&mut self) {
        let PlayerState::Captive { captor, ransom } = self.pstate.clone() else { return };
        let home = self.captain.home;
        if ransom.is_empty() || !self.captain.storage[home].has_all(&ransom.iter().collect::<Vec<_>>()) {
            self.msg("You have nothing in hub storage to pay with", MsgKind::Bad);
            return;
        }
        for (it, q) in ransom.iter() {
            self.captain.storage[home].take(it, q);
        }
        if let Some(a) = self.ais.iter_mut().find(|a| a.ship == captor) {
            a.target = None;
            a.ignore_player_until = self.tick + 300;
        }
        if let Some(c) = self.ship_mut(captor) {
            c.hold.merge(&ransom);
        }
        self.pstate = PlayerState::Sailing;
        self.complete(8);
        self.msg("Ransom paid through hub escrow. They let you go — charms and tattoos kept.", MsgKind::Info);
    }

    pub fn walk_the_plank(&mut self) {
        if let PlayerState::Captive { captor, .. } = self.pstate {
            if let Some(a) = self.ais.iter_mut().find(|a| a.ship == captor) {
                a.target = None;
            }
        }
        if let Some(s) = self.ship_mut(self.player) {
            if s.is_longboat() {
                s.alive = false;
            }
        }
        self.player = 0;
        let lost = self.captain.charms.len();
        self.captain.charms.clear();
        self.pstate = PlayerState::Docked(DockSite::Hub(self.captain.home));
        self.work = None;
        self.flare_wait = None;
        self.escort_wait = None;
        self.complete(8);
        let home = self.terrain.hub_name(self.captain.home).to_string();
        let m = if lost > 0 {
            format!("You walk the plank... and wake up in {}. Your charms and tattoos are gone.", home)
        } else {
            format!("You walk the plank... and wake up in {}.", home)
        };
        self.msg(m, MsgKind::Bad);
        // what you carried, your coves, your lost ships (`respawn.rs`)
        self.die();
    }

    /// Player has an enemy captain in their power.
    pub fn resolve_prisoner(&mut self, ransom: bool) {
        let PlayerState::Captor { prisoner } = self.pstate else { return };
        let cap = self.ship(prisoner).map(|s| s.captain.clone()).unwrap_or_default();
        if ransom {
            let mut r = Inv::new();
            let picks = [Item::Rum, Item::Powder, Item::Iron, Item::Hardwood, Item::Cotton, Item::RoundShot];
            for _ in 0..3 {
                let it = *self.rng.pick(&picks);
                let q = self.rng.range_i(4, 12) as u32;
                r.add(it, q);
            }
            let desc = r.iter().map(|(i, q)| format!("{} {}", q, i.name())).collect::<Vec<_>>().join(", ");
            let home = self.captain.home;
            self.captain.storage[home].merge(&r);
            let hn = self.terrain.hub_name(home).to_string();
            self.msg(format!("{} pays ransom via hub escrow: {} sent to your {} storage", cap, desc, hn), MsgKind::Good);
        } else {
            self.msg(format!("{} walks the plank — and loses their charms", cap), MsgKind::Info);
        }
        if let Some(s) = self.ship_mut(prisoner) {
            s.alive = false;
        }
        self.pstate = PlayerState::Sailing;
    }
}
