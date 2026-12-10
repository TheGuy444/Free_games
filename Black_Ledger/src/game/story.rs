//! The storyline engine: multi-month arcs written as data.
//!
//! An [`Arc`] is a small graph of [`Node`]s. Each node is a scene with text and choices. Text,
//! choices and routing are all gated on [`Cond`]itions over the game state: relations with a
//! country, the President's party, your stats, and flags left behind by earlier decisions anywhere
//! in the game. Choices apply [`Fx`] effects and say what comes [`Next`]: another node now or in a
//! few months, a conditional branch, or the end of the arc.
//!
//! Content lives in `arcs.rs`. Adding a storyline means adding data there, not code here.
//!
//! Text placeholders: `{n}` and `{m}` are the arc's two countries, `{leader}` and `{mleader}`
//! their heads of state, `{pres}` the President, `{deputy}` your deputy.
//! Flag names may use `{n}` and `{m}` (replaced by country ids, so flags are per country), and a
//! leading `.` makes a flag local to one run of an arc.

use super::*;
pub use super::arcs::ARCS;

/// Which of an arc's bound subjects a condition or effect is about: two countries (N, M) and
/// two members of Congress (C, D).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Slot { N, M, C, D }

/// Arden's relationship with a country.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Rel { Ally, Friendly, Neutral, Rival, AtWar }

/// Numbers a condition can test or an effect can change.
#[allow(dead_code)] // The full vocabulary, for content writers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stat { Budget, Power, Files, Capital, Exposure, Favor, Approval, Patience, Method, Safety, Turn }

