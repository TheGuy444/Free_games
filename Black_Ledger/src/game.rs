//! Game rules. Pure logic, no I/O, so it is easy to test.

use crate::data::*;
use std::collections::VecDeque;

mod plots;
mod court;
mod situations;
mod world;
mod story;
mod congress;
pub use congress::{Member, CONGRESS_MOVES};
mod arcs;
pub use story::Run;
#[cfg(test)]
use story::ARCS;
#[allow(unused_imports)]
pub use story::{Cond, Fx, Next};
pub use plots::{FallGuy, Plan, Puppet};
pub use court::{Case, CASE_MOVES};
pub use world::Later;

/// Small xorshift RNG so the crate needs no dependencies.
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self { Rng(seed.max(1)) }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// Uniform float in [0, 1).
    pub fn f(&mut self) -> f64 { (self.next() >> 11) as f64 / (1u64 << 53) as f64 }
    /// Integer in [a, b].
    pub fn range(&mut self, a: i32, b: i32) -> i32 { a + (self.next() % ((b - a + 1) as u64)) as i32 }
    pub fn idx(&mut self, len: usize) -> usize { (self.next() % len as u64) as usize }
    pub fn chance(&mut self, p: f64) -> bool { self.f() < p }
    /// True with `pct` percent probability.
    pub fn pct(&mut self, pct: i32) -> bool { self.f() * 100.0 < pct as f64 }
}

#[derive(Clone)]
pub struct Nation { pub def: usize, pub stab: i32, pub align: i32, pub host: i32, pub threat: i32, pub war: bool }

#[derive(Clone)]
pub struct Team {
    pub def: usize, pub leader: String, pub skill: i32, pub morale: i32, pub consc: i32,
    pub down: i32, pub wins: i32, pub dirty: i32,
}
impl Team {
    pub fn d(&self) -> &'static TeamDef { &TEAMS[self.def] }
}

#[derive(Clone)]
pub struct Offer { pub uid: u32, pub tpl: usize, pub nation: usize, pub expires: i32, pub pres: bool }

#[derive(Clone)]
pub struct Active { pub op: Offer, pub team: usize, pub dirty: bool, pub ends: i32 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Leak, Revenge, Rival, Whistle }

#[derive(Clone, Debug)]
pub struct Src { pub op: String, pub nation: String }

#[derive(Clone)]
pub struct Queued { pub fire: i32, pub kind: Kind, pub src: Src }

#[derive(Clone)]
pub struct Story {
    pub reporter: String, pub outlet: usize, pub op: String, pub nation: String,
    pub level: i32, pub progress: i32, pub locked: bool, pub open: usize, pub intel: bool,
    pub acted: i32, pub headline: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Party { Unity, Civic }
impl Party {
    pub fn name(self) -> &'static str { match self { Party::Unity => "Unity Party", Party::Civic => "Civic Party" } }
    pub fn other(self) -> Party { match self { Party::Unity => Party::Civic, Party::Civic => Party::Unity } }
}

#[derive(Clone)]
pub struct President { pub name: String, pub party: Party, pub favor: i32, pub approval: i32, pub insured: bool }

#[derive(Default, Clone)]
pub struct Flags {
    pub refusals: i32, pub buried: i32, pub published: i32, pub dark: i32, pub cameclean: i32, pub caught_moves: i32,
    pub hardliner: bool, pub hale_doubts: bool, pub betrayed_asset: bool, pub perjury: bool, pub blackmailed_president: bool,
    pub deputies_fell: i32,
    pub casualty: Option<usize>, pub reporter_dead: Option<String>, pub reporter_jailed: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SceneId {
    Intro, Leak, Hearing, Revenge, Whistle, Budget, Deputy, Voss, Partner, President, Walkin, Letter, Editor,
    Ask, Election, NewPres, Ousted,
    // Repeatable world events.
    Quake, Summit, MoleHunt, Shutdown,
    // Random scandals.
    OldProgram, Contractor, Affair, Expenses, Ghost,
    // Grand operations, fall guys and puppets.
    RegimeAsk, PlanMethod, PlanCrew, PlanPick, Caught, Silence, FallBack,
    // Last stands and pop-up situations.
    LastStand, Situation,
    // A beat of a data-driven storyline (see story.rs).
    Arc,
}

/// Provocation (shots at sea) now lives on as the "border" storyline in arcs.rs.
pub const WORLD_EVENTS: &[SceneId] = &[SceneId::Quake, SceneId::Summit, SceneId::MoleHunt, SceneId::Shutdown];
pub const SCANDALS: &[SceneId] = &[SceneId::OldProgram, SceneId::Contractor, SceneId::Affair, SceneId::Expenses, SceneId::Ghost];

/// Something you did that people remember. Good deeds can come back to help you when you are
/// in trouble; bad ones can resurface as scandals.
#[derive(Clone)]
pub struct Deed { pub good: bool, pub who: String, pub what: String, pub turn: i32, pub weight: i32, pub used: bool }

/// Who remembers a clean success, by operation.
fn witness(op: &str, n: &str) -> String {
    match op {
        "hostage" => "the aid workers you brought home".into(),
        "prolif" => format!("the weapons inspectors in {}", n),
        "election" => format!("the election monitors in {}", n),
        "courier" | "bombmaker" => format!("partner police in {}", n),
        "coup" => format!("the opposition leaders in {}", n),
        "defector" => "the officer you brought in safely".into(),
        "cyber" => "the security firms that named the hackers".into(),
        "shipment" => format!("the {} coast guard", n),
        "banker" => "the treaty partners who froze the accounts".into(),
        "rebels" => format!("the aid doctors in {}", n),
        _ => format!("reformers in {}", n),
    }
}

pub const EVENTS: &[SceneId] = &[SceneId::Deputy, SceneId::Voss, SceneId::Partner, SceneId::Walkin, SceneId::Letter, SceneId::Editor];

/// Presidential asks. Unity asks first, then Civic ones.
pub const ASK_RIVAL: i32 = 0;
pub const ASK_BURY: i32 = 1;
pub const ASK_DIRT: i32 = 2;
pub const ASK_BOOKS: i32 = 3;
pub const ASK_REFORM: i32 = 4;

#[derive(Clone)]
pub struct Scene { pub id: SceneId, pub src: Option<Src>, pub nation: usize, pub team: usize, pub level: i32, pub headline: String }
impl Scene {
    pub fn new(id: SceneId) -> Self { Scene { id, src: None, nation: 0, team: 0, level: 0, headline: String::new() } }
}

#[derive(Clone)]
pub struct Report { pub title: String, pub good: bool, pub text: String }

#[derive(Clone)]
pub struct News { pub turn: i32, pub outlet: usize, pub headline: String, pub body: String }

#[derive(Clone)]
pub struct LogEntry { pub turn: i32, pub text: String, pub tone: &'static str }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Over { Fired, Ousted, Indicted, Resigned, Term }

pub struct Game {
    pub rng: Rng,
    pub setup: bool, pub difficulty: usize, pub agenda: usize,
    pub turn: i32, pub budget: i32, pub capital: i32, pub exposure: i32, pub patience: i32, pub method: i32, pub safety: i32,
    pub power: i32, pub files: i32, pub checks: [i32; 4], pub black_budget: bool, pub moved: i32, pub tilt: i32,
    pub president: President, pub past_presidents: Vec<String>,
    pub nations: Vec<Nation>, pub teams: Vec<Team>, pub offers: Vec<Offer>, pub active: Vec<Active>,
    pub queue: Vec<Queued>, pub story: Option<Story>, pub flags: Flags, pub log: Vec<LogEntry>, pub news: Vec<News>,
    pub scenes: VecDeque<Scene>, pub seen: Vec<SceneId>, pub over: Option<Over>, pub uid: u32,
    pub deeds: Vec<Deed>, pub last_seen: Vec<(SceneId, i32)>, pub pres_debt: i32,
    pub leaders: Vec<(String, String)>, pub plan: Option<Plan>, pub puppets: Vec<Puppet>, pub fallguys: Vec<FallGuy>,
    pub case: Option<Case>, pub ag_idx: i32, pub stands: i32, pub sit_seen: Vec<(usize, i32)>, pub later: Vec<Later>,
    pub runs: Vec<Run>, pub story_flags: Vec<String>,
    pub congress: Vec<Member>, pub former: Vec<(String, String, i32)>, pub cmoved: i32,
}

fn clamp(v: i32, a: i32, b: i32) -> i32 { v.max(a).min(b) }

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() { Some(f) => f.to_uppercase().collect::<String>() + c.as_str(), None => String::new() }
}

pub fn month_name(turn: i32) -> String {
    format!("{} {}", MONTHS[((turn - 1) % 12) as usize], 2027 + (turn - 1) / 12)
}

fn headline(level: i32, st_op: &str, st_nation: &str, reporter: &str) -> String {
    match level {
        1 => format!("NIA ran off-book \u{201c}{}\u{201d} in {}", st_op, st_nation),
        2 => format!("NIA tried to bury the {} story", st_nation),
        3 => format!("Inside the NIA campaign against {}", reporter),
        _ => "The NIA's war on the press".to_string(),
    }
}

pub struct SceneView { pub title: String, pub speaker: String, pub role: String, pub body: String, pub choices: Vec<String>, pub enabled: Vec<bool> }

impl Game {
    /// A new game. `setup` true means the player still has to pick difficulty and agenda.
    pub fn new(seed: u64, difficulty: usize, agenda: usize, setup: bool) -> Self {
        let difficulty = difficulty.min(DIFFICULTY.len() - 1);
        let mut g = Game {
            rng: Rng::new(seed),
            setup, difficulty, agenda: agenda.min(AGENDAS.len() - 1),
            turn: 1, budget: 120, capital: 5, exposure: 5, patience: 70, method: 0, safety: 50,
            power: 10, files: if difficulty == 0 { 2 } else { 1 }, checks: DIFFICULTY[difficulty].1, black_budget: false, moved: 0, tilt: 0,
            president: President { name: UNITY_NAMES[0].into(), party: Party::Unity, favor: 55, approval: 54, insured: false },
            past_presidents: vec![],
            nations: NATIONS.iter().enumerate().map(|(i, n)| Nation { def: i, stab: n.stab, align: n.align, host: n.host, threat: n.threat, war: false }).collect(),
            teams: TEAMS.iter().enumerate().map(|(i, t)| Team { def: i, leader: t.leader.to_string(), skill: t.skill, morale: t.morale, consc: t.consc, down: 0, wins: 0, dirty: 0 }).collect(),
            offers: vec![], active: vec![], queue: vec![], story: None, flags: Flags::default(), log: vec![], news: vec![],
            scenes: VecDeque::new(), seen: vec![], over: None, uid: 1,
            deeds: vec![], last_seen: vec![], pres_debt: 0,
            leaders: LEADERS.iter().map(|l| (l.0.to_string(), l.1.to_string())).collect(), plan: None, puppets: vec![], fallguys: vec![],
            case: None, ag_idx: 0, stands: 0, sit_seen: vec![], later: vec![],
            runs: vec![], story_flags: vec![],
            congress: Game::new_congress(), former: vec![], cmoved: 0,
        };
        g.gen_offers(5);
        g.scenes.push_back(Scene::new(SceneId::Intro));
        g.news(2, "Kane cleans house at the NIA", "The new President fired the agency's entire leadership, calling it \u{201c}misaligned with the mandate the people gave me.\u{201d}");
        g.news(1, "Purge at the NIA alarms the committee", "Opposition members say the new Director owes the job to loyalty, not merit.");
        g.log("President Kane purged the NIA's leadership and gave you the Director's chair.", "note");
        g
    }

    pub fn log(&mut self, text: &str, tone: &'static str) {
        self.log.insert(0, LogEntry { turn: self.turn, text: text.to_string(), tone });
        self.log.truncate(80);
    }

    pub fn news(&mut self, outlet: usize, headline: &str, body: &str) {
        self.news.insert(0, News { turn: self.turn, outlet, headline: headline.into(), body: body.into() });
        self.news.truncate(60);
    }

    pub fn nation_name(&self, i: usize) -> &'static str { NATIONS[self.nations[i].def].name }

    fn remember(&mut self, good: bool, who: &str, what: &str, weight: i32) {
        self.deeds.push(Deed { good, who: who.into(), what: what.into(), turn: self.turn, weight, used: false });
    }

    /// The strongest unused good deed, if any.
    pub fn goodwill(&self) -> Option<usize> {
        (0..self.deeds.len()).filter(|&i| self.deeds[i].good && !self.deeds[i].used).max_by_key(|&i| (self.deeds[i].weight, self.deeds[i].turn))
    }

