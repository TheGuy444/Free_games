//! The wider news cycle: world headlines that have nothing to do with you, and headlines that
//! follow your choices a month or three later.

use super::*;

/// A headline waiting to run, with an optional exposure bump when it does.
#[derive(Clone)]
pub struct Later { pub turn: i32, pub outlet: usize, pub headline: String, pub body: String, pub exposure: i32 }

impl Game {
    pub(super) fn later_news(&mut self, a: i32, b: i32, outlet: usize, headline: &str, body: &str, exposure: i32) {
        let turn = self.turn + self.rng.range(a, b);
        self.later.push(Later { turn, outlet, headline: headline.into(), body: body.into(), exposure });
    }

    /// Schedules the follow-up headline for an operation.
    pub(super) fn follow_up(&mut self, op: &str, n: usize, win: bool, dirty: bool) {
        if !self.rng.chance(0.75) { return; }
        let Some(f) = FOLLOWUPS.iter().find(|f| f.0 == op) else { return };
        let (h, b) = if !win { f.3 } else if dirty { f.2 } else { f.1 };
        let name = self.nation_name(n);
        let (h, b) = (h.replace("{n}", name), b.replace("{n}", name));
        let outlet = if win && dirty { 1 } else { WIRE };
        self.later_news(1, 3, outlet, &h, &b, if win && dirty { 3 } else { 0 });
    }

    /// Runs due follow-ups and writes this month's world headlines.
    pub(super) fn world_news(&mut self) {
        let turn = self.turn;
        let due: Vec<Later> = self.later.iter().filter(|l| l.turn <= turn).cloned().collect();
        self.later.retain(|l| l.turn > turn);
        for l in due { self.news(l.outlet, &l.headline, &l.body); self.exposure += l.exposure; }
        let count = self.rng.range(2, 3);
        let mut used: Vec<usize> = vec![];
        for _ in 0..count {
            let free: Vec<usize> = (0..self.nations.len()).filter(|i| !used.contains(i)).collect();
            let i = free[self.rng.idx(free.len())];
            used.push(i);
            let n = self.nations[i].clone();
            let pool: &[&str] = if n.stab < 35 && self.rng.chance(0.7) { WORLD_UNREST }
                else if n.threat >= 3 && self.rng.chance(0.7) { WORLD_THREAT }
                else if n.align <= -45 && self.rng.chance(0.6) { WORLD_RIVAL }
                else if n.align >= 45 && self.rng.chance(0.6) { WORLD_ALLY }
                else { WORLD_CALM };
            let h = pool[self.rng.idx(pool.len())].replace("{n}", self.nation_name(i));
            let lead = self.leader_line(i);
            let bodies = ["{} has not commented.", "Officials loyal to {} blame outside agitators.", "A spokesman for {} called the reports exaggerated.", "{} is expected to address the nation.", "Diplomats say {} is under pressure."];
            let body = bodies[self.rng.idx(bodies.len())].replace("{}", &lead);
            self.news(WIRE, &h, &body);
        }
        if let Some(p) = self.puppets.iter().filter(|p| !p.done).last().cloned() {
            if self.rng.chance(0.3) {
                let lead = self.leader_line(p.nation);
                let pn = self.nation_name(p.nation);
                let h = match ARCHETYPES[p.arch].id {
                    "general" => format!("{} tightens grip on {}", lead, pn),
                    "reformer" => format!("{} wins praise abroad for {} reforms", lead, pn),
                    _ => format!("{}'s companies win {} state contracts", lead, pn),
                };
                self.news(WIRE, &h, "Critics at home are less impressed.");
            }
        }
        if self.rng.chance(0.35) {
            let (h, b) = HOME_NEWS[self.rng.idx(HOME_NEWS.len())];
            let o = self.rng.idx(3);
            self.news(o, h, b);
        }
    }
}