/// A test on the game state, evaluated with an arc's bound countries.
#[allow(dead_code)] // The full vocabulary, for content writers.
#[derive(Clone, Copy, Debug)]
pub enum Cond {
    True,
    All(&'static [Cond]),
    Any(&'static [Cond]),
    Not(&'static Cond),
    /// A story flag is set (see the module docs for `{n}` and local flags).
    Has(&'static str),
    Is(Slot, Rel),
    AtLeast(Stat, i32),
    Below(Stat, i32),
    Pres(Party),
    /// You installed the current government there.
    Puppet(Slot),
    /// A check and balance has been gutted to zero.
    Gutted(usize),
    /// The country's stability is below a value.
    Unstable(Slot, i32),
    // Members of Congress (slots C and D).
    /// Their mood toward you is at least this.
    Warm(Slot, i32),
    /// Their mood toward you is below this.
    Cold(Slot, i32),
    MParty(Slot, Party),
    /// Same party as the President.
    PresParty(Slot),
    /// You hold dirt on them.
    Dirt(Slot),
    /// They have a secret (known or not).
    Hiding(Slot),
    Donor(Slot, &'static str),
    Chair(Slot),
    Committee(Slot),
    /// Their seat is up within this many months.
    UpSoon(Slot, i32),
    Owes(Slot),
    Senate(Slot),
    /// A case against you is open.
    CaseOpen,
}

/// Something a choice or a node does.
#[allow(dead_code)] // The full vocabulary, for content writers.
#[derive(Clone, Copy, Debug)]
pub enum Fx {
    Add(Stat, i32),
    Set(&'static str),
    Unset(&'static str),
    Align(Slot, i32),
    Stab(Slot, i32),
    Threat(Slot, i32),
    /// Start or end open conflict between Arden and the country.
    War(Slot, bool),
    /// A deed people remember: good or bad, who, what, weight.
    Deed(bool, &'static str, &'static str, i32),
    News(usize, &'static str, &'static str),
    /// A headline one to `delay` months later.
    Later(usize, &'static str, &'static str, i32),
    Evidence(&'static str, i32),
    Scandal(&'static str),
    Leak(&'static str),
    /// A random outcome: base percent plus modifiers whose conditions hold, then the effects on
    /// success or failure.
    Roll(i32, &'static [(Cond, i32)], &'static [Fx], &'static [Fx]),
    /// Add a sentence to the outcome the player reads.
    Say(&'static str),
    /// Start another arc about the same countries.
    Start(&'static str),
    /// Open the grand operation planner against the country (false: remove its leader, true: rig a vote).
    Plan(Slot, bool),
    /// The government you installed there turns on you.
    LosePuppet(Slot),
    Morale(i32),
    // Members of Congress.
    /// Change their mood toward you.
    Sway(Slot, i32),
    /// You learn their secret.
    Expose(Slot),
    /// They leave Congress (the text completes "{title} ..."), and their challenger takes the seat.
    Oust(Slot, &'static str),
    Owe(Slot, i32),
    /// Back the challenger for their seat.
    Back(Slot),
    /// Take evidence out of the case against you.
    Cool(i32),
    /// Make them chair of the Oversight Committee.
    Crown(Slot),
}

/// Where the story goes after a choice.
#[derive(Clone, Copy, Debug)]
pub enum Next {
    End,
    /// Go to a node after this many months (0: right away).
    Go(&'static str, i32),
    /// The first matching condition picks the node, otherwise the default; then the delay.
    Branch(&'static [(Cond, &'static str)], &'static str, i32),
}

#[derive(Clone, Copy, Debug)]
pub struct Choice {
    pub label: &'static str,
    /// Shown only when this holds.
    pub show: Cond,
    /// Shown but disabled unless this holds.
    pub need: Cond,
    pub fx: &'static [Fx],
    pub next: Next,
    pub out: &'static str,
}
pub const CHOICE: Choice = Choice { label: "", show: Cond::True, need: Cond::True, fx: &[], next: Next::End, out: "" };

pub struct Node {
    pub id: &'static str,
    pub title: &'static str,
    pub speaker: &'static str,
    pub role: &'static str,
    /// Applied once, when the node is reached (before its text is shown).
    pub enter: &'static [Fx],
    /// The first variant whose condition holds is the body.
    pub body: &'static [(Cond, &'static str)],
    pub choices: &'static [Choice],
}

pub struct Arc {
    pub id: &'static str,
    pub title: &'static str,
    /// Whether the game may start it on its own. Others are started by effects or code.
    pub auto: bool,
    /// May the arc start when this holds (checked with the countries bound).
    pub start: Cond,
    /// Which countries can be `{n}`, if the arc is about a country.
    pub n: Option<Cond>,
    /// Which countries can be `{m}` (never the same as `{n}`), if the arc needs one.
    pub m: Option<Cond>,
    /// Which member of Congress can be `{c}`, if the arc is about one.
    pub c: Option<Cond>,
    /// A second member, `{d}` (never the same as `{c}`).
    pub d: Option<Cond>,
    /// Months between starting and the first scene.
    pub delay: i32,
    pub nodes: &'static [Node],
}

/// One running (or finished) instance of an arc.
#[derive(Clone)]
pub struct Run {
    pub id: u32, pub arc: usize, pub node: usize, pub due: i32, pub n: usize, pub m: usize, pub c: usize, pub d: usize,
    pub queued: bool, pub done: bool, pub history: Vec<(i32, String)>, pub started: i32,
}

const NONE: usize = usize::MAX;

impl Game {
    fn slot(&self, r: &Run, s: Slot) -> usize { match s { Slot::N => r.n, Slot::M => r.m, Slot::C => r.c, Slot::D => r.d } }

    fn member(&self, r: &Run, s: Slot) -> Option<&super::congress::Member> { let i = self.slot(r, s); if i == NONE { None } else { self.congress.get(i) } }

    pub fn rel(&self, n: usize) -> Rel {
        let x = &self.nations[n];
        if x.war { Rel::AtWar } else if x.align >= 40 { Rel::Ally } else if x.align >= 15 { Rel::Friendly } else if x.align > -15 { Rel::Neutral } else { Rel::Rival }
    }

    pub fn stat(&self, s: Stat) -> i32 {
        match s {
            Stat::Budget => self.budget, Stat::Power => self.power, Stat::Files => self.files, Stat::Capital => self.capital,
            Stat::Exposure => self.exposure, Stat::Favor => self.president.favor, Stat::Approval => self.president.approval,
            Stat::Patience => self.patience, Stat::Method => self.method, Stat::Safety => self.safety, Stat::Turn => self.turn,
        }
    }

    fn add_stat(&mut self, s: Stat, d: i32) {
        match s {
            Stat::Budget => self.budget += d, Stat::Power => self.power += d, Stat::Files => self.files += d, Stat::Capital => self.capital += d,
            Stat::Exposure => self.exposure += d, Stat::Favor => self.favor(d), Stat::Approval => self.president.approval += d,
            Stat::Patience => self.patience += d, Stat::Method => self.method += d, Stat::Safety => self.safety += d, Stat::Turn => {}
        }
    }

    /// Story flags: set by arcs, and by the rest of the game (see `flag`).
    pub fn flag(&mut self, name: &str) {
        if !self.story_flags.iter().any(|f| f == name) { self.story_flags.push(name.to_string()); }
    }

    pub fn has_flag(&self, name: &str) -> bool {
        match name {
            "hardliner" => self.flags.hardliner,
            "betrayed_asset" => self.flags.betrayed_asset,
            "blackmailed_president" => self.flags.blackmailed_president,
            "perjury" => self.flags.perjury,
            "reporter_dead" => self.flags.reporter_dead.is_some(),
            _ => self.story_flags.iter().any(|f| f == name),
        }
    }

    fn flag_key(&self, r: &Run, name: &str) -> String {
        let mut k = name.to_string();
        if r.n != NONE { k = k.replace("{n}", NATIONS[r.n].id); }
        if r.m != NONE { k = k.replace("{m}", NATIONS[r.m].id); }
        if r.c != NONE { k = k.replace("{c}", &self.congress[r.c].id); }
        if r.d != NONE { k = k.replace("{d}", &self.congress[r.d].id); }
        if k.starts_with('.') { k = format!("#{}{}", r.id, k); }
        k
    }

    pub fn cond(&self, c: &Cond, r: &Run) -> bool {
        match *c {
            Cond::True => true,
            Cond::All(v) => v.iter().all(|x| self.cond(x, r)),
            Cond::Any(v) => v.iter().any(|x| self.cond(x, r)),
            Cond::Not(x) => !self.cond(x, r),
            Cond::Has(f) => self.has_flag(&self.flag_key(r, f)),
            Cond::Is(s, rel) => { let n = self.slot(r, s); n != NONE && self.rel(n) == rel }
            Cond::AtLeast(s, v) => self.stat(s) >= v,
            Cond::Below(s, v) => self.stat(s) < v,
            Cond::Pres(p) => self.president.party == p,
            Cond::Puppet(s) => { let n = self.slot(r, s); n != NONE && self.puppets.iter().any(|p| p.nation == n && !p.done) }
            Cond::Gutted(k) => self.checks[k] == 0,
            Cond::Unstable(s, v) => { let n = self.slot(r, s); n != NONE && self.nations[n].stab < v }
            Cond::Warm(s, v) => self.member(r, s).map_or(false, |m| m.mood >= v),
            Cond::Cold(s, v) => self.member(r, s).map_or(false, |m| m.mood < v),
            Cond::MParty(s, p) => self.member(r, s).map_or(false, |m| m.party == p),
            Cond::PresParty(s) => self.member(r, s).map_or(false, |m| m.party == self.president.party),
            Cond::Dirt(s) => self.member(r, s).map_or(false, |m| m.known && m.secret.is_some()),
            Cond::Hiding(s) => self.member(r, s).map_or(false, |m| m.secret.is_some()),
            Cond::Donor(s, d) => self.member(r, s).map_or(false, |m| m.donor == d),
            Cond::Chair(s) => self.member(r, s).map_or(false, |m| m.chair),
            Cond::Committee(s) => self.member(r, s).map_or(false, |m| m.committee),
            Cond::UpSoon(s, v) => self.member(r, s).map_or(false, |m| m.term <= TERM && m.term - self.turn <= v && m.term > self.turn),
            Cond::Owes(s) => self.member(r, s).map_or(false, |m| m.owes > 0),
            Cond::Senate(s) => self.member(r, s).map_or(false, |m| m.senate),
            Cond::CaseOpen => self.case.is_some(),
        }
    }

    /// Fills in placeholders for a run.
    pub fn fill(&self, t: &str, r: &Run) -> String {
        let mut s = t.replace("{presname}", &self.president.name).replace("{pres}", &format!("President {}", self.president.name)).replace("{deputy}", self.deputy());
        if r.n != NONE { s = s.replace("{leader}", &self.leader_line(r.n)).replace("{n}", self.nation_name(r.n)); }
        if r.m != NONE { s = s.replace("{mleader}", &self.leader_line(r.m)).replace("{m}", self.nation_name(r.m)); }
        for (slot, p) in [(r.c, "c"), (r.d, "d")] {
            if slot == NONE { continue; }
            let m = &self.congress[slot];
            s = s.replace(&format!("{{{}name}}", p), &m.name).replace(&format!("{{{}state}}", p), &m.state).replace(&format!("{{{}donor}}", p), &m.donor)
                .replace(&format!("{{{}role}}", p), &m.role).replace(&format!("{{{}secret}}", p), m.secret.as_deref().unwrap_or("nothing"))
                .replace(&format!("{{{}challenger}}", p), &m.challenger).replace(&format!("{{{}party}}", p), m.party.name())
                .replace(&format!("{{{}}}", p), &m.title());
        }
        s = s.replace("{chair}", &self.chair_name());
        s
    }

    /// Applies effects; returns sentences to add to the outcome.
    fn apply(&mut self, fx: &[Fx], ri: usize, say: &mut Vec<String>) {
        for f in fx {
            let r = self.runs[ri].clone();
            match *f {
                Fx::Add(s, d) => self.add_stat(s, d),
                Fx::Set(n) => { let k = self.flag_key(&r, n); self.flag(&k); }
                Fx::Unset(n) => { let k = self.flag_key(&r, n); self.story_flags.retain(|x| *x != k); }
                Fx::Align(s, d) => { let n = self.slot(&r, s); if n != NONE { self.nations[n].align += d; } }
                Fx::Stab(s, d) => { let n = self.slot(&r, s); if n != NONE { self.nations[n].stab += d; } }
                Fx::Threat(s, d) => { let n = self.slot(&r, s); if n != NONE { self.nations[n].threat = (self.nations[n].threat + d).clamp(0, 3); } }
                Fx::War(s, on) => {
                    let n = self.slot(&r, s);
                    if n != NONE && self.nations[n].war != on {
                        self.nations[n].war = on;
                        let name = self.nation_name(n);
                        if on { self.news(0, &format!("Arden and {} at war", name), "The first strikes were reported before dawn."); self.flag(&format!("war:{}", NATIONS[n].id)); }
                        else { self.news(0, &format!("Ceasefire between Arden and {}", name), "Both governments claim victory."); }
                    }
                }
                Fx::Deed(good, who, what, w) => { let (who, what) = (self.fill(who, &r), self.fill(what, &r)); self.remember(good, &who, &what, w); }
                Fx::News(o, h, b) => { let (h, b) = (self.fill(h, &r), self.fill(b, &r)); self.news(o, &h, &b); }
                Fx::Later(o, h, b, d) => { let (h, b) = (self.fill(h, &r), self.fill(b, &r)); self.later_news(1, d.max(1), o, &h, &b, 0); }
                Fx::Evidence(t, p) => { let t = self.fill(t, &r); self.add_evidence(&t, p); }
                Fx::Scandal(t) => { let t = self.fill(t, &r); self.scandal(&t); }
                Fx::Leak(t) => { let t = self.fill(t, &r); let nat = if r.n != NONE { self.nation_name(r.n).to_string() } else { "Arden".into() }; self.leak_or_push(Src { op: t, nation: nat }, 20); }
                Fx::Roll(base, mods, win, lose) => {
                    let p = base + mods.iter().filter(|m| self.cond(&m.0, &r)).map(|m| m.1).sum::<i32>();
                    let next = if self.rng.pct(p.clamp(3, 97)) { win } else { lose };
                    self.apply(next, ri, say);
                }
                Fx::Say(t) => say.push(self.fill(t, &r)),
                Fx::Start(id) => { if let Some(a) = ARCS.iter().position(|a| a.id == id) { self.start_run(a, [r.n, r.m, r.c, r.d], 1); } }
                Fx::Plan(s, rig) => { let n = self.slot(&r, s); if n != NONE { let _ = self.open_plan(n, rig, false); } }
                Fx::LosePuppet(s) => {
                    let n = self.slot(&r, s);
                    if n != NONE {
                        for p in self.puppets.iter_mut().filter(|p| p.nation == n) { p.done = true; }
                        self.nations[n].align -= 40; self.safety -= 3;
                        let lead = self.leader_line(n);
                        self.news(0, &format!("{} turns on Arden", lead), "Arden's ambassador has been summoned.");
                    }
                }
                Fx::Morale(d) => for t in &mut self.teams { t.morale += d; },
                Fx::Sway(s, d) => { let i = self.slot(&r, s); if i != NONE { self.congress[i].mood = (self.congress[i].mood + d).clamp(-100, 100); } }
                Fx::Expose(s) => { let i = self.slot(&r, s); if i != NONE { self.congress[i].known = true; } }
                Fx::Oust(s, why) => { let i = self.slot(&r, s); if i != NONE { let w = self.fill(why, &r); self.oust(i, &w); } }
                Fx::Owe(s, d) => { let i = self.slot(&r, s); if i != NONE { self.congress[i].owes = (self.congress[i].owes + d).max(0); } }
                Fx::Back(s) => { let i = self.slot(&r, s); if i != NONE { self.congress[i].backed = true; } }
                Fx::Cool(d) => { if let Some(c) = self.case.as_mut() { c.evidence = (c.evidence - d).max(0); } }
                Fx::Crown(s) => {
                    let i = self.slot(&r, s);
                    if i != NONE {
                        for m in &mut self.congress { if m.chair { m.chair = false; m.role = "Oversight Committee".into(); } }
                        let m = &mut self.congress[i];
                        m.chair = true; m.committee = true; m.role = "Chair, Oversight Committee".into();
                    }
                }
            }
        }
    }

    /// Starts an arc about these countries. `wait` months until its first scene.
    pub fn start_run(&mut self, arc: usize, b: [usize; 4], wait: i32) {
        if self.runs.iter().any(|r| r.arc == arc && !r.done && r.n == b[0] && r.c == b[2]) { return; }
        let id = self.uid; self.uid += 1;
        let turn = self.turn;
        self.runs.push(Run { id, arc, node: 0, due: turn + wait, n: b[0], m: b[1], c: b[2], d: b[3], queued: false, done: false, history: vec![], started: turn });
    }

    /// Code hook: start an arc by id about country `n`.
    pub fn start_arc(&mut self, id: &str, n: usize, wait: i32) {
        if let Some(a) = ARCS.iter().position(|a| a.id == id) { self.start_run(a, [n, NONE, NONE, NONE], wait); }
    }

    /// Subjects that fit an arc: [n, m, c, d], unused slots NONE.
    pub(super) fn bindings(&self, arc: usize) -> Vec<[usize; 4]> {
        let a = &ARCS[arc];
        let probe = |b: [usize; 4]| Run { id: 0, arc, node: 0, due: 0, n: b[0], m: b[1], c: b[2], d: b[3], queued: false, done: false, history: vec![], started: 0 };
        let mut out = vec![[NONE; 4]];
        let slots: [(&Option<Cond>, usize, usize); 4] = [(&a.n, self.nations.len(), 0), (&a.m, self.nations.len(), 1), (&a.c, self.congress.len(), 2), (&a.d, self.congress.len(), 3)];
        for (cond, count, k) in slots {
            let Some(cond) = cond else { continue };
            let mut next = vec![];
            for b in &out {
                for x in 0..count {
                    if (k == 1 && x == b[0]) || (k == 3 && x == b[2]) { continue; }
                    let mut nb = *b; nb[k] = x;
                    if self.cond(cond, &probe(nb)) { next.push(nb); }
                }
            }
            out = next;
        }
        out.into_iter().filter(|b| self.cond(&a.start, &probe(*b))).collect()
    }

    /// Monthly: may start a new arc, then queues scenes for arcs whose next beat is due.
    pub(super) fn story_tick(&mut self) {
        let active = self.runs.iter().filter(|r| !r.done).count();
        if active < 4 && self.turn >= 3 && self.rng.chance(0.5) {
            let cands: Vec<usize> = (0..ARCS.len()).filter(|&a| ARCS[a].auto
                && !self.runs.iter().any(|r| r.arc == a && (!r.done || self.turn - r.started < 12))).collect();
            if !cands.is_empty() {
                let a = cands[self.rng.idx(cands.len())];
                let b = self.bindings(a);
                if !b.is_empty() { let pick = b[self.rng.idx(b.len())]; self.start_run(a, pick, ARCS[a].delay); }
            }
        }
        let mut shown = 0;
        for i in 0..self.runs.len() {
            let r = &self.runs[i];
            if r.done || r.queued || r.due > self.turn { continue; }
            if shown >= 2 { self.runs[i].due += 1; continue; }
            shown += 1;
            self.enter_node(i, false);
        }
    }

    #[cfg(test)]
    pub(super) fn story_tick_only_due(&mut self) {
        for i in 0..self.runs.len() { if !self.runs[i].done && !self.runs[i].queued && self.runs[i].due <= self.turn { self.enter_node(i, false); } }
    }

    /// Applies a node's entry effects and queues its scene.
    fn enter_node(&mut self, i: usize, front: bool) {
        let node = &ARCS[self.runs[i].arc].nodes[self.runs[i].node];
        let mut say = vec![];
        self.apply(node.enter, i, &mut say);
        self.runs[i].queued = true;
        let mut s = Scene::new(SceneId::Arc);
        s.level = i as i32;
        s.headline = say.join(" ");
        if front { self.scenes.push_front(s) } else { self.scenes.push_back(s) }
        self.clamp_all();
    }

    fn visible(&self, i: usize) -> Vec<usize> {
        let r = &self.runs[i];
        let node = &ARCS[r.arc].nodes[r.node];
        (0..node.choices.len()).filter(|&c| self.cond(&node.choices[c].show, r)).collect()
    }

    pub(super) fn arc_view(&self, sc: &Scene) -> SceneView {
        let i = sc.level as usize;
        let r = &self.runs[i];
        let a = &ARCS[r.arc];
        let node = &a.nodes[r.node];
        let body = node.body.iter().find(|b| self.cond(&b.0, r)).map_or("", |b| b.1);
        let mut body = self.fill(body, r);
        if !sc.headline.is_empty() { body = format!("{} {}", sc.headline, body); }
        let vis = self.visible(i);
        SceneView {
            title: self.fill(node.title, r), speaker: self.fill(node.speaker, r), role: self.fill(node.role, r), body,
            choices: vis.iter().map(|&c| self.fill(node.choices[c].label, r)).collect(),
            enabled: vis.iter().map(|&c| self.cond(&node.choices[c].need, r)).collect(),
        }
    }

    pub(super) fn arc_choose(&mut self, sc: &Scene, pick: usize) -> Option<String> {
        let i = sc.level as usize;
        let vis = self.visible(i);
        let r = self.runs[i].clone();
        let a = &ARCS[r.arc];
        let node = &a.nodes[r.node];
        let ch = node.choices[*vis.get(pick)?];
        self.runs[i].queued = false;
        let mut say = vec![];
        if !ch.out.is_empty() { say.push(self.fill(ch.out, &r)); }
        self.apply(ch.fx, i, &mut say);
        let title = self.fill(node.title, &r);
        let label = self.fill(ch.label, &r);
        let out = say.join(" ");
        let turn = self.turn;
        self.runs[i].history.push((turn, format!("{}: {} {}", title, label, out).trim().to_string()));
        let r = self.runs[i].clone();
        let target = match ch.next {
            Next::End => None,
            Next::Go(id, d) => Some((id, d)),
            Next::Branch(opts, def, d) => Some((opts.iter().find(|o| self.cond(&o.0, &r)).map_or(def, |o| o.1), d)),
        };
        match target {
            None => { self.runs[i].done = true; }
            Some((id, d)) => {
                let ni = a.nodes.iter().position(|x| x.id == id).expect("arc data names a missing node");
                self.runs[i].node = ni;
                self.runs[i].due = turn + d;
                if d == 0 { self.enter_node(i, true); }
            }
        }
        Some(if out.is_empty() { "So be it.".into() } else { out })
    }

    /// For the journal: the next beat, in months, or None when finished.
    pub fn run_next(&self, r: &Run) -> Option<i32> { if r.done { None } else { Some((r.due - self.turn).max(0)) } }

    pub fn run_title(&self, r: &Run) -> String { self.fill(ARCS[r.arc].title, r) }

    pub fn run_places(&self, r: &Run) -> Vec<String> {
        let mut v: Vec<String> = [r.n, r.m].iter().filter(|&&x| x != NONE).map(|&x| NATIONS[x].name.to_string()).collect();
        v.extend([r.c, r.d].iter().filter(|&&x| x != NONE).map(|&x| self.congress[x].title()));
        v
    }

}