    /// When you are in hot water, an old good deed may surface on its own and soften the blow.
    fn saving_grace(&mut self) -> Option<String> {
        let i = self.goodwill()?;
        if !self.rng.pct(45 + 10 * self.deeds[i].weight) { return None; }
        self.deeds[i].used = true;
        let d = &self.deeds[i];
        let t = format!("{} speak up for you. They remember that {}.", capitalize(&d.who), d.what);
        self.news(0, &format!("{} defend the NIA Director", capitalize(&d.who)), &t);
        Some(t)
    }

    fn mark_seen(&mut self, id: SceneId) {
        self.last_seen.retain(|(s, _)| *s != id);
        self.last_seen.push((id, self.turn));
    }

    fn cooled(&self, id: SceneId, gap: i32) -> bool {
        self.last_seen.iter().find(|(s, _)| *s == id).map_or(true, |(_, t)| self.turn - t >= gap)
    }

    /// An unused bad deed at least six months old, for a ghost scandal.
    fn old_sin(&self) -> Option<usize> {
        (0..self.deeds.len()).find(|&i| !self.deeds[i].good && !self.deeds[i].used && self.turn - self.deeds[i].turn >= 6)
    }

    pub fn team_ready(&self, i: usize) -> bool {
        !self.active.iter().any(|a| a.team == i) && self.teams[i].down <= self.turn
    }

    fn busy(&self) -> Result<(), String> {
        if self.setup { return Err("Choose a difficulty first.".into()); }
        if self.over.is_some() { return Err("The game is over.".into()); }
        if !self.scenes.is_empty() { return Err("Finish the scene first.".into()); }
        Ok(())
    }

    fn gen_offers(&mut self, want: usize) {
        let mut tries = 0;
        while self.offers.len() < want && tries < 60 {
            tries += 1;
            let pool: Vec<usize> = (0..self.nations.len()).flat_map(|i| std::iter::repeat(i).take((1 + self.nations[i].threat * 2) as usize)).collect();
            let n = pool[self.rng.idx(pool.len())];
            let ops = NATIONS[n].ops;
            let tpl = op_index(ops[self.rng.idx(ops.len())]);
            if self.offers.iter().any(|o| o.nation == n || o.tpl == tpl) || self.active.iter().any(|a| a.op.nation == n && a.op.tpl == tpl) { continue; }
            let pres = self.rng.chance(0.3);
            self.offers.push(Offer { uid: self.uid, tpl, nation: n, expires: self.turn + 2, pres });
            self.uid += 1;
        }
    }

    /// Budget cost of an operation. Dirty ones pay the Warrant Court's red tape.
    pub fn op_cost(&self, op: &Offer, dirty: bool) -> i32 {
        OPS[op.tpl].cost + if dirty { 6 * self.checks[WARRANT] } else { 0 }
    }

    pub fn odds(&self, op: &Offer, dirty: bool, team: Option<usize>) -> i32 {
        let t = &OPS[op.tpl];
        let n = &self.nations[op.nation];
        let mut o = t.base + if dirty { t.bonus } else { 0 } - n.host / 10;
        if let Some(ti) = team {
            let tm = &self.teams[ti];
            o += if tm.d().spec == t.spec { 10 } else { 0 } + (tm.skill - 3) * 5 + (tm.morale - 3) * 3;
        }
        if dirty && self.flags.hardliner { o += 5; }
        clamp(o, 5, 92)
    }

    pub fn launch(&mut self, uid: u32, dirty: bool, team: usize) -> Result<(), String> {
        self.busy()?;
        let pos = self.offers.iter().position(|o| o.uid == uid).ok_or("That briefing is gone.")?;
        if team >= self.teams.len() || !self.team_ready(team) { return Err("That team is not available.".into()); }
        let cost = self.op_cost(&self.offers[pos], dirty);
        if self.budget < cost { return Err("Not enough budget.".into()); }
        self.budget -= cost;
        let t = &OPS[self.offers[pos].tpl];
        let op = self.offers.remove(pos);
        let msg = format!("{} deployed to {}: {} ({}).", self.teams[team].d().name, self.nation_name(op.nation), t.name, if dirty { t.dirty } else { t.clean });
        self.active.push(Active { op, team, dirty, ends: self.turn + t.dur - 1 });
        self.log(&msg, if dirty { "dirty" } else { "clean" });
        Ok(())
    }

    fn enqueue(&mut self, a: i32, b: i32, kind: Kind, src: Src) {
        let fire = self.turn + self.rng.range(a, b);
        self.queue.push(Queued { fire, kind, src });
    }

    fn favor(&mut self, d: i32) {
        self.president.favor = clamp(self.president.favor + d, 0, 100);
    }

    fn resolve(&mut self, a: Active) -> Report {
        let t = &OPS[a.op.tpl];
        let ni = a.op.nation;
        let ti = a.team;
        let nname = self.nation_name(ni).to_string();
        let src = Src { op: t.name.to_string(), nation: nname.clone() };
        let mut dirty = a.dirty;
        let mut notes: Vec<String> = vec![];
        let consc = self.teams[ti].consc;
        if dirty && consc >= 4 && self.rng.chance(if consc == 5 { 0.6 } else { 0.35 }) {
            dirty = false;
            self.flags.refusals += 1;
            notes.push(format!("{} refused the order and ran it by the book.", self.teams[ti].leader));
            if consc == 5 && self.rng.chance(0.4) {
                self.enqueue(1, 2, Kind::Leak, src.clone());
                notes.push("Someone on the team also talked to a reporter.".into());
            }
        }
        if dirty && self.rng.pct(12 * self.checks[IG]) {
            self.enqueue(1, 1, Kind::Leak, src.clone());
            notes.push("The Inspector General has opened a file on it.".into());
            self.add_evidence(&format!("Inspector General's file on {} in {}", t.name.to_lowercase(), nname), 8);
            self.news(0, &format!("Inspector General probes NIA activity in {}", nname), "The watchdog's office confirmed an inquiry but would not say more.");
        }
        let odds = self.odds(&a.op, dirty, Some(ti));
        let win = self.rng.f() * 100.0 < odds as f64;
        let text;
        if win {
            self.safety += 4 + self.nations[ni].threat;
            self.nations[ni].threat = (self.nations[ni].threat - 1).max(0);
            self.teams[ti].wins += 1;
            if !dirty {
                self.nations[ni].align += 8; self.method -= 4; text = t.win;
                let w = witness(t.id, &nname);
                self.remember(true, &w, &format!("you chose \u{201c}{}\u{201d} in {}", t.clean.to_lowercase(), nname), 1 + self.nations[ni].threat.min(1));
                if self.rng.chance(0.5) { self.news(2, &format!("Quiet win in {}", nname), &format!("Officials credit \u{201c}our people abroad\u{201d}: {}", t.win)); }
            } else {
                self.nations[ni].host += 12; self.nations[ni].stab -= 8;
                self.method += 8 + t.exp / 2; self.exposure += t.exp / 2;
                self.teams[ti].dirty += 1; self.flags.dark += 1;
                if consc >= 4 { self.teams[ti].morale -= 1; }
                let kinds = [Kind::Leak, Kind::Leak, Kind::Revenge, Kind::Rival, Kind::Whistle];
                let k = kinds[self.rng.idx(kinds.len())];
                self.enqueue(3, 8, k, src.clone());
                text = t.dwin;
                self.remember(false, &format!("survivors in {}", nname), &format!("you ordered \u{201c}{}\u{201d} in {}", t.dirty.to_lowercase(), nname), 1);
                if self.rng.chance(0.5) { self.news(1, &format!("Deaths in {} raise questions", nname), "Local officials blame a foreign service. Arden declines to comment."); }
            }
            match t.id {
                "election" => self.nations[ni].align += if dirty { 25 } else { 15 },
                "coup" if dirty => { self.nations[ni].stab -= 25; self.nations[ni].align += 25; }
                "rebels" => self.nations[ni].stab -= 10,
                _ => {}
            }
            if a.op.pres { self.capital += 1; self.favor(10); self.pres_debt += 1; notes.push(format!("President {} is pleased.", self.president.name)); }
            if self.teams[ti].wins % 3 == 0 && self.teams[ti].skill < 5 {
                self.teams[ti].skill += 1;
                notes.push(format!("{} is getting sharper.", self.teams[ti].d().name));
            }
        } else {
            self.safety -= 3;
            if self.rng.chance(0.5) { self.nations[ni].threat = (self.nations[ni].threat + 1).min(3); }
            if !dirty { self.exposure += 3; self.method -= 2; } else {
                self.exposure += t.exp; self.nations[ni].host += 20; self.method += 5; self.flags.dark += 1;
                if self.rng.chance(0.4) {
                    // Caught in the act: someone has to take the fall.
                    let mut s = Scene::new(SceneId::Caught);
                    s.src = Some(src.clone()); s.team = ti; s.level = 1;
                    self.scenes.push_back(s);
                } else { self.enqueue(1, 3, Kind::Leak, src.clone()); }
            }
            if a.op.pres { self.capital -= 1; self.favor(-10); notes.push(format!("President {} wanted this one.", self.president.name)); }
            text = t.fail;
            if self.rng.chance(0.4) { self.news(0, &format!("Botched operation in {}, sources say", nname), "Two officials describe a failed Arden mission."); }
            if (t.spec == "direct" || t.spec == "extraction") && self.rng.chance(0.35) {
                let tm = &mut self.teams[ti];
                tm.down = self.turn + 2; tm.skill = (tm.skill - 1).max(1); tm.morale -= 1;
                self.flags.casualty = Some(ti);
                notes.push(format!("{} lost an operator. The team stands down for two months.", tm.d().name));
            }
        }
        self.teams[ti].morale = clamp(self.teams[ti].morale, 1, 5);
        self.follow_up(t.id, ni, win, dirty);
        let outcome = if !win { "fail" } else if dirty { "dirty" } else { "clean" };
        self.flag(&format!("op:{}:{}:{}", t.id, NATIONS[ni].id, outcome));
        self.flag(&format!("{}:{}", outcome, NATIONS[ni].id));
        let approach = if dirty { "Over the line" } else { "By the book" };
        let mut body = text.to_string();
        for n in notes { body.push(' '); body.push_str(&n); }
        Report { title: format!("{}, {} ({}, {}% odds, {})", t.name, nname, approach, odds, self.teams[ti].d().name), good: win, text: body }
    }

    fn start_story(&mut self, src: Src) {
        let pool: Vec<&(&str, usize)> = REPORTERS.iter().filter(|r| Some(r.0.to_string()) != self.flags.reporter_dead && Some(r.0.to_string()) != self.flags.reporter_jailed).collect();
        let pool = if pool.is_empty() { REPORTERS.iter().collect() } else { pool };
        let r = pool[self.rng.idx(pool.len())];
        let headline = headline(1, &src.op, &src.nation, r.0);
        self.story = Some(Story {
            reporter: r.0.into(), outlet: r.1, op: src.op, nation: src.nation,
            level: 1, progress: 20, locked: false, open: 3, intel: false, acted: 0, headline,
        });
        self.scenes.push_back(Scene::new(SceneId::Leak));
    }

    /// A power move or presidential favor was discovered: it becomes a story, or feeds the current one.
    fn scandal(&mut self, what: &str) {
        self.flags.caught_moves += 1;
        self.add_evidence(what, 8);
        self.exposure += 8;
        self.president.approval -= 4;
        self.news(1, &format!("NIA Director accused: {}", what.to_lowercase()), "Sources inside the agency describe a Director building a private empire.");
        match self.story.as_mut() {
            Some(st) => st.progress += 20,
            None => self.start_story(Src { op: what.into(), nation: "Arden".into() }),
        }
    }

    fn escalate(&mut self, why: &str) -> String {
        let st = self.story.as_mut().unwrap();
        st.level += 1;
        st.progress = st.progress.max(40);
        st.headline = headline(st.level, &st.op, &st.nation, &st.reporter);
        let out = format!("{} {} now has a new story: \u{201c}{}\u{201d}.", why, st.reporter, st.headline);
        self.exposure += 3 * st.level;
        out
    }

    /// Odds of a cover-up rung, after the Press Shield Law and story level.
    pub fn rung_odds(&self, idx: usize) -> i32 {
        let g = &RUNGS[idx];
        let st = match &self.story { Some(s) => s, None => return g.odds };
        let shield = if idx >= 3 { 8 * self.checks[SHIELD] } else { 0 };
        clamp(g.odds + if st.intel { 15 } else { 0 } - (st.level - 1) * 5 - shield, 5, 95)
    }

    /// One move on the cover-up ladder. Returns the outcome text.
    pub fn cover(&mut self, idx: usize) -> Result<String, String> {
        self.busy()?;
        let st = self.story.as_ref().ok_or("No story is running.")?;
        if st.acted == self.turn { return Err("You already responded this month.".into()); }
        if idx >= RUNGS.len() || idx > st.open { return Err("That option is not open yet.".into()); }
        if st.locked && idx > 0 { return Err("Too public now. Only coming clean is left.".into()); }
        let g = &RUNGS[idx];
        if self.budget < g.cost { return Err("Not enough budget.".into()); }
        if self.capital < g.capital { return Err("Not enough political capital.".into()); }
        let crew = if g.team {
            match (0..self.teams.len()).find(|&i| self.team_ready(i) && self.teams[i].consc <= 2) {
                Some(i) => Some(i),
                None => return Err("No available team will do this.".into()),
            }
        } else { None };
        let turn = self.turn;
        let odds = self.rung_odds(idx);
        let (reporter, outlet, level, intel) = (st.reporter.clone(), st.outlet, st.level, st.intel);
        let paper = OUTLETS[outlet].0;
        self.budget -= g.cost;
        self.capital -= g.capital;
        if idx == 0 {
            self.exposure += 5 + 3 * level; self.patience += 8; self.method -= 15; self.capital = (self.capital - 1).max(0);
            self.flags.cameclean += 1;
            let out = format!("You confirmed the core facts to {} before they printed. It hurts, but it is your version.", paper);
            self.news(outlet, "NIA Director admits mistakes", "In a rare statement, the Director confirmed parts of the story and promised a review.");
            self.log(&out, "clean");
            self.story = None;
            self.clamp_all();
            return Ok(out);
        }
        self.method += g.ruth;
        let ok = self.rng.f() * 100.0 < odds as f64;
        {
            let st = self.story.as_mut().unwrap();
            st.acted = turn;
            st.intel = false;
            if idx == st.open && st.open < RUNGS.len() - 1 { st.open += 1; }
        }
        let out;
        if ok {
            if g.intel {
                let st = self.story.as_mut().unwrap();
                st.intel = true; st.progress = (st.progress - g.cut).max(0);
                self.files += 1;
                out = format!("You now know who {} talks to, and you have a new file. The next move will land harder.", reporter);
            } else if g.kill {
                if !g.team {
                    self.flags.reporter_jailed = Some(reporter.clone());
                    self.enqueue(5, 8, Kind::Leak, Src { op: format!("the framing of {}", reporter), nation: "Arden".into() });
                    self.news(2, &format!("{} arrested", reporter), "Prosecutors cite documents found during a search. Supporters call it a setup.");
                    out = format!("{} was arrested on charges that will not survive an appeal. The story died with the arrest.", reporter);
                } else {
                    let c = crew.unwrap();
                    self.flags.reporter_dead = Some(reporter.clone());
                    self.exposure += 10;
                    self.teams[c].dirty += 1;
                    self.enqueue(3, 6, Kind::Whistle, Src { op: format!("what happened to {}", reporter), nation: "Arden".into() });
                    self.news(outlet, &format!("{} dies in late-night crash", reporter), "Colleagues say the reporter had been receiving threats.");
                    out = format!("{} handled it. {} will not be filing again. Nobody in this building will ever say it out loud.", self.teams[c].d().name, reporter);
                }
                self.flags.buried += 1;
                self.story = None;
                self.log(&out, "dirty");
                self.clamp_all();
                return Ok(out);
            } else {
                let st = self.story.as_mut().unwrap();
                st.progress -= g.cut + if intel { 10 } else { 0 };
                let mut o = format!("{}: it worked. The story stalls.", g.label);
                if st.progress <= 0 {
                    o.push_str(&format!(" {}'s editor spiked it. Buried, for now.", reporter));
                    self.story = None;
                    self.flags.buried += 1;
                    self.exposure = (self.exposure - 5).max(0);
                }
                out = o;
            }
        } else if g.team {
            let st = self.story.as_mut().unwrap();
            st.locked = true; st.level += 2; st.progress = st.progress.max(70);
            st.headline = headline(4, &st.op, &st.nation, &st.reporter);
            out = format!("It went wrong in public. {} survived, and every outlet in the country is now running \u{201c}{}\u{201d}.", reporter, st.headline);
            self.news(outlet, &format!("Attempt on {}'s life", reporter), "Police are investigating. The reporter blames the NIA.");
            self.exposure += 20;
        } else if idx >= 5 && level >= 2 {
            let mut o = self.escalate(&format!("{} backfired.", g.label));
            self.story.as_mut().unwrap().locked = true;
            o.push_str(&format!(" {} is a martyr to the press now. Nothing will stop this story.", reporter));
            out = o;
        } else if idx >= 3 {
            out = self.escalate(&format!("{} backfired.", g.label));
        } else {
            self.story.as_mut().unwrap().progress += 8;
            out = format!("{} did not work. {} is still digging.", g.label, reporter);
        }
        self.log(&out, if idx >= 3 { "dirty" } else { "" });
        self.clamp_all();
        Ok(out)
    }

    /// Why a power move is not possible right now, if it is not.
    pub fn move_block(&self, i: usize) -> Option<String> {
        let m = &MOVES[i];
        if self.moved == self.turn { return Some("You already made a power move this month.".into()); }
        if let Some(c) = m.check { if self.checks[c] == 0 { return Some(format!("The {} is already gutted.", CHECKS[c].0)); } }
        if i == 1 && self.president.party == Party::Civic { return Some("A Civic President will not fire a watchdog.".into()); }
        if i == 5 && self.black_budget { return Some("The black budget is already open.".into()); }
        if self.budget < m.cost { return Some("Not enough budget.".into()); }
        if self.capital < m.capital { return Some("Not enough political capital.".into()); }
        if self.files < m.files { return Some("Not enough files.".into()); }
        if self.president.favor < m.favor { return Some(format!("Needs the President's favor at {} or more.", m.favor)); }
        None
    }

    /// Make a power move: a countermeasure against a check, or a grab for power.
    pub fn power_move(&mut self, i: usize) -> Result<String, String> {
        self.busy()?;
        if i >= MOVES.len() { return Err("No such move.".into()); }
        if let Some(b) = self.move_block(i) { return Err(b); }
        let m = &MOVES[i];
        self.moved = self.turn;
        self.budget -= m.cost; self.capital -= m.capital; self.files -= m.files;
        self.method += m.ruth;
        let mut out = match i {
            0 => { self.checks[OVERSIGHT] -= 1; self.power += 6; self.seat_friendly_chair(); format!("{} now runs the committee's agenda.", self.chair_name()) }
            1 => { self.checks[IG] -= 1; self.power += 6; self.favor(-5); format!("President {} signs the order. The Inspector General's office is cut back.", self.president.name) }
            2 => { self.checks[WARRANT] -= 1; self.power += 6; "The order is signed. Less paperwork stands between you and a dirty job.".to_string() }
            3 => { self.checks[SHIELD] -= 1; self.power += 6; "Two owners call their editors. The shield law's sponsor discovers new priorities.".to_string() }
            4 => { self.files += 1; self.power += 3; "A new file goes into your safe.".to_string() }
            5 => { self.black_budget = true; self.power += 5; "Money now flows to the agency that no committee will ever see.".to_string() }
            _ => { self.power += 10; for t in &mut self.teams { t.consc = (t.consc - 1).max(1); } "Your people now sit in every key office. The teams are a little less squeamish.".to_string() }
        };
        if self.rng.pct(m.risk) {
            out.push_str(" But someone noticed. It is becoming a scandal.");
            self.scandal(m.label);
        }
        self.log(&out, "dirty");
        self.clamp_all();
        Ok(out)
    }

    fn fire_queue(&mut self, reports: &mut Vec<Report>) {
        let turn = self.turn;
        let due: Vec<Queued> = self.queue.iter().filter(|q| q.fire <= turn).cloned().collect();
        self.queue.retain(|q| q.fire > turn);
        for q in due {
            if self.rng.f() > 0.45 + self.exposure as f64 / 200.0 { continue; }
            match q.kind {
                Kind::Leak => {
                    if self.story.is_none() {
                        reports.push(Report { title: "Blowback: a leak".into(), good: false, text: format!("A reporter is asking about {} in {}.", q.src.op, q.src.nation) });
                        self.start_story(q.src);
                    } else {
                        let st = self.story.as_mut().unwrap();
                        st.progress += 15;
                        reports.push(Report { title: "Blowback: another source".into(), good: false, text: format!("A second source is talking to {}.", st.reporter) });
                    }
                }
                Kind::Revenge => { let mut s = Scene::new(SceneId::Revenge); s.src = Some(q.src); self.scenes.push_back(s); }
                Kind::Whistle => { let mut s = Scene::new(SceneId::Whistle); s.src = Some(q.src); self.scenes.push_back(s); }
                Kind::Rival => {
                    let ni = (0..self.nations.len()).find(|&i| self.nation_name(i) == q.src.nation).unwrap_or(0);
                    self.nations[ni].align -= 20; self.safety -= 3;
                    reports.push(Report { title: "Blowback: the rival exploits it".into(), good: false, text: format!("The Eastern Directorate is using {} in {} as proof of what we are. Opinion there turns against us.", q.src.op, self.nation_name(ni)) });
                }
            }
        }
    }

    fn election(&mut self, reports: &mut Vec<Report>) {
        let inc = self.president.party;
        let chance = clamp(self.president.approval + self.tilt, 5, 95);
        let keep = self.rng.pct(chance);
        self.tilt = 0;
        let winner = if keep { inc } else { inc.other() };
        if keep {
            self.president.approval = 50;
            reports.push(Report { title: "Election night".into(), good: true, text: format!("President {} wins another term for the {}.", self.president.name, inc.name()) });
            self.news(2, &format!("{} re-elected", self.president.name), "The President thanks voters for \u{201c}a mandate for strength.\u{201d}");
            self.news(1, "Four more years", "The opposition promises to keep pressing on the NIA.");
            return;
        }
        self.past_presidents.push(self.president.name.clone());
        let pool = if winner == Party::Unity { UNITY_NAMES } else { CIVIC_NAMES };
        let name = pool.iter().find(|n| !self.past_presidents.iter().any(|p| p == *n)).unwrap_or(&pool[0]).to_string();
        reports.push(Report { title: "Election night".into(), good: false, text: format!("{} of the {} wins. A new President will decide whether you stay.", name, winner.name()) });
        self.news(0, &format!("{} wins the presidency", name), &format!("The {} takes the White House. Questions turn to the NIA's Director.", winner.name()));
        self.president = President { name, party: winner, favor: 30, approval: 55, insured: false };
        self.ag_idx += 1;
        let ag = self.ag_name().to_string();
        if let Some(c) = self.case.as_mut() {
            c.ag = ag.clone();
            c.evidence += if winner == Party::Civic { 10 } else { -15 };
            reports.push(Report { title: "A new Attorney General".into(), good: winner != Party::Civic, text: format!("{} takes over the case against you{}.", ag, if winner == Party::Civic { ", and means it" } else { ", with less enthusiasm" }) });
        }
        if winner == Party::Civic {
            let base = DIFFICULTY[self.difficulty].1;
            for c in 0..4 { if self.checks[c] < base[c].max(1) { self.checks[c] += 1; } }
            reports.push(Report { title: "Reform".into(), good: false, text: "The new Civic administration restores part of every gutted check and balance.".into() });
        }
        self.scenes.push_back(Scene::new(SceneId::NewPres));
    }

    /// Ends the month and returns the month report.
    pub fn end_turn(&mut self) -> Result<Vec<Report>, String> {
        self.busy()?;
        let mut reports = vec![];
        let turn = self.turn;
        let (done, keep): (Vec<Active>, Vec<Active>) = self.active.drain(..).partition(|a| a.ends <= turn);
        self.active = keep;
        for a in done { let r = self.resolve(a); reports.push(r); }
        if self.plan.as_ref().map_or(false, |p| p.ends.map_or(false, |e| e <= turn)) { let r = self.resolve_plan(); reports.push(r); }
        let expired: Vec<Offer> = self.offers.iter().filter(|o| o.expires <= turn).cloned().collect();
        self.offers.retain(|o| o.expires > turn);
        for o in expired {
            let n = &mut self.nations[o.nation];
            n.threat = (n.threat + 1).min(3);
            self.safety -= 2;
            if o.pres { self.capital = (self.capital - 1).max(0); self.favor(-8); }
            reports.push(Report { title: format!("Missed: {}, {}", OPS[o.tpl].name, self.nation_name(o.nation)), good: false, text: "Nobody went. The situation got worse.".into() });
        }
        self.fire_queue(&mut reports);
        self.world_news();
        if let Some(r) = self.case_month() { reports.push(r); }
        if let Some(st) = self.story.as_mut() {
            st.progress += 12 + 5 * st.level + if st.locked { 15 } else { 0 } + self.rng.range(0, 5);
            if st.progress >= 100 {
                let st = self.story.take().unwrap();
                let ov = self.checks[OVERSIGHT];
                let grace = self.saving_grace();
                let k = if grace.is_some() { 2 } else { 1 };
                self.exposure += 8 * st.level / k; self.patience -= 6 * st.level * ov / k; self.flags.published += 1;
                self.president.approval -= 5 * st.level / k;
                let hit = if self.president.party == Party::Civic { 10 } else { 5 };
                self.favor(-hit * st.level / k);
                if let Some(g) = grace { reports.push(Report { title: "A saving grace".into(), good: true, text: format!("{} The damage is halved.", g) }); }
                reports.push(Report { title: "Published".into(), good: false, text: format!("{} ran \u{201c}{}\u{201d} by {}.", OUTLETS[st.outlet].0, st.headline, st.reporter) });
                self.news(st.outlet, &st.headline, &format!("By {}. The NIA declined to comment.", st.reporter));
                self.add_evidence(&format!("\u{201c}{}\u{201d}, {}", st.headline, OUTLETS[st.outlet].0), 5 * st.level);
                if ov > 0 {
                    let mut s = Scene::new(SceneId::Hearing);
                    s.level = st.level; s.headline = st.headline;
                    self.scenes.push_back(s);
                } else {
                    reports.push(Report { title: "No hearing".into(), good: true, text: "With the committee gutted, nobody can call you to testify.".into() });
                }
            }
        }
        let cand: Vec<usize> = (0..self.nations.len()).filter(|&i| NATIONS[i].id != "sovra").collect();
        let rv = cand[self.rng.idx(cand.len())];
        self.nations[rv].align -= self.rng.range(5, 10);
        let moves = ["funds a newspaper", "bribes a customs chief", "opens a trade office", "recruits an army colonel"];
        let mv = moves[self.rng.idx(moves.len())];
        let rtext = format!("The Eastern Directorate {} in {}.", mv, self.nation_name(rv));
        reports.push(Report { title: "Rival move".into(), good: false, text: rtext.clone() });
        if self.rng.chance(0.5) { self.news(0, &format!("Sovran influence grows in {}", self.nation_name(rv)), &rtext); }
        if self.rng.chance(0.35) {
            let i = self.rng.idx(self.nations.len());
            self.nations[i].threat = (self.nations[i].threat + 1).min(3);
        }
        for i in 0..self.nations.len() {
            if self.nations[i].threat >= 3 { self.safety -= 1; }
            let n = &mut self.nations[i];
            if n.stab < 50 { n.stab += 1; }
            n.host -= 1;
        }
        // Money, heat and power.
        self.budget += if self.patience < 30 && self.checks[OVERSIGHT] > 0 { 30 } else { 45 } + if self.black_budget { 15 } else { 0 };
        if self.black_budget && self.rng.pct(4 * (self.checks[IG] + self.checks[OVERSIGHT])) { self.scandal("Black budget uncovered"); }
        self.exposure -= 4;
        let wars = self.nations.iter().filter(|n| n.war).count() as i32;
        if wars > 0 { self.safety -= wars; self.president.approval -= wars; self.budget -= 5 * wars; }
        if self.checks[OVERSIGHT] > 0 { self.patience += self.committee_mood() / 30; }
        self.patience += if self.exposure > 60 { -2 * self.checks[OVERSIGHT] } else if self.exposure > 40 { -self.checks[OVERSIGHT] } else { 1 };
        if self.turn % 4 == 0 { self.capital += 1; }
        if self.turn % 3 == 0 { self.power += self.puppets.iter().filter(|p| !p.done).count() as i32; }
        let base = DIFFICULTY[self.difficulty].1;
        self.power += (0..4).filter(|&c| self.checks[c] == 0 && base[c] > 0).count() as i32 + if self.files >= 3 { 1 } else { 0 };
        let swing = (self.safety - 55) / 10 + self.rng.range(-3, 3);
        self.president.approval = clamp(self.president.approval + swing, 10, 90);
        if self.turn % 3 == 0 {
            let p = self.president.approval;
            let o = if self.president.party == Party::Unity { 2 } else { 0 };
            self.news(o, &format!("President {}'s approval at {}%", self.president.name, p), if p >= 50 { "Voters credit the administration on security." } else { "Voters sour on the administration." });
        }
        self.clamp_all();
        if self.turn % PRES_TERM == 0 && self.turn < TERM { self.election(&mut reports); self.congress_elections(&mut reports); }
        self.turn += 1;
        if self.check_over() { return Ok(reports); }
        if self.turn > TERM { self.over = Some(Over::Term); return Ok(reports); }
        let want = if self.turn > 8 { 6 } else { 5 };
        self.gen_offers(want);
        if self.president.favor <= 0 && !self.scenes.iter().any(|s| s.id == SceneId::NewPres) {
            if self.president.insured { self.president.favor = 10; reports.push(Report { title: "The President fumes".into(), good: false, text: "The President would fire you if they could. Your files say they cannot.".into() }); }
            else { self.scenes.push_back(Scene::new(SceneId::Ousted)); }
        }
        if self.turn % PRES_TERM == 0 && self.turn < TERM {
            self.scenes.push_back(Scene::new(SceneId::Election));
        } else if self.turn == 18 {
            self.scenes.push_back(Scene::new(SceneId::Budget));
        } else if self.turn > 2 && self.scenes.is_empty() && !self.plot_beat() {
            self.random_beat();
        }
        if self.turn > 1 && self.over.is_none() { self.maybe_situation(); }
        if self.over.is_none() { self.story_tick(); }
        Ok(reports)
    }

    /// Each month may bring a presidential ask, a story event, a world event or a scandal.
    fn random_beat(&mut self) {
        let r = self.rng.f();
        let scandal_odds = 0.15 + self.exposure as f64 / 400.0;
        if r < 0.28 {
            let mut s = Scene::new(SceneId::Ask);
            let asks: &[i32] = if self.president.party == Party::Unity { &[ASK_RIVAL, ASK_BURY, ASK_DIRT, -1, -2] } else { &[ASK_BOOKS, ASK_REFORM, -1, -2] };
            let a = asks[self.rng.idx(asks.len())];
            if a == -2 && self.regime_ask() { return; }
            if a < 0 {
                s.id = SceneId::President;
                let c: Vec<usize> = (0..self.nations.len()).filter(|&i| self.nations[i].threat >= 1).collect();
                s.nation = if c.is_empty() { 0 } else { c[self.rng.idx(c.len())] };
            } else { s.level = a; }
            self.scenes.push_back(s);
        } else if r < 0.45 {
            let ok: Vec<SceneId> = EVENTS.iter().copied().filter(|e| !self.seen.contains(e) && self.event_ok(*e)).collect();
            if !ok.is_empty() {
                let e = ok[self.rng.idx(ok.len())];
                self.seen.push(e);
                let mut s = Scene::new(e);
                if e == SceneId::Letter { s.team = self.flags.casualty.unwrap_or(0); }
                self.scenes.push_back(s);
            }
        } else if r < 0.68 {
            let ok: Vec<SceneId> = WORLD_EVENTS.iter().copied().filter(|e| self.cooled(*e, 8)).collect();
            if !ok.is_empty() {
                let e = ok[self.rng.idx(ok.len())];
                self.mark_seen(e);
                let mut s = Scene::new(e);
                s.nation = self.rng.idx(self.nations.len());
                if e == SceneId::Summit { s.nation = 1; }
                self.scenes.push_back(s);
            }
        } else if r < 0.68 + scandal_odds {
            let ok: Vec<SceneId> = SCANDALS.iter().copied().filter(|e| self.cooled(*e, 10) && (*e != SceneId::Ghost || self.old_sin().is_some())).collect();
            if !ok.is_empty() {
                // Old sins come back first when you have them.
                let e = if ok.contains(&SceneId::Ghost) && self.rng.chance(0.5) { SceneId::Ghost } else { ok[self.rng.idx(ok.len())] };
                self.mark_seen(e);
                let mut s = Scene::new(e);
                if e == SceneId::Ghost {
                    let i = self.old_sin().unwrap();
                    self.deeds[i].used = true;
                    s.src = Some(Src { op: self.deeds[i].what.clone(), nation: self.deeds[i].who.clone() });
                    s.level = self.turn - self.deeds[i].turn;
                }
                self.scenes.push_back(s);
            }
        }
    }

    fn check_over(&mut self) -> bool {
        if self.over.is_some() { return true; }
        if self.exposure >= 100 {
            self.exposure = 85;
            self.add_evidence("A public firestorm over everything at once", 20);
            if self.checks[IG] == 0 && self.checks[OVERSIGHT] == 0 {
                self.favor(-15);
                self.news(1, "The Director nobody can touch", "Every watchdog that could act has been gutted. The scandal rages on, and nothing happens.");
            }
        }
        let charges = self.case.as_ref().map_or(false, |c| c.evidence >= 100);
        if self.patience <= 0 && self.checks[OVERSIGHT] > 0 {
            if let Some(g) = self.saving_grace() { self.patience = 20; self.log(&format!("{} The committee backs off.", g), "clean"); }
            else { self.last_stand(0); }
        } else if charges {
            if self.checks[IG] > 0 || self.checks[OVERSIGHT] > 0 {
                if let Some(g) = self.saving_grace() { if let Some(c) = self.case.as_mut() { c.evidence = 70; } self.log(&format!("{} The prosecutor decides not to charge you, for now.", g), "clean"); }
                else { self.last_stand(1); }
            } else if let Some(c) = self.case.as_mut() { c.evidence = 99; }
        }
        if self.patience <= 0 && self.checks[OVERSIGHT] == 0 { self.patience = 1; }
        self.over.is_some()
    }

    fn event_ok(&self, e: SceneId) -> bool {
        match e {
            SceneId::Deputy => self.method >= 25,
            SceneId::Voss => self.turn >= 4,
            SceneId::Letter => self.flags.casualty.is_some(),
            SceneId::Editor => self.story.as_ref().map_or(false, |s| !s.locked),
            _ => self.turn >= 3,
        }
    }

    fn clamp_all(&mut self) {
        self.capital = clamp(self.capital, 0, 10);
        self.exposure = clamp(self.exposure, 0, 100);
        self.patience = clamp(self.patience, 0, 100);
        self.method = clamp(self.method, -100, 100);
        self.safety = clamp(self.safety, 0, 100);
        self.power = clamp(self.power, 0, 100);
        self.files = self.files.max(0);
        self.budget = self.budget.max(0);
        for c in &mut self.checks { *c = clamp(*c, 0, 3); }
        self.president.favor = clamp(self.president.favor, 0, 100);
        self.president.approval = clamp(self.president.approval, 5, 95);
        for n in &mut self.nations { n.stab = clamp(n.stab, 0, 100); n.align = clamp(n.align, -100, 100); n.host = clamp(n.host, 0, 100); }
        for t in &mut self.teams { t.morale = clamp(t.morale, 1, 5); }
    }

    fn src_text(sc: &Scene) -> (String, String) {
        sc.src.as_ref().map_or(("an old operation".into(), "Arden".into()), |s| (s.op.clone(), s.nation.clone()))
    }

    fn pres_role(&self) -> String { format!("President of Arden, {}", self.president.party.name()) }

    pub fn scene_view(&self) -> Option<SceneView> {
        let sc = self.scenes.front()?;
        let v = |title: &str, speaker: &str, role: &str, body: String, choices: &[&str]| SceneView {
            title: title.into(), speaker: speaker.into(), role: role.into(), body,
            choices: choices.iter().map(|c| c.to_string()).collect(), enabled: vec![true; choices.len()],
        };
        let (op, nat) = Self::src_text(sc);
        let p = self.president.name.clone();
        let chair = self.chair_name();
        let mut view = match sc.id {
            SceneId::RegimeAsk | SceneId::PlanMethod | SceneId::PlanCrew | SceneId::PlanPick | SceneId::Caught | SceneId::Silence | SceneId::FallBack => self.plot_view(sc),
            SceneId::LastStand => self.stand_view(sc),
            SceneId::Situation => self.situation_view(sc),
            SceneId::Arc => self.arc_view(sc),
            SceneId::Intro => v("The purge", "Victor Kane", &self.pres_role(),
                format!("\u{201c}I fired every one of them, Director. Misaligned, the lot. This term I need an agency that delivers, and I need a Director who remembers who gave them the chair.\u{201d} Elena Hale, the only senior officer who survived the purge, waits outside to brief you. Your private agenda: {}. The checks on your power are set to {}.", AGENDAS[self.agenda].0, DIFFICULTY[self.difficulty].0),
                &["\u{201c}You'll have your results, Mr. President.\u{201d}"]),
            SceneId::Leak => {
                let st = self.story.as_ref();
                let (r, o, h) = st.map_or(("A reporter".into(), "a paper".into(), String::new()), |s| (s.reporter.clone(), OUTLETS[s.outlet].0.to_string(), s.headline.clone()));
                v("A reporter is calling", &r, &format!("Reporter, {}", o),
                    format!("\u{201c}Director, I'm working on a piece. Working headline: {}. I'd like your comment before it runs.\u{201d} The press desk will track the story. You can answer it once a month.", h),
                    &["\u{201c}No comment.\u{201d} Open the press desk."])
            }
            SceneId::Hearing => v("Closed hearing", &chair, "Oversight Committee",
                format!("\u{201c}After this morning's headline, \u{2018}{}\u{2019}, the committee has questions. You are under oath, Director.\u{201d}", sc.headline),
                &["Lie under oath.", "Deflect: \u{201c}National security.\u{201d}", "Blame a team leader.", "Come clean.", "Remind a member what is in their file (1 file)."]),
            SceneId::Revenge => v("Blowback: an attack", "Paul Weir", "Station Chief",
                format!("\u{201c}A car bomb went off outside our consulate in {}. Two of ours are dead. The claim of responsibility mentions {}.\u{201d}", nat, op),
                &["Retaliate.", "Investigate and mourn."]),
            SceneId::Whistle => v("An analyst has copied files", "Iris Vance", "Head of Security",
                format!("\u{201c}An analyst in records copied files about {}. We have her name. How do you want this handled?\u{201d}", op),
                &["Let her go to the Inspector General.", "Revoke her clearance.", "Have her watched and threatened."]),
            SceneId::Budget => v("Budget review", &chair, "Oversight Committee",
                format!("\u{201c}Mid-term review, Director. The committee has been keeping notes.\u{201d} Committee patience stands at {}.", self.patience),
                &["Hear the verdict."]),
            SceneId::Deputy => v("A word in private", "Elena Hale", "Deputy Director",
                "She closes the door behind her. \u{201c}Some of the teams are asking what we are now. I would like to be able to tell them.\u{201d}".into(),
                &["\u{201c}The rules have not changed.\u{201d}", "Replace her with someone who does not ask.", "Show her the threat files."]),
            SceneId::Voss => v("A back channel", "Anton Voss", "Director, Eastern Directorate",
                "\u{201c}A trade, colleague. Three terror cells, names and addresses. In return, one name: your asset inside my service.\u{201d}".into(),
                &["Give him the name.", "Refuse.", "Give him a false name."]),
            SceneId::Partner => v("A favor from Halvar", "Sten Aune", "Halvar Liaison",
                "\u{201c}We hold a suspect. Send us your questions. Please do not ask how we get the answers.\u{201d}".into(),
                &["Send the questions.", "Object formally.", "Send an observer with the questions."]),
            SceneId::President => v("A call from the White House", &p, &self.pres_role(),
                format!("\u{201c}I need results in {} before the summit. I do not need to know how.\u{201d}", self.nation_name(sc.nation)),
                &["\u{201c}You'll have them.\u{201d}", "\u{201c}It can't be rushed.\u{201d}"]),
            SceneId::Walkin => v("A walk-in", "Dana Pryor", "Corvel Station Chief",
                "\u{201c}A man just walked into the embassy. Says he carries rival courier codes. He wants a passport tonight.\u{201d}".into(),
                &["Bring him in.", "Turn him away."]),
            SceneId::Letter => v("A letter", "Maren Holt", "Widow of an operator",
                format!("\u{201c}My husband served with {}. They told me it was a training accident. I would like the truth, Director.\u{201d}", TEAMS[self.teams[sc.team].def].name),
                &["Meet her privately.", "Keep it classified."]),
            SceneId::Editor => {
                let r = self.story.as_ref().map_or("the reporter".to_string(), |s| s.reporter.clone());
                v("An editor's offer", "Celia Brandt", "Editor, The Patriot Herald",
                    format!("\u{201c}I can run a hit piece on {} tomorrow. All I need is a real scoop. Say, Halvar's secret arms sale.\u{201d}", r),
                    &["Give her the scoop.", "Decline."])
            }
            SceneId::Ask => match sc.level {
                ASK_RIVAL => v("A private request", &p, &self.pres_role(),
                    "\u{201c}My rival for the nomination meets people he should not. I want to know who. Quietly, Director. Domestic, I know. Do it anyway.\u{201d}".into(),
                    &["Put a team on the rival.", "Refuse: the NIA does not spy at home."]),
                ASK_BURY => v("A private request", &p, &self.pres_role(),
                    "\u{201c}A reporter is sniffing around my campaign money. You have ways to make that go away. Use them.\u{201d}".into(),
                    &["Bury it for the President.", "Bury it, and keep a copy of the file for yourself.", "Refuse."]),
                ASK_DIRT => v("A private request", &p, &self.pres_role(),
                    "\u{201c}The committee chair is a problem for both of us. Find me something on her.\u{201d}".into(),
                    &["Find it and hand it over.", "Find it and keep it.", "Refuse."]),
                ASK_BOOKS => v("A request for openness", &p, &self.pres_role(),
                    "\u{201c}My reform commission wants to see what this agency has been doing. All of it. I promised the country sunlight, Director.\u{201d}".into(),
                    &["Open the books.", "Hand over a cleaned-up version.", "Refuse."]),
                _ => v("A request for support", &p, &self.pres_role(),
                    "\u{201c}I want you to testify in favor of my reform bill. It will strengthen the watchdogs. Your watchdogs.\u{201d}".into(),
                    &["Testify for the bill.", "Refuse."]),
            },
            SceneId::Election => v("Election month", "Elena Hale", "Deputy Director",
                format!("\u{201c}The polls give President {} about {}% of keeping the {} in power. We could help the numbers move, one way or the other. It would be the most dangerous thing we ever did.\u{201d}", p, self.president.approval, self.president.party.name()),
                &["Stay out of it.", "Tilt the vote for the President (2 files).", "Tilt the vote for the challenger (2 files)."]),
            SceneId::NewPres => v("The new President", &p, &self.pres_role(),
                format!("\u{201c}Director. Most of my advisers want you gone. Give me one reason I should keep you.\u{201d} President {} has not decided about you yet.", p),
                &["Pledge loyalty.", "Offer files on their rivals (1 file).", "Remind them what is in their own file (2 files).", "Resign."]),
            SceneId::Ousted => v("Called to the Oval Office", &p, &self.pres_role(),
                "\u{201c}I have lost confidence in you, Director. I want your resignation on my desk by tonight.\u{201d}".into(),
                &["Go quietly.", "Show the President their file (2 files)."]),
            SceneId::Quake => {
                let n = self.nation_name(sc.nation);
                v(&format!("Earthquake in {}", n), "Paul Weir", "Station Chief",
                    format!("\u{201c}A big one. Half of {}'s capital is down. Our people could help dig. Or we could use the chaos to put ears in places we never could before.\u{201d}", n),
                    &["Send a team to help the rescue (15 budget).", "Use the chaos to plant listening posts.", "Stay out of it."])
            }
            SceneId::Summit => v("A peace summit in Corvel", "Elena Hale", "Deputy Director",
                "\u{201c}Every foreign minister in the region will be in one hotel for three days. Corvel asks us to help with security. Some of our people would rather help themselves.\u{201d}".into(),
                &["Guard the summit (20 budget).", "Bug the delegations.", "Leave it to Corvel's police."]),
            SceneId::MoleHunt => v("A mole?", "Iris Vance", "Head of Security",
                "\u{201c}Three of our sources were rolled up in a month. Someone here is talking to the Eastern Directorate.\u{201d}".into(),
                &["Polygraph everyone.", "Run a quiet investigation (20 budget).", "It's a coincidence. Move on."]),
            SceneId::Shutdown => v("Budget freeze", &chair, "Oversight Committee",
                "\u{201c}Congress failed to pass a budget. Every agency takes a cut this month, Director. Unless you have friends.\u{201d}".into(),
                &["Spend political capital to exempt the NIA (1 capital).", "Tighten belts (lose 40 budget).", "Quietly use the black budget."]),
            SceneId::OldProgram => v("Scandal: the old program", "Jonah Reed", "NIA Press Office",
                "\u{201c}The Capital Record has files on Program Bellwether. Secret prisons in Ombara, run by the leadership Kane purged. It happened before you. It is still your agency.\u{201d}".into(),
                &["Blame the old leadership.", "Defend the agency's past.", "Declassify everything."]),
            SceneId::Contractor => v("Scandal: the contractor", "Jonah Reed", "NIA Press Office",
                "\u{201c}One of our security contractors billed us for guards who never existed. Millions. A reporter has the invoices.\u{201d}".into(),
                &["Fire them publicly.", "Bury it and keep the file.", "Hand it to the Inspector General."]),
            SceneId::Affair => v("Scandal: the chief of staff", "Iris Vance", "Head of Security",
                "\u{201c}Your chief of staff is sleeping with a Belomir diplomat. We have photos. So, soon, will the press.\u{201d}".into(),
                &["Fire him quietly.", "Turn it into an operation.", "Ignore it."]),
            SceneId::Expenses => v("Scandal: your expenses", "Jonah Reed", "NIA Press Office",
                "\u{201c}The Record says you flew your family to Sundara on an agency jet. They have the flight logs.\u{201d}".into(),
                &["Pay it back and apologize (20 budget).", "Call it a security necessity.", "Leak a bigger story to change the subject."]),
            SceneId::Ghost => v("An old decision comes back", "Jonah Reed", "NIA Press Office",
                format!("\u{201c}{} months ago, {}. Someone who was there is talking to a reporter now. {} want it known.\u{201d}", sc.level, op, capitalize(&nat)),
                &["Get ahead of it and come clean.", "Deny everything.", "Find the source."]),
        };
        // An old good deed can be called in when you are in trouble.
        let trouble = SCANDALS.contains(&sc.id) || sc.id == SceneId::Hearing || sc.id == SceneId::Caught;
        if trouble {
            if let Some(g) = self.goodwill() {
                let label = if sc.id == SceneId::Hearing { "Call a witness" } else { "Lean on goodwill" };
                view.choices.push(format!("{}: {}.", label, self.deeds[g].who));
                view.enabled.push(true);
            }
        }
        if sc.id == SceneId::Ousted && self.power >= 30 {
            view.choices.push(format!("Call in your network: Congress, donors, the generals ({}%).", self.network_odds()));
            view.enabled.push(true);
        }
        if sc.id == SceneId::Ousted && self.pres_debt >= 2 {
            view.choices.push(format!("Remind the President of the {} jobs you did for them.", self.pres_debt));
            view.enabled.push(true);
        }
        if sc.id == SceneId::Shutdown {
            view.enabled[0] = self.capital >= 1;
            view.enabled[2] = self.black_budget;
        }
        // Choices that need files say so in their label.
        for (i, c) in view.choices.iter().enumerate() {
            let need = if c.contains("(2 files") { 2 } else if c.contains("(1 file") { 1 } else { 0 };
            if need > self.files { view.enabled[i] = false; }
            if let Some(k) = c.find(" budget)") {
                let num: String = c[..k].chars().rev().take_while(|ch| ch.is_ascii_digit()).collect::<Vec<_>>().into_iter().rev().collect();
                let paren = c[..k - num.len()].ends_with('(');
                if paren && num.parse::<i32>().map_or(false, |b| b > self.budget) { view.enabled[i] = false; }
            }
        }
        Some(view)
    }

    /// Pick a choice in the current scene. Returns the outcome text, if any.
    pub fn choose(&mut self, i: usize) -> Result<Option<String>, String> {
        if self.setup { return Err("Choose a difficulty first.".into()); }
        let v = self.scene_view().ok_or("No scene.")?;
        if i >= v.choices.len() { return Err("No such choice.".into()); }
        if !v.enabled[i] { return Err("That choice is not available.".into()); }
        let label = v.choices[i].clone();
        let sc = self.scenes.pop_front().unwrap();
        let (op, nat) = Self::src_text(&sc);
        if label.starts_with("Call a witness") || label.starts_with("Lean on goodwill") {
            let g = self.goodwill().unwrap();
            self.deeds[g].used = true;
            let d = self.deeds[g].clone();
            let out = if sc.id == SceneId::Hearing {
                self.patience += 20; self.exposure -= 10;
                format!("{} testify that {}. The room goes quiet. The committee lets you go.", capitalize(&d.who), d.what)
            } else {
                self.exposure -= 3; self.president.approval += 2;
                self.news(0, &format!("{} rally behind the NIA", capitalize(&d.who)), &format!("They point out that {}.", d.what));
                format!("You call in an old debt: {} remember that {}. The scandal fizzles.", d.who, d.what)
            };
            self.clamp_all();
            self.log(&out, "clean");
            self.check_over();
            return Ok(Some(out));
        }
        if sc.id == SceneId::Ousted && label.starts_with("Call in your network") {
            let p = self.network_odds();
            self.power -= 20;
            let out = if self.rng.pct(p) {
                self.stands += 1; self.president.favor = 30;
                self.news(2, "Allies rally around embattled NIA Director", "Senators from both parties warn the White House.");
                "By midnight the President has had calls from eleven senators, three generals and the biggest donor in the party. The resignation request is withdrawn.".to_string()
            } else { self.over = Some(Over::Ousted); "The calls go out. Not enough of them are returned.".to_string() };
            self.clamp_all();
            self.log(&out, "note");
            return Ok(Some(out));
        }
        if label.starts_with("Remind the President") {
            self.president.favor = 30; self.pres_debt = 0;
            let out = "You list the jobs you did for the President, one by one. They tear up the letter.".to_string();
            self.log(&out, "note");
            return Ok(Some(out));
        }
        let out: Option<String> = match (sc.id, i) {
            (SceneId::RegimeAsk | SceneId::PlanMethod | SceneId::PlanCrew | SceneId::PlanPick | SceneId::Caught | SceneId::Silence | SceneId::FallBack, c) => self.plot_choose(&sc, c),
            (SceneId::LastStand, c) => self.stand_choose(&sc, c),
            (SceneId::Situation, c) => self.situation_choose(&sc, c),
            (SceneId::Arc, c) => self.arc_choose(&sc, c),
            (SceneId::Intro, _) | (SceneId::Leak, _) => None,
            (SceneId::Hearing, 0) => Some(if self.rng.chance(0.55) { self.patience += 5; self.method += 8; "They cannot prove otherwise. Today.".into() }
                else { self.patience -= 10 * self.checks[OVERSIGHT]; self.exposure += 15; self.flags.perjury = true; self.add_evidence("Your sworn testimony, contradicted by a cable", 20); "A committee aide produces a cable that contradicts you. Perjury is now on the table.".into() }),
            (SceneId::Hearing, 1) => { self.patience -= 4 * self.checks[OVERSIGHT]; Some("You give them nothing. They will remember that.".into()) }
            (SceneId::Hearing, 2) => {
                let ti = (0..self.teams.len()).max_by_key(|&t| self.teams[t].dirty).unwrap();
                self.patience += 5; self.method += 10;
                let what = if sc.headline.is_empty() { "the story in the papers".to_string() } else { format!("\u{201c}{}\u{201d}", sc.headline) };
                Some(self.blame_team_leader(ti, &what))
            }
            (SceneId::Hearing, 3) => { self.remember(true, "the committee's moderates", "you told them the truth under oath", 1); self.exposure -= 15; self.patience += 10; self.capital -= 2; self.method -= 15; self.favor(-10); Some("You tell them what happened. The President is not happy. The committee is calmer.".into()) }
            (SceneId::Hearing, _) => {
                self.files -= 1; self.patience += 15; self.method += 15; self.power += 5;
                if self.rng.pct(20) { self.scandal("Blackmailing the oversight committee"); Some("The member folds, then talks to a reporter.".into()) }
                else { Some("The member suddenly has no further questions. Neither do their friends.".into()) }
            }
            (SceneId::Revenge, 0) => { self.method += 10; self.safety += 2; self.exposure += 5; Some("The response is quick and loud.".into()) }
            (SceneId::Revenge, _) => { self.safety -= 3; self.method -= 3; Some("Two names go on the memorial wall.".into()) }
            (SceneId::Whistle, 0) => { self.add_evidence("An analyst's copied files, filed with the Inspector General", 12); self.remember(true, "the analyst who went to the Inspector General", "you let her report through proper channels", 2); self.exposure += 10; self.patience += 5; self.method -= 10; Some("The Inspector General opens a file. It is the legal way, and it will cost you.".into()) }
            (SceneId::Whistle, 1) => {
                self.method += 5;
                if self.rng.chance(0.6) { Some("She is transferred to a basement archive.".into()) }
                else { self.leak_or_push(Src { op, nation: nat }, 20); Some("She took copies home first.".into()) }
            }
            (SceneId::Whistle, _) => {
                self.method += 15;
                if self.rng.chance(0.7) { Some("She resigns and moves away.".into()) }
                else if self.story.is_none() { self.start_story(Src { op, nation: nat }); Some("She went to the press about the threats.".into()) }
                else { Some(self.escalate("She went to the press about the threats.")) }
            }
            (SceneId::Budget, _) => Some(if self.patience > 50 || self.checks[OVERSIGHT] == 0 { self.budget += 60; "The committee adds 60 to your budget.".into() } else { self.budget -= 30; "The committee cuts 30 from your budget.".into() }),
            (SceneId::Deputy, 0) => { self.remember(true, "Elena Hale", "you told the teams the rules had not changed", 1); self.method -= 5; for t in &mut self.teams { t.morale += 1; } Some("She does not quite believe you, but the teams hear it.".into()) }
            (SceneId::Deputy, 1) => { self.flags.hardliner = true; self.method += 10; self.power += 5; for t in &mut self.teams { t.morale -= 1; } Some("Hale is posted to an embassy. Her replacement signs whatever you send. Dirty approaches get easier.".into()) }
            (SceneId::Deputy, _) => { self.flags.hale_doubts = true; Some("She reads them in silence and leaves without a word.".into()) }
            (SceneId::Voss, 0) => { self.safety += 6; self.exposure += 5; self.method += 10; self.flags.betrayed_asset = true; Some("Three cells are rolled up. Your asset stops answering two days later.".into()) }
            (SceneId::Voss, 1) => Some("Voss replies with a single word: \u{201c}Pity.\u{201d}".into()),
            (SceneId::Voss, _) => Some(if self.rng.chance(0.5) { self.safety += 6; "He bought it, for now. Three cells are rolled up.".into() } else {
                let i = self.rng.idx(self.nations.len()); self.nations[i].align -= 15;
                format!("He saw through it. The Directorate punishes us in {}.", self.nation_name(i)) }),
            (SceneId::Partner, 0) => { self.safety += 4; self.method += 10; self.enqueue(3, 6, Kind::Leak, Src { op: "outsourced interrogation".into(), nation: "Halvar".into() }); Some("The answers come back fast and detailed.".into()) }
            (SceneId::Partner, 1) => { self.remember(true, "human rights groups", "you refused to outsource torture to Halvar", 2); self.nations[0].align -= 10; self.method -= 8; Some("Halvar is offended. The suspect is released for lack of evidence.".into()) }
            (SceneId::Partner, _) => { self.capital -= 1; self.method -= 3; self.safety += 2; Some("Slower answers, cleaner hands. The White House wanted it faster.".into()) }
            (SceneId::President, 0) => {
                self.capital += 1; self.favor(5);
                let ops = NATIONS[sc.nation].ops;
                let tpl = op_index(ops[self.rng.idx(ops.len())]);
                self.offers.retain(|o| o.nation != sc.nation);
                self.offers.push(Offer { uid: self.uid, tpl, nation: sc.nation, expires: self.turn + 1, pres: true });
                self.uid += 1;
                Some("A presidential request lands on your desk. Fail it and you pay.".into())
            }
            (SceneId::President, _) => { self.capital -= 1; self.method -= 3; self.favor(-8); Some("The line goes dead without a goodbye.".into()) }
            (SceneId::Walkin, 0) => Some(if self.rng.chance(0.25) { self.exposure += 8; "He was a plant. The Directorate now knows our Corvel station chief.".into() } else { self.safety += 4; "The codes are real.".into() }),
            (SceneId::Walkin, _) => Some("He leaves. You will never know.".into()),
            (SceneId::Letter, 0) => { self.remember(true, "Maren Holt", "you told her the truth about her husband", 1); self.teams[sc.team].morale += 1; self.method -= 3; Some("You tell her as much as you can. The team hears about it.".into()) }
            (SceneId::Letter, _) => { self.exposure -= 3; self.method += 3; for t in &mut self.teams { t.morale -= 1; } Some("Training accident. The teams notice.".into()) }
            (SceneId::Editor, 0) => { if let Some(s) = self.story.as_mut() { s.progress -= 30; } self.nations[0].align -= 15; self.method += 5; Some("The hit piece runs. Halvar is furious.".into()) }
            (SceneId::Editor, _) => Some("She shrugs. \u{201c}Your funeral.\u{201d}".into()),
            (SceneId::Ask, c) => Some(self.answer_ask(sc.level, c)),
            (SceneId::Quake, 0) => {
                let n = self.nation_name(sc.nation);
                self.budget -= 15; self.safety += 2; self.nations[sc.nation].align += 15; self.nations[sc.nation].host -= 10;
                self.remember(true, &format!("the people of {}", n), &format!("you sent rescuers to {} after the earthquake", n), 2);
                self.flag(&format!("aided:{}", NATIONS[sc.nation].id));
                self.news(2, &format!("Arden rescuers pull survivors from {} rubble", n), "Locals cheer the foreign teams.");
                Some(format!("Our people dig for nine days. {} will remember.", n))
            }
            (SceneId::Quake, 1) => {
                let n = self.nation_name(sc.nation).to_string();
                self.safety += 4; self.method += 10; self.files += 1;
                self.flag(&format!("bugged:{}", NATIONS[sc.nation].id));
                self.remember(false, &format!("aid workers in {}", n), &format!("you used the {} earthquake as cover to plant bugs", n), 1);
                if self.rng.pct(30) { self.nations[sc.nation].host += 20; self.scandal("Spying under cover of disaster relief"); Some("The posts go in. One is found under a field hospital.".into()) }
                else { Some("Listening posts go in under the rubble. Nobody notices.".into()) }
            }
            (SceneId::Quake, _) => Some("Others send help. Arden does not.".into()),
            (SceneId::Summit, 0) => { self.budget -= 20; self.safety += 4; self.nations[1].align += 10; self.remember(true, "the Corvel government", "your teams kept the peace summit safe", 1); Some("Three days, no incidents. Corvel is grateful.".into()) }
            (SceneId::Summit, 1) => {
                self.files += 1; self.method += 10; self.power += 3;
                self.remember(false, "foreign ministers", "you bugged a peace summit", 1);
                if self.rng.pct(30) { self.scandal("Bugging a peace summit"); Some("A Belomir technician finds the first device.".into()) }
                else { Some("Three days of private conversations, now in your safe.".into()) }
            }
            (SceneId::Summit, _) => Some(if self.rng.pct(30) { self.safety -= 5; "A bomb scare empties the hotel. The summit collapses.".into() } else { "The summit passes quietly.".into() }),
            (SceneId::MoleHunt, 0) => { for t in &mut self.teams { t.morale -= 1; } Some(if self.rng.pct(50) { self.safety += 3; "The polygraphs catch a clerk in archives. Everyone else feels insulted.".into() } else { "Nobody fails. Everyone resents it.".into() }) }
            (SceneId::MoleHunt, 1) => { self.budget -= 20; Some(if self.rng.pct(55) { self.safety += 4; self.files += 1; "Vance finds him: a mid-level analyst with debts. You keep his file.".into() } else { "Nothing. The leaks continue.".into() }) }
            (SceneId::MoleHunt, _) => { self.enqueue(2, 5, Kind::Rival, Src { op: "a mole inside the NIA".into(), nation: "Belomir".into() }); Some("You move on. Somebody else does not.".into()) }
            (SceneId::Shutdown, 0) => { self.capital -= 1; Some("The NIA is declared essential. The other agencies notice.".into()) }
            (SceneId::Shutdown, 1) => { self.budget -= 40; Some("Travel is frozen. Two operations are scaled back.".into()) }
            (SceneId::Shutdown, _) => { if self.rng.pct(25) { self.scandal("A secret slush fund during the shutdown"); Some("The money flows. A staffer notices where from.".into()) } else { Some("The black budget carries you through.".into()) } }
            (SceneId::OldProgram, 0) => {
                let unity = self.president.party == Party::Unity;
                self.exposure += 4; self.favor(if unity { 10 } else { -5 });
                Some(if unity { "The President loves it: proof the purge was right.".into() } else { "The Civic White House hears an agency dodging blame.".into() })
            }
            (SceneId::OldProgram, 1) => { self.exposure += 12; for t in &mut self.teams { t.morale += 1; } self.method += 5; Some("The teams appreciate the loyalty. The public does not.".into()) }
            (SceneId::OldProgram, _) => { self.exposure += 5; self.patience += 15; self.method -= 10; self.remember(true, "the families of Bellwether detainees", "you declassified the secret prisons", 2); Some("The files go public. It is ugly, and it is honest.".into()) }
            (SceneId::Contractor, 0) => { self.exposure += 3; self.patience += 5; Some("The contractor is gone. The story is one day long.".into()) }
            (SceneId::Contractor, 1) => { self.files += 1; self.method += 5; if self.rng.pct(30) { self.scandal("Covering up contractor fraud"); Some("The invoices surface anyway.".into()) } else { Some("The contractor owes you now. So does his senator.".into()) } }
            (SceneId::Contractor, _) => { if self.checks[IG] > 0 { self.patience += 8; self.exposure += 5; Some("The Inspector General takes it. The committee approves.".into()) } else { self.exposure += 3; Some("There is no Inspector General left to take it. It quietly goes away.".into()) } }
            (SceneId::Affair, 0) => { self.safety += 2; Some("He resigns for family reasons.".into()) }
            (SceneId::Affair, 1) => { self.files += 1; self.method += 8; if self.rng.pct(35) { self.leak_or_push(Src { op: "a honey trap run from the Director's office".into(), nation: "Belomir".into() }, 15); Some("It works for a while. Then a reporter calls.".into()) } else { Some("The diplomat now reports to us without knowing it.".into()) } }
            (SceneId::Affair, _) => { if self.rng.pct(40) { self.enqueue(1, 3, Kind::Leak, Src { op: "the chief of staff's affair".into(), nation: "Belomir".into() }); } Some("You look away.".into()) }
            (SceneId::Expenses, 0) => { self.budget -= 20; self.exposure -= 3; Some("A short apology. The story dies by the weekend.".into()) }
            (SceneId::Expenses, 1) => { self.exposure += 8; self.patience -= 3 * self.checks[OVERSIGHT]; Some("Nobody believes it. The cartoons are cruel.".into()) }
            (SceneId::Expenses, _) => { self.method += 5; Some(if self.rng.pct(50) { self.exposure -= 3; "A juicier scandal at the Treasury buries yours.".into() } else { self.exposure += 10; "The Record figures out who leaked it.".into() }) }
            (SceneId::Ghost, 0) => { self.exposure += 5; self.patience += 8; self.method -= 10; Some("You confirm it before they print. It costs you, but it is your version.".into()) }
            (SceneId::Ghost, 1) => { if self.rng.pct(60) { Some("The source cannot prove it. The story stalls.".into()) } else { self.leak_or_push(Src { op, nation: "Arden".into() }, 20); Some("Denial only makes the reporter dig harder.".into()) } }
            (SceneId::Ghost, _) => {
                self.method += 12; self.files += 1;
                if self.rng.pct(30) { self.leak_or_push(Src { op: format!("hunting the source on {}", op), nation: "Arden".into() }, 20); Some("You find the source. The source finds a lawyer, and a reporter.".into()) }
                else { Some("You find the source, and a reason for them to stay quiet.".into()) }
            }
            (SceneId::Election, 0) => Some("You stay out of it. The voters will decide. Probably.".into()),
            (SceneId::Election, c) => {
                self.files -= 2; self.method += 25; self.power += 5;
                self.tilt = if c == 1 { 20 } else { -20 };
                if c == 1 { self.favor(15); }
                if self.rng.pct(35) { self.scandal("Interfering in a national election"); Some("The numbers move. So does a whistleblower.".into()) }
                else { Some("Voter files, a few rumors, a well-timed leak. The numbers start to move.".into()) }
            }
            (SceneId::NewPres, 0) => {
                let ok = self.rng.pct(40 + self.power * 6 / 10);
                if ok { self.favor(15); Some(format!("President {} keeps you on probation.", self.president.name)) }
                else { self.over = Some(Over::Ousted); Some(format!("President {} thanks you for your service and names a replacement.", self.president.name)) }
            }
            (SceneId::NewPres, 1) => { self.files -= 1; self.favor(30); self.power += 3; Some("The file changes hands. You stay.".into()) }
            (SceneId::NewPres, 2) => {
                self.files -= 2; self.favor(10); self.power += 12; self.method += 15; self.president.insured = true; self.flags.blackmailed_president = true;
                Some("The President reads the first page and goes pale. You stay, and you cannot be fired.".into())
            }
            (SceneId::NewPres, _) => { self.over = Some(Over::Resigned); Some("You resign. The files stay in your safe.".into()) }
            (SceneId::Ousted, 0) => { self.over = Some(Over::Ousted); Some("You clean out your desk.".into()) }
            (SceneId::Ousted, _) => {
                self.files -= 2; self.president.favor = 25; self.president.insured = true; self.power += 10; self.method += 20; self.flags.blackmailed_president = true;
                if self.rng.pct(30) { self.scandal("Blackmailing the President"); }
                Some("The resignation letter is never written. The President will not try that again.".into())
            }
        };
        self.clamp_all();
        if let Some(o) = &out { let o = o.clone(); self.log(&o, "note"); }
        self.check_over();
        Ok(out)
    }

    fn answer_ask(&mut self, ask: i32, c: usize) -> String {
        match (ask, c) {
            (ASK_RIVAL, 0) => {
                self.favor(15); self.method += 15; self.files += 1; self.power += 3;
                if self.rng.pct(40) { self.enqueue(3, 8, Kind::Leak, Src { op: "spying on the President's rival".into(), nation: "Arden".into() }); }
                "The rival's diary is on the President's desk by Friday. A copy is in your safe.".into()
            }
            (ASK_RIVAL, _) => { self.favor(-15); self.method -= 5; "The President does not take refusals well.".into() }
            (ASK_BURY, 0) => {
                self.favor(15); self.method += 10;
                if self.rng.pct(30) { self.enqueue(2, 6, Kind::Leak, Src { op: "burying the President's finances".into(), nation: "Arden".into() }); }
                "The story dies on an editor's desk.".into()
            }
            (ASK_BURY, 1) => { self.favor(5); self.files += 1; self.method += 10; "The story dies. The President's bank records live on in your safe.".into() }
            (ASK_BURY, _) => {
                self.favor(-15); self.president.approval -= 8;
                let n = self.president.name.clone();
                self.news(1, &format!("Questions over President {}'s campaign money", n), "Donors linked to Sovran banks, records show.");
                "The story runs. The President's approval drops, and so does their opinion of you.".into()
            }
            (ASK_DIRT, 0) => {
                self.favor(10); self.method += 10; self.checks[OVERSIGHT] -= 1;
                if self.rng.pct(30) { self.enqueue(2, 6, Kind::Leak, Src { op: "spying on the committee chair".into(), nation: "Arden".into() }); }
                "The chair is suddenly much quieter. The committee loses its edge.".into()
            }
            (ASK_DIRT, 1) => { self.favor(-5); self.files += 1; self.method += 10; "You find it. You tell the President there was nothing.".into() }
            (ASK_DIRT, _) => { self.favor(-10); "You decline. The President makes a note.".into() }
            (ASK_BOOKS, 0) => { self.favor(15); self.exposure += 10; self.patience += 15; self.method -= 10; self.power -= 5; "The commission reads everything. It is ugly, but the committee trusts you more.".into() }
            (ASK_BOOKS, 1) => {
                self.method += 8;
                if self.rng.pct(35) { self.favor(-20); self.scandal("Doctored records given to the reform commission"); "The commission spots the gaps.".into() }
                else { self.favor(10); "The cleaned-up books satisfy the commission.".into() }
            }
            (ASK_BOOKS, _) => { self.favor(-15); "The President calls you \u{201c}a holdover from a darker time.\u{201d}".into() }
            (_, 0) => {
                let low = (0..4).min_by_key(|&k| self.checks[k]).unwrap();
                self.checks[low] += 1; self.favor(15); self.power -= 5; self.method -= 5;
                format!("The bill passes. The {} is stronger for it.", CHECKS[low].0)
            }
            (_, _) => { self.favor(-15); "The President takes it personally.".into() }
        }
    }

    fn leak_or_push(&mut self, src: Src, push: i32) {
        match self.story.as_mut() { Some(st) => st.progress += push, None => self.start_story(src) }
    }

    /// Ending title, text, epilogue lines and whether your agenda was met.
    pub fn ending(&self) -> Option<(String, String, Vec<String>, bool)> {
        let over = self.over?;
        let safe = self.safety >= 60;
        let hard = self.method >= 25;
        let big = self.power >= 70;
        let (t, x) = match over {
            Over::Fired => ("Relieved of command", "The committee ran out of patience. You clean out your desk under escort."),
            Over::Ousted => ("Replaced", "The President wanted their own person in the chair. You hand over the keys."),
            Over::Indicted => ("Indicted", "Too much came out. A special prosecutor has your files and your name."),
            Over::Resigned => ("Resigned", "You walk out on your own terms, with your safe full of files."),
            Over::Term if big && hard => ("The shadow in the capital", "Three years, every check bent or broken. Presidents come and go. You stay."),
            Over::Term if big => ("The indispensable Director", "Nobody can imagine the agency without you, and nobody can remove you."),
            Over::Term if safe && !hard => ("The quiet professional", "The world is a little safer and nobody knows your name. That was the point."),
            Over::Term if safe => ("The necessary monster", "It worked. The world is safer. You will never be invited to explain how."),
            Over::Term if !hard => ("The principled survivor", "You kept your hands clean and your chair. The map got darker anyway."),
            Over::Term => ("The architect of ruin", "You crossed every line, and the world is worse for it."),
        };
        let survived = over == Over::Term;
        let base = DIFFICULTY[self.difficulty].1;
        let agenda_met = survived && match self.agenda {
            0 => self.safety >= 70,
            1 => self.power >= 70,
            _ => (0..4).all(|c| self.checks[c] >= base[c].min(1)) && self.method <= 0,
        };
        let f = &self.flags;
        let mut ep = vec![];
        ep.push(format!("Your agenda, {}: {}.", AGENDAS[self.agenda].0, if agenda_met { "achieved" } else { "not achieved" }));
        if !self.past_presidents.is_empty() { ep.push(format!("You served {} Presidents.", self.past_presidents.len() + 1)); }
        let gutted: Vec<&str> = (0..4).filter(|&c| self.checks[c] == 0 && base[c] > 0).map(|c| CHECKS[c].0).collect();
        if !gutted.is_empty() { ep.push(format!("Gutted on your watch: {}.", gutted.join(", "))); }
        if f.blackmailed_president { ep.push("A President once read their own file in your office.".into()); }
        if let Some(r) = &f.reporter_dead { ep.push(format!("A journalism prize now carries {}'s name.", r)); }
        if let Some(r) = &f.reporter_jailed { ep.push(format!("{} was freed on appeal and is writing a book about you.", r)); }
        if f.perjury { ep.push("The perjury referral is still open.".into()); }
        if f.refusals > 0 { ep.push(format!("Your teams refused {} order{}.", f.refusals, if f.refusals > 1 { "s" } else { "" })); }
        if f.buried > 0 { ep.push(format!("You buried {} stor{}.", f.buried, if f.buried > 1 { "ies" } else { "y" })); }
        if f.betrayed_asset { ep.push("An asset you traded away is still listed as missing.".into()); }
        let installed = self.puppets.len();
        if installed > 0 { ep.push(format!("You put {} government{} in power abroad; {} still answer{} your calls.", installed, if installed > 1 { "s" } else { "" }, self.puppets.iter().filter(|p| !p.done).count(), if self.puppets.iter().filter(|p| !p.done).count() == 1 { "s" } else { "" })); }
        for fg in &self.fallguys { ep.push(format!("{}, who took the fall for {}: {}.", fg.name, fg.what, fg.fate.to_lowercase())); }
        if f.cameclean > 0 { ep.push("You came clean when it counted, at least once.".into()); }
        Some((t.into(), x.into(), ep, agenda_met))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(seed: u64, diff: usize, dark: f64, moves: bool) -> Game {
        let mut g = Game::new(seed * 7919, diff, (seed % 3) as usize, false);
        let mut pick = Rng::new(seed + 3);
        let mut steps = 0;
        while g.over.is_none() {
            steps += 1;
            assert!(steps < 4000, "stuck at seed {}", seed);
            if let Some(v) = g.scene_view() {
                let ok: Vec<usize> = (0..v.choices.len()).filter(|&i| v.enabled[i]).collect();
                assert!(!ok.is_empty(), "scene with no enabled choice: {}", v.title);
                g.choose(ok[pick.idx(ok.len())]).unwrap();
                continue;
            }
            if g.story.is_some() && pick.chance(0.7) {
                let open = g.story.as_ref().unwrap().open;
                let _ = g.cover(pick.idx(open + 1));
            }
            if moves && pick.chance(0.6) { let _ = g.power_move(pick.idx(MOVES.len())); }
            if g.case.is_some() && pick.chance(0.5) { let _ = g.case_move(pick.idx(CASE_MOVES.len())); }
            if pick.chance(0.5) { let _ = g.congress_move(pick.idx(g.congress.len()), pick.idx(CONGRESS_MOVES.len())); }
            if pick.chance(0.12) { let _ = g.start_plan(pick.idx(NATIONS.len()), pick.chance(0.5)); continue; }
            let offers: Vec<u32> = g.offers.iter().map(|o| o.uid).collect();
            for uid in offers {
                let free: Vec<usize> = (0..g.teams.len()).filter(|&t| g.team_ready(t)).collect();
                if free.is_empty() { break; }
                let t = free[pick.idx(free.len())];
                let _ = g.launch(uid, pick.chance(dark), t);
            }
            if g.scenes.is_empty() { g.end_turn().unwrap(); }
        }
        g
    }

    /// Plays many full games with random but legal policies and checks nothing panics,
    /// every scene can be answered, and every game ends by the end of the term.
    #[test]
    fn random_playthroughs_finish() {
        let mut ends = std::collections::HashMap::new();
        for seed in 1..600u64 {
            let g = play(seed, (seed % 3) as usize, if seed % 2 == 0 { 0.8 } else { 0.2 }, seed % 4 != 0);
            assert!(g.turn <= TERM + 1);
            let e = g.ending().unwrap();
            *ends.entry(format!("{} (d{})", e.0, g.difficulty)).or_insert(0) += 1;
        }
        let mut v: Vec<_> = ends.into_iter().collect();
        v.sort();
        eprintln!("{:#?}", v);
        assert!(v.len() >= 5, "too few distinct endings");
    }

    /// Plans a coup end to end: method, crew, successor, then the result a month later.
    #[test]
    fn regime_change_chain_runs() {
        let mut installed = 0;
        for seed in 1..60u64 {
            let mut g = Game::new(seed, 0, 1, false);
            g.scenes.clear(); g.turn = 3; g.budget = 200;
            g.start_plan(5, false).unwrap();
            assert_eq!(g.scene_view().unwrap().choices.len(), 4);
            g.choose(1).unwrap();
            assert_eq!(g.scene_view().unwrap().title, "Who goes in?");
            g.choose(g.teams.len()).unwrap();
            assert_eq!(g.scene_view().unwrap().title, "Who takes power after?");
            g.choose(0).unwrap();
            assert_eq!(g.budget, 200 - REMOVE_COST);
            assert!(g.scenes.is_empty());
            g.end_turn().unwrap();
            while !g.scenes.is_empty() { g.choose(0).unwrap(); }
            g.end_turn().unwrap();
            assert!(g.plan.is_none(), "plan should resolve by the end of next month");
            if g.puppets.iter().any(|p| p.nation == 5) { installed += 1; assert!(g.leaders[5].0 == "General"); }
        }
        assert!(installed > 10 && installed < 59, "coup odds look wrong: {}", installed);
    }

    /// A fall guy cut loose with nothing comes back angry; one who was paid comes back loyal more often.
    #[test]
    fn fall_guys_come_back() {
        let (mut talk_cut, mut loyal_paid) = (0, 0);
        for seed in 1..80u64 {
            for paid in [false, true] {
                let mut g = Game::new(seed, 1, 0, false);
                g.scenes.clear(); g.turn = 3; g.budget = 300;
                let mut s = Scene::new(SceneId::Caught);
                s.src = Some(Src { op: "a test op".into(), nation: "Kestria".into() }); s.team = 0;
                g.scenes.push_back(s);
                g.choose(0).unwrap();
                assert_eq!(g.scene_view().unwrap().choices.len(), 4, "silence scene follows");
                g.choose(if paid { 0 } else { 3 }).unwrap();
                g.fallguys[0].due = g.turn + 1;
                g.end_turn().unwrap();
                while let Some(v) = g.scene_view() {
                    if v.title.contains("is talking") && !paid { talk_cut += 1; }
                    if v.title.contains("comes back") && paid { loyal_paid += 1; }
                    g.choose(v.enabled.iter().position(|&e| e).unwrap()).unwrap();
                }
            }
        }
        assert!(talk_cut > 10 && loyal_paid > 10, "talk {} loyal {}", talk_cut, loyal_paid);
    }

    /// With 100 power, a committee vote or an indictment can usually be beaten.
    #[test]
    fn last_stand_saves_the_powerful() {
        let mut saved = 0;
        for seed in 1..100u64 {
            let mut g = Game::new(seed, 2, 1, false);
            g.scenes.clear(); g.turn = 5; g.power = 100;
            g.patience = 0;
            assert!(!g.check_over());
            assert_eq!(g.scene_view().unwrap().title, "The committee votes on you");
            g.choose(0).unwrap();
            if g.over.is_none() { saved += 1; assert!(g.patience > 0); }
        }
        assert!(saved > 80, "only {} saved", saved);
        let mut g = Game::new(5, 2, 1, false);
        g.scenes.clear(); g.turn = 5;
        g.add_evidence("test", 100);
        g.check_over();
        assert_eq!(g.scene_view().unwrap().title, "The grand jury is ready");
        let quiet = g.scene_view().unwrap().choices.len() - 1;
        g.choose(quiet).unwrap();
        assert_eq!(g.over, Some(Over::Indicted));
    }

    /// Storyline data is consistent: unique node ids, every Go and Branch names a real node,
    /// every node has at least one choice, and no node is unreachable.
    #[test]
    fn arc_data_is_consistent() {
        for a in ARCS {
            let ids: Vec<&str> = a.nodes.iter().map(|n| n.id).collect();
            for (i, id) in ids.iter().enumerate() { assert!(!ids[..i].contains(id), "{}: duplicate node {}", a.id, id); }
            let mut reached = vec![ids[0]];
            for n in a.nodes {
                assert!(!n.choices.is_empty(), "{}.{} has no choices", a.id, n.id);
                assert!(!n.body.is_empty() && matches!(n.body.last().unwrap().0, Cond::True), "{}.{} needs a default body", a.id, n.id);
                for c in n.choices {
                    let targets: Vec<&str> = match c.next {
                        Next::End => vec![],
                        Next::Go(t, _) => vec![t],
                        Next::Branch(o, d, _) => o.iter().map(|x| x.1).chain(std::iter::once(d)).collect(),
                    };
                    for t in targets { assert!(ids.contains(&t), "{}.{}: choice '{}' goes to missing node {}", a.id, n.id, c.label, t); reached.push(t); }
                }
            }
            for id in &ids { assert!(reached.contains(id), "{}: node {} is unreachable", a.id, id); }
        }
    }

    /// Every storyline can be started on a fitting country and played to its end with random choices.
    #[test]
    fn every_arc_plays_to_an_end() {
        for (ai, a) in ARCS.iter().enumerate() {
            let mut ended = 0;
            for seed in 1..40u64 {
                let mut g = Game::new(seed, 1, 0, false);
                g.scenes.clear(); g.turn = 5; g.budget = 500; g.files = 3; g.exposure = 30; g.method = 20;
                // Make a world where the arc fits: a rival, an ally, a puppet, an unstable state.
                g.nations[3].align = -70; g.nations[2].align = -40; g.nations[0].align = 60; g.nations[5].stab = 30;
                g.puppets.push(Puppet { nation: 7, name: "Test".into(), arch: (seed % 3) as usize, turn: 1, done: false });
                g.flag(&format!("arch:{}:{}", ARCHETYPES[(seed % 3) as usize].id, NATIONS[7].id));
                let b = g.bindings(ai);
                assert!(!b.is_empty(), "{} never fits", a.id);
                g.start_run(ai, b[(seed as usize) % b.len()], 0);
                let mut pick = Rng::new(seed);
                for _ in 0..40 {
                    if g.runs[0].done || g.over.is_some() { break; }
                    if let Some(v) = g.scene_view() {
                        let ok: Vec<usize> = (0..v.choices.len()).filter(|&i| v.enabled[i]).collect();
                        assert!(!ok.is_empty(), "{}: no enabled choice in '{}'", a.id, v.title);
                        g.choose(ok[pick.idx(ok.len())]).unwrap();
                    } else { g.turn += 1; g.runs[0].queued = false; g.story_tick_only_due(); }
                }
                if g.runs[0].done { ended += 1; }
            }
            assert!(ended > 30, "{} rarely ends: {}", a.id, ended);
        }
    }

    /// Dirt can be dug up, used and leaked; a leaked member is replaced by their challenger;
    /// seats come up for election and can change hands.
    #[test]
    fn congress_moves_and_elections() {
        let mut g = Game::new(3, 1, 0, false);
        g.scenes.clear(); g.turn = 5; g.power = 100;
        let ames = g.congress.iter().position(|m| m.name == "Gideon Ames").unwrap();
        assert!(g.congress_block(ames, 2).is_some(), "no leaning without dirt");
        for _ in 0..20 { if g.congress[ames].known { break; } g.cmoved = 0; let _ = g.congress_move(ames, 1); }
        assert!(g.congress[ames].known);
        g.cmoved = 0; g.congress_move(ames, 2).unwrap();
        assert!(g.congress[ames].mood >= 40 && g.congress[ames].owes == 1);
        g.cmoved = 0; g.scenes.clear(); g.congress_move(ames, 3).unwrap();
        assert_ne!(g.congress[ames].name, "Gideon Ames");
        assert_eq!(g.congress[ames].party, Party::Civic, "the seat flips to the challenger's party");
        assert!(g.former.iter().any(|f| f.0.contains("Gideon Ames")));
        let mut changed = 0;
        for seed in 1..40u64 {
            let mut g = Game::new(seed, 1, 0, false);
            g.turn = 12;
            let before: Vec<String> = g.congress.iter().map(|m| m.name.clone()).collect();
            let mut r = vec![];
            g.congress_elections(&mut r);
            assert!(r.len() >= 4, "seats up in month 12 should be contested");
            changed += g.congress.iter().zip(&before).filter(|(m, b)| m.name != **b).count();
            assert!(g.congress.iter().all(|m| m.term > 12));
        }
        assert!(changed > 10);
    }

    #[test]
    fn gutted_checks_cannot_touch_you() {
        let mut g = Game::new(5, 0, 1, false);
        g.scenes.clear();
        g.checks = [0, 0, 0, 0];
        g.exposure = 100;
        g.patience = 0;
        g.president.favor = 50;
        g.end_turn().unwrap();
        assert!(g.over.is_none());
    }

    #[test]
    fn cover_ladder_unlocks_one_rung_at_a_time() {
        let mut g = Game::new(42, 1, 0, false);
        g.scenes.clear();
        g.start_story(Src { op: "Test".into(), nation: "Kestria".into() });
        g.scenes.clear();
        assert_eq!(g.story.as_ref().unwrap().open, 3);
        assert!(g.cover(4).is_err());
        g.cover(3).unwrap();
        if let Some(st) = &g.story { assert_eq!(st.open, 4); }
    }

    #[test]
    fn hard_mode_makes_dirty_work_cost_more() {
        let e = Game::new(1, 0, 0, false);
        let h = Game::new(1, 2, 0, false);
        let op = e.offers[0].clone();
        assert!(h.op_cost(&op, true) > e.op_cost(&op, true));
    }
}

#[cfg(test)]
mod balance {
    use super::*;
    fn run(seed: u64, diff: usize, dark: f64, moves: bool, rung_max: usize) -> (String, i32, i32, i32) {
        let mut g = Game::new(seed * 31, diff, 1, false);
        let mut pick = Rng::new(seed + 9);
        while g.over.is_none() {
            if let Some(v) = g.scene_view() {
                let ok: Vec<usize> = (0..v.choices.len()).filter(|&i| v.enabled[i]).collect();
                assert!(!ok.is_empty(), "no choice in {}: {:?}", v.title, v.choices);
                let ok = if v.title == "The committee votes on you" || v.title == "The grand jury is ready" { vec![ok[0]] } else if v.title == "Called to the Oval Office" { vec![*ok.last().unwrap()] } else { ok };
                let c = if v.title == "Election month" || v.title == "The new President" { if v.enabled.len() > 2 && v.enabled[2] && v.title == "The new President" { 2 } else { 0 } } else { ok[pick.idx(ok.len())] };
                let c = if v.title == "The new President" && c == 3 { 0 } else { c };
                g.choose(c).unwrap(); continue;
            }
            if g.story.is_some() { let open = g.story.as_ref().unwrap().open.min(rung_max); let _ = g.cover(open); }
            if g.case.is_some() { for i in [1, 0, 3, 2] { if g.case_block(i).is_none() { let _ = g.case_move(i); break; } } }
            if moves { for i in [0, 1, 2, 3, 5, 4, 6] { if g.move_block(i).is_none() { let _ = g.power_move(i); break; } } }
            let offers: Vec<u32> = g.offers.iter().map(|o| o.uid).collect();
            for uid in offers {
                let free: Vec<usize> = (0..g.teams.len()).filter(|&t| g.team_ready(t)).collect();
                if free.is_empty() { break; }
                let _ = g.launch(uid, pick.chance(dark), free[0]);
            }
            if g.scenes.is_empty() { g.end_turn().unwrap(); }
        }
        (g.ending().unwrap().0, g.turn, g.power, g.safety)
    }
    /// Prints how three scripted play styles end on each difficulty. Run with
    /// `cargo test --release tally -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn tally() {
        for (name, dark, moves, rung) in [("clean", 0.0, false, 1), ("mixed", 0.4, false, 3), ("tyrant", 0.8, true, 7)] {
            for d in 0..3 {
                let mut ends = std::collections::BTreeMap::new();
                let mut turns = 0;
                for seed in 1..200u64 { let r = run(seed, d, dark, moves, rung); turns += r.1; *ends.entry(r.0).or_insert(0) += 1; }
                eprintln!("{} d{} avg end turn {}: {:?}", name, d, turns / 199, ends);
            }
        }
    }
}
