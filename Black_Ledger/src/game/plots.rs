//! Grand operations (removing a head of state, rigging a foreign election), the puppets they
//! install, and the fall guys who take the blame when an operation is exposed.
//! All of it is fiction set in the game's invented world.

use super::*;

/// Who carries out a grand operation.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Crew { Team(usize), Contractors, Cutout }

/// A grand operation being planned (scenes still open) or under way (`ends` set).
#[derive(Clone)]
pub struct Plan {
    pub rig: bool, pub nation: usize, pub pres: bool,
    pub method: usize, pub crew: Option<Crew>, pub cands: Vec<String>, pub pick: usize, pub ends: Option<i32>,
}

/// Someone you put in power abroad.
#[derive(Clone)]
pub struct Puppet { pub nation: usize, pub name: String, pub arch: usize, pub turn: i32, pub done: bool }

/// Someone who took the blame for you, and how you kept them quiet.
#[derive(Clone)]
pub struct FallGuy {
    pub name: String, pub role: String, pub what: String, pub nation: String,
    pub loyalty: i32, pub how: usize, pub due: i32, pub mood: usize, pub fate: String, pub since: i32,
}

const DEPUTIES: &[&str] = &["Elena Hale", "Silas Crane", "Mara Quill", "Tobias Wren", "Hana Ostrow"];
const LIAISON: &str = "Grant Bishop";
const CONTRACTORS: usize = usize::MAX;
const CUTOUT: usize = usize::MAX - 1;
const DARK: &str = "Make sure they never talk.";

impl Game {
    pub fn deputy(&self) -> &'static str {
        DEPUTIES[((self.flags.hardliner as i32 + self.flags.deputies_fell) as usize).min(DEPUTIES.len() - 1)]
    }

    pub fn leader_line(&self, n: usize) -> String { format!("{} {}", self.leaders[n].0, self.leaders[n].1) }

    fn methods(rig: bool) -> &'static [(&'static str, i32, i32, i32)] { if rig { RIG_METHODS } else { REMOVE_METHODS } }

    pub fn plan_cost(rig: bool) -> i32 { if rig { RIG_COST } else { REMOVE_COST } }

    fn gen_name(&mut self) -> String { format!("{} {}", FIRST[self.rng.idx(FIRST.len())], LAST[self.rng.idx(LAST.len())]) }

    /// Starts planning a regime change or a rigged election. Opens the planning scenes.
    pub fn start_plan(&mut self, nation: usize, rig: bool) -> Result<(), String> {
        self.busy()?;
        self.open_plan(nation, rig, false)
    }

    pub(super) fn open_plan(&mut self, nation: usize, rig: bool, pres: bool) -> Result<(), String> {
        if nation >= self.nations.len() { return Err("No such country.".into()); }
        if self.plan.is_some() { return Err("You already have a grand operation running.".into()); }
        if self.turn < 2 { return Err("Settle into the chair first. Grand operations open in month 2.".into()); }
        if self.puppets.iter().any(|p| p.nation == nation && !p.done && self.turn - p.turn < 6) { return Err("You just installed that government. Give it time.".into()); }
        let mut cands = vec![];
        for _ in 0..ARCHETYPES.len() { let n = self.gen_name(); cands.push(n); }
        self.plan = Some(Plan { rig, nation, pres, method: 0, crew: None, cands, pick: 0, ends: None });
        let mut s = Scene::new(SceneId::PlanMethod);
        s.nation = nation;
        self.scenes.push_front(s);
        Ok(())
    }

    pub fn plan_odds(&self, p: &Plan, crew: Crew) -> i32 {
        let (_, base, _, dirt) = Self::methods(p.rig)[p.method];
        let n = &self.nations[p.nation];
        let mut o = base - n.host / 8 + if p.rig { 0 } else { (50 - n.stab) / 5 };
        o += match crew {
            Crew::Team(t) => {
                let tm = &self.teams[t];
                let spec = if p.rig { "influence" } else if dirt == 2 { "direct" } else { "influence" };
                (if tm.d().spec == spec { 10 } else { 0 }) + (tm.skill - 3) * 5 + (tm.morale - 3) * 3
            }
            Crew::Contractors => 8,
            Crew::Cutout => -12,
        };
        if dirt > 0 { o -= 3 * self.checks[WARRANT]; }
        clamp(o, 5, 90)
    }

    /// Who will take power if a plan succeeds: (label, archetype).
    fn cand_label(&self, p: &Plan, i: usize) -> String {
        let a = &ARCHETYPES[i];
        format!("{} {}, the {}. {}", if a.id == "general" { "General" } else { "" }, p.cands[i], a.title.to_lowercase(), a.pitch).trim().to_string()
    }

    /// The options in a Caught scene: (kind, label). 0 team leader, 1 contractor boss, 2 deputy,
    /// 3 White House liaison, 4 dead asset, 5 yourself.
    fn caught_options(&self, sc: &Scene) -> Vec<(usize, String)> {
        let mut v = vec![];
        if sc.team < self.teams.len() { v.push((0, format!("{}, who led {} on it.", self.teams[sc.team].leader, self.teams[sc.team].d().name))); }
        if sc.team == CONTRACTORS { v.push((1, format!("The contractors' site boss, {}.", sc.headline))); }
        v.push((2, format!("Your deputy, {}.", self.deputy())));
        v.push((3, format!("The White House liaison, {}. The President will be furious.", LIAISON)));
        v.push((4, "A local asset who died last year. He cannot answer back.".into()));
        v.push((5, "Take the fall yourself.".into()));
        v
    }

    fn fall_guy(&mut self, name: String, role: &str, what: &str, nation: &str, loyalty: i32) {
        self.fallguys.push(FallGuy { name, role: role.into(), what: what.into(), nation: nation.into(), loyalty, how: 9, due: 0, mood: 0, fate: "Took the fall".into(), since: self.turn });
        let mut s = Scene::new(SceneId::Silence);
        s.level = (self.fallguys.len() - 1) as i32;
        self.scenes.push_front(s);
    }

    /// Used by the hearing: a team leader is blamed in public.
    pub(super) fn blame_team_leader(&mut self, ti: usize, what: &str) -> String {
        let new = self.gen_name();
        let old = std::mem::replace(&mut self.teams[ti].leader, new);
        let loyalty = 4 - self.teams[ti].consc + (self.teams[ti].morale - 3);
        for t in &mut self.teams { t.morale -= 1; }
        self.teams[ti].morale = 1;
        let team = self.teams[ti].d().name;
        self.fall_guy(old.clone(), &format!("former lead of {}", team), what, "Arden", loyalty);
        format!("{} of {} resigns \u{201c}for personal reasons.\u{201d} Every team noticed.", old, team)
    }

    /// Resolves a grand operation at the end of the month.
    pub(super) fn resolve_plan(&mut self) -> Report {
        let p = self.plan.take().unwrap();
        let crew = p.crew.unwrap_or(Crew::Cutout);
        let (_, _, exp, dirt) = Self::methods(p.rig)[p.method];
        let odds = self.plan_odds(&p, crew);
        let win = self.rng.pct(odds);
        let n = p.nation;
        let nname = self.nation_name(n).to_string();
        let old = self.leader_line(n);
        let mut opname = if p.rig { format!("rigging the election in {}", nname) } else { format!("the fall of {}", old) };
        let how = match (p.rig, dirt) { (true, 0) => "a free and fair vote", (true, 1) => "a flood of forged scandals", (true, _) => "a bought count",
            (false, 0) => "the opposition and the courts", (false, 1) => "an army coup", (false, _) => "an assassination" };
        let mut caught = exp + match crew { Crew::Contractors => 20, Crew::Cutout => -8, _ => 0 } + 3 * self.checks[IG];
        let title; let text;
        if win {
            let a = &ARCHETYPES[p.pick];
            let name = p.cands[p.pick].clone();
            let new_title = if a.id == "general" { "General".to_string() } else if ["Supreme Guide", "President-for-Life", "Colonel", "First Secretary", "Emir"].contains(&self.leaders[n].0.as_str()) { "President".into() } else { self.leaders[n].0.clone() };
            self.leaders[n] = (new_title, name.clone());
            let nn = &mut self.nations[n];
            nn.align += a.align; nn.stab += a.stab - 8 * dirt; nn.threat = (nn.threat - 1).max(0); nn.host -= 5;
            self.puppets.push(Puppet { nation: n, name: name.clone(), arch: p.pick, turn: self.turn, done: false });
            self.flag(&format!("arch:{}:{}", a.id, NATIONS[n].id));
            self.flag(&format!("{}:{}", if p.rig { "rigged" } else { "coup" }, NATIONS[n].id));
            self.start_arc("our_man", n, 4);
            self.power += 6 + 2 * dirt; self.safety += 3; self.method += if dirt == 0 { -5 } else { 10 * dirt }; self.exposure += exp / 2;
            self.flags.dark += dirt;
            if dirt == 0 {
                self.remember(true, &format!("the people of {}", nname), &format!("you backed {} the honest way", if p.rig { "their election" } else { "their opposition" }), 2);
            } else {
                self.remember(false, &format!("witnesses in {}", nname), &format!("you arranged {} through {}", opname, how), 1 + dirt);
            }
            if p.pres { self.capital += 1; self.favor(15); self.pres_debt += 1; }
            else if self.president.party == Party::Unity { self.favor(5); }
            let leader = self.leader_line(n);
            self.news(0, &format!("{} takes power in {}", leader, nname), &format!("{} is out. Arden welcomes \u{201c}a new chapter.\u{201d}", old));
            if dirt > 0 { self.news(1, &format!("Who really changed {}'s government?", nname), "Diplomats whisper about a foreign hand."); }
            let later = match ARCHETYPES[p.pick].id {
                "general" => format!("{} postpones elections in {}", leader, nname),
                "reformer" => format!("{} frees political prisoners in {}", leader, nname),
                _ => format!("{} sells {}'s state oil company to his friends", leader, nname),
            };
            self.later_news(2, 4, WIRE, &later, "Arden's embassy declined to comment.", if dirt > 0 { 2 } else { 0 });
            title = if p.rig { format!("Election in {}: our candidate wins", nname) } else { format!("Regime change in {}", nname) };
            text = format!("Through {}, {} is out and {} now runs {}. They know who to thank.", how, old, leader, nname);
        } else {
            caught += 25;
            if !p.rig { opname = format!("the plot against {}", old); }
            let nn = &mut self.nations[n];
            nn.host += 25; nn.align -= 15;
            self.exposure += exp; self.safety -= 3;
            if p.pres { self.capital -= 1; self.favor(-12); }
            let mut t = format!("The plan through {} failed. {} is still in power, and angry.", how, old);
            if let Crew::Team(ti) = crew {
                if dirt > 0 && self.rng.chance(0.5) {
                    let tm = &mut self.teams[ti];
                    tm.down = self.turn + 3; tm.skill = (tm.skill - 1).max(1); tm.morale -= 1;
                    self.flags.casualty = Some(ti);
                    t.push_str(&format!(" {} lost people getting out.", tm.d().name));
                }
            }
            self.later_news(1, 3, WIRE, &format!("{} purges suspected plotters", old), "Hundreds are arrested; foreign embassies are watched.", 0);
            self.news(0, &format!("Plot against {} foiled", old), &format!("{} security services blame \u{201c}foreign agents.\u{201d}", nname));
            title = format!("Failed: {}", opname);
            text = t;
        }
        if self.rng.pct(caught) {
            self.add_evidence(&format!("Records tying the NIA to {}", opname), 10);
            let mut s = Scene::new(SceneId::Caught);
            s.src = Some(Src { op: opname.clone(), nation: nname.clone() });
            s.team = match crew { Crew::Team(t) => t, Crew::Contractors => CONTRACTORS, Crew::Cutout => CUTOUT };
            s.level = 1 + dirt;
            s.headline = self.gen_name();
            self.scenes.push_back(s);
        }
        self.clamp_all();
        Report { title: format!("{} ({}% odds)", title, odds), good: win, text }
    }

    /// Queues a fall guy's return or a puppet's demand, if one is due. Returns true if it queued a scene.
    pub(super) fn plot_beat(&mut self) -> bool {
        if let Some(i) = (0..self.fallguys.len()).find(|&i| self.fallguys[i].due > 0 && self.fallguys[i].due <= self.turn) {
            let f = &self.fallguys[i];
            let score = f.loyalty + self.rng.range(-1, 1) + if f.how == 2 { 1 } else { 0 };
            let mood = if score >= 4 { 0 } else if score >= 1 { 1 } else { 2 };
            if mood == 2 { let (n, w) = (f.name.clone(), f.what.clone()); self.add_evidence(&format!("{}'s notes on {}", n, w), 18); }
            let f = &mut self.fallguys[i];
            f.mood = mood; f.due = 0;
            let mut s = Scene::new(SceneId::FallBack);
            s.level = i as i32;
            self.scenes.push_back(s);
            return true;
        }
        false
    }

    pub(super) fn regime_ask(&mut self) -> bool {
        if self.plan.is_some() { return false; }
        let rig = self.president.party == Party::Civic;
        let c: Vec<usize> = (0..self.nations.len()).filter(|&i| self.nations[i].align < -15 && !self.puppets.iter().any(|p| p.nation == i && !p.done)).collect();
        if c.is_empty() { return false; }
        let mut s = Scene::new(SceneId::RegimeAsk);
        s.nation = c[self.rng.idx(c.len())];
        s.level = rig as i32;
        self.scenes.push_back(s);
        true
    }

    pub(super) fn plot_view(&self, sc: &Scene) -> SceneView {
        let mk = |title: String, speaker: &str, role: &str, body: String, choices: Vec<String>| {
            let n = choices.len();
            SceneView { title, speaker: speaker.into(), role: role.into(), body, choices, enabled: vec![true; n] }
        };
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        let nname = self.nation_name(sc.nation);
        let dep = self.deputy();
        match sc.id {
            SceneId::RegimeAsk => {
                let lead = self.leader_line(sc.nation);
                if sc.level == 1 {
                    mk(format!("A fair fight in {}", nname), &self.president.name, &self.pres_role(),
                        format!("\u{201c}{} votes soon, and the Eastern Directorate is buying it for {}. I want our side to win, Director. Fairly, if you can. Win, either way.\u{201d}", nname, lead),
                        s(&["\u{201c}Consider it done.\u{201d}", "\u{201c}Only with a signed order.\u{201d} (gain 1 file)", "Refuse."]))
                } else {
                    mk(format!("The President wants {} gone", lead), &self.president.name, &self.pres_role(),
                        format!("\u{201c}{} is a problem, Director. I want a friendlier face running {} before our next election. I don't want to know how.\u{201d}", lead, nname),
                        s(&["\u{201c}Consider it done.\u{201d}", "\u{201c}Only with a signed order.\u{201d} (gain 1 file)", "Refuse."]))
                }
            }
            SceneId::PlanMethod => {
                let p = self.plan.as_ref().unwrap();
                let lead = self.leader_line(p.nation);
                let mut c: Vec<String> = Self::methods(p.rig).iter().map(|m| m.0.to_string()).collect();
                c.push("Call it off.".into());
                let body = if p.rig {
                    format!("\u{201c}{} goes to the polls under {}. {} There are three ways to decide it. The cleaner the way, the longer the odds.\u{201d}", nname, lead, NATIONS[p.nation].note)
                } else {
                    format!("\u{201c}{} has ruled {} long enough. {} We can bring them down three ways. The quiet ones leave fingerprints, and the loud ones leave bodies.\u{201d}", lead, nname, NATIONS[p.nation].note)
                };
                mk(if p.rig { format!("Rig the vote in {}", nname) } else { format!("Remove {}", lead) }, dep, "Deputy Director", body, c)
            }
            SceneId::PlanCrew => {
                let p = self.plan.as_ref().unwrap();
                let mut c = vec![]; let mut en = vec![];
                for t in 0..self.teams.len() {
                    let tm = &self.teams[t];
                    c.push(format!("{} ({}), {}%.", tm.d().name, tm.leader, self.plan_odds(p, Crew::Team(t))));
                    en.push(self.team_ready(t));
                }
                c.push(format!("Deniable contractors, {}%. Easy to disown, quick to talk.", self.plan_odds(p, Crew::Contractors)));
                c.push(format!("A local cutout, {}%. No fingerprints, little control.", self.plan_odds(p, Crew::Cutout)));
                en.push(true); en.push(true);
                let mut v = mk("Who goes in?".into(), dep, "Deputy Director",
                    "\u{201c}Our own people are better and loyal, but every one of them leads back to this building. Contractors cut corners and sell stories. A cutout is clean and does what it likes.\u{201d}".into(), c);
                v.enabled = en;
                v
            }
            SceneId::PlanPick => {
                let p = self.plan.as_ref().unwrap();
                let cost = Self::plan_cost(p.rig);
                let mut c: Vec<String> = (0..ARCHETYPES.len()).map(|i| self.cand_label(p, i)).collect();
                c.push("Shelve it for now.".into());
                let mut v = mk("Who takes power after?".into(), dep, "Deputy Director",
                    format!("\u{201c}Whoever we put in will owe us, for a while. Choose who you can live with.\u{201d} This will cost {} budget and take until the end of next month.", cost), c);
                for i in 0..ARCHETYPES.len() { v.enabled[i] = self.budget >= cost; }
                v
            }
            SceneId::Caught => {
                let (op, nat) = Self::src_text(sc);
                let who = self.story.as_ref().map_or("The Capital Record".to_string(), |s| s.reporter.clone());
                let mut v = mk("Your fingerprints are on it".into(), "Jonah Reed", "NIA Press Office",
                    format!("\u{201c}{} can tie {} in {} to this agency. The committee wants a name by Friday. Someone has to take the fall, Director.\u{201d}", who, op, nat), vec![]);
                for (_, l) in self.caught_options(sc) { v.choices.push(l); v.enabled.push(true); }
                v
            }
            SceneId::Silence => {
                let f = &self.fallguys[sc.level as usize];
                let mut v = mk(format!("{} takes the fall", f.name), &f.name, &capitalize(&f.role),
                    format!("{} has agreed to resign over {}. In the car outside, they ask quietly what happens to them now.", f.name, f.what),
                    s(&["A quiet pension and a generous contract (40 budget).", "Promise to bring them back when it blows over.", "Remind them what is in their own file (1 file).", "Nothing. They knew the job."]));
                v.enabled[0] = self.budget >= 40;
                v
            }
            SceneId::FallBack => {
                let f = &self.fallguys[sc.level as usize];
                let months = self.turn - f.since;
                let mut v = match f.mood {
                    0 => mk(format!("{} comes back", f.name), &f.name, &capitalize(&f.role),
                        format!("{} months on, {} has never said a word about {}. {}", months, f.name,
                            f.what, if f.how == 1 { "Now they want what you promised." } else { "They ask whether there is still a place for them." }),
                        vec![if f.how == 1 { "Keep your promise: bring them back inside.".into() } else { "Bring them back inside.".into() }, "Thank them, and keep your distance.".into(), DARK.into()]),
                    1 => mk(format!("{} wants more", f.name), &f.name, &capitalize(&f.role),
                        format!("{} has a book deal. The manuscript is about {}, and it names names. Their lawyer says it can all go away.", f.name, f.what),
                        s(&["Pay them off (50 budget).", "Bury the book in classification review (1 file).", "Let them publish.", DARK])),
                    _ => mk(format!("{} is talking", f.name), &f.name, &capitalize(&f.role),
                        format!("{} has gone to the press. They say they were ordered to take the blame for {}, and they kept notes.", f.name, f.what),
                        s(&["Discredit them: leak their own file (1 file).", "Settle with them (60 budget).", "Get ahead of it and come clean.", DARK])),
                };
                if f.mood == 1 { v.enabled[0] = self.budget >= 50; }
                if f.mood == 2 { v.enabled[1] = self.budget >= 60; }
                v
            }
            _ => unreachable!(),
        }
    }

    /// A fall guy is silenced for good. Very dark, and it can come out.
    fn silence_for_good(&mut self, i: usize, scandal_pct: i32) -> String {
        let f = self.fallguys[i].clone();
        self.fallguys[i].fate = "Died in an accident".into();
        self.method += 20; self.flags.dark += 2; self.power += 2;
        self.remember(false, &format!("{}'s family", f.name), &format!("{} died in an accident after taking the fall for {}", f.name, f.what), 3);
        self.news(0, &format!("Former official {} dies in car crash", f.name), "Police say there are no signs of foul play.");
        if self.rng.pct(scandal_pct) { self.scandal(&format!("The death of {}", f.name)); format!("{} will never talk. A detective does not believe the accident report.", f.name) }
        else { format!("{} will never talk. The funeral is small.", f.name) }
    }

    pub(super) fn plot_choose(&mut self, sc: &Scene, c: usize) -> Option<String> {
        let nname = self.nation_name(sc.nation).to_string();
        match sc.id {
            SceneId::RegimeAsk => {
                let rig = sc.level == 1;
                match c {
                    2 => { self.favor(-12); self.capital -= 1; Some("The President stares at you for a long moment, then changes the subject.".into()) }
                    _ => {
                        if c == 1 { self.files += 1; self.favor(-5); } else { self.favor(5); }
                        let _ = self.open_plan(sc.nation, rig, true);
                        Some(if c == 1 { "The order is signed, dated and in your safe.".into() } else { "The President smiles. \u{201c}I knew I picked right.\u{201d}".into() })
                    }
                }
            }
            SceneId::PlanMethod => {
                if c >= 3 {
                    let p = self.plan.take().unwrap();
                    if p.pres { self.favor(-8); }
                    return Some("The plan goes back in the drawer.".into());
                }
                self.plan.as_mut().unwrap().method = c;
                let mut s = Scene::new(SceneId::PlanCrew); s.nation = sc.nation;
                self.scenes.push_front(s);
                None
            }
            SceneId::PlanCrew => {
                let crew = if c < self.teams.len() { Crew::Team(c) } else if c == self.teams.len() { Crew::Contractors } else { Crew::Cutout };
                self.plan.as_mut().unwrap().crew = Some(crew);
                let mut s = Scene::new(SceneId::PlanPick); s.nation = sc.nation;
                self.scenes.push_front(s);
                None
            }
            SceneId::PlanPick => {
                if c >= ARCHETYPES.len() {
                    let p = self.plan.take().unwrap();
                    if p.pres { self.favor(-8); }
                    return Some("The plan goes back in the drawer.".into());
                }
                let turn = self.turn;
                let p = self.plan.as_mut().unwrap();
                p.pick = c; p.ends = Some(turn + 1);
                let (rig, crew, name) = (p.rig, p.crew.unwrap(), p.cands[c].clone());
                self.budget -= Self::plan_cost(rig);
                let who = match crew { Crew::Team(t) => { self.teams[t].down = turn + 2; self.teams[t].d().name.to_string() } Crew::Contractors => "Contractors".into(), Crew::Cutout => "A local cutout".into() };
                let what = if rig { format!("the election in {}", nname) } else { format!("the fall of {}", self.leader_line(sc.nation)) };
                let t = format!("{} go to work on {}. If it works, {} takes over. Results by the end of next month.", who, what, name);
                self.log(&t, if Self::methods(rig)[self.plan.as_ref().unwrap().method].3 > 0 { "dirty" } else { "clean" });
                Some(t)
            }
            SceneId::Caught => {
                let (op, nat) = Self::src_text(sc);
                let opts = self.caught_options(sc);
                let kind = opts.get(c).map_or(5, |o| o.0);
                let deflect = |g: &mut Game, k: i32| {
                    g.exposure -= k; g.patience += 5;
                    if let Some(st) = g.story.as_mut() { st.progress -= 30; }
                };
                match kind {
                    0 => { deflect(self, 12); Some(self.blame_team_leader(sc.team, &op)) }
                    1 => {
                        deflect(self, 8);
                        let n = sc.headline.clone();
                        self.fall_guy(n.clone(), "contractors' site boss", &op, &nat, 1);
                        Some(format!("{} is fired, and the contract with them. The NIA \u{201c}was misled by a vendor.\u{201d}", n))
                    }
                    2 => {
                        deflect(self, 15);
                        let d = self.deputy().to_string();
                        let loyal = if self.flags.hardliner { 4 } else { 2 };
                        self.flags.deputies_fell += 1;
                        if d == "Elena Hale" { for t in &mut self.teams { t.morale -= 1; } }
                        self.fall_guy(d.clone(), "former Deputy Director", &op, &nat, loyal);
                        Some(format!("{} resigns. {} moves into the deputy's office.", d, self.deputy()))
                    }
                    3 => {
                        deflect(self, 18);
                        self.favor(-25); self.president.approval -= 6;
                        self.news(1, &format!("White House aide {} out over {}", LIAISON, op), "Critics ask what the President knew.");
                        self.fall_guy(LIAISON.into(), "former White House liaison", &op, &nat, 0);
                        Some(format!("{} goes. The story moves to the White House. President {} will not forget it.", LIAISON, self.president.name))
                    }
                    4 => {
                        if self.rng.pct(55) { self.exposure -= 5; Some("A dead man takes the blame. Nobody can ask him.".into()) }
                        else { self.exposure += 8; self.leak_or_push(Src { op: op.clone(), nation: nat }, 25); Some("His family produces letters proving he was in hospital that month.".into()) }
                    }
                    _ => {
                        self.exposure += 10; self.patience += 8; self.method -= 10; self.favor(-10); self.flags.cameclean += 1;
                        self.remember(true, "the committee", "you took responsibility yourself", 2);
                        Some("You stand at the podium and say it was your call. It costs you. People remember that you said it.".into())
                    }
                }
            }
            SceneId::Silence => {
                let i = sc.level as usize;
                let (dl, how, t) = match c {
                    0 => { self.budget -= 40; (3, 0, "A pension, a consultancy, a house by the sea.") }
                    1 => (1, 1, "You promise. They hold you to it with a look."),
                    2 => { self.files -= 1; self.method += 5; (-1, 2, "You slide a folder across the seat. They read it and go pale.") }
                    _ => (-2, 3, "They get out of the car without a word."),
                };
                let due = self.turn + self.rng.range(4, 8);
                let f = &mut self.fallguys[i];
                f.loyalty += dl; f.how = how; f.due = due;
                f.fate = ["Pensioned off", "Waiting on your promise", "Kept quiet by their file", "Cut loose"][how].into();
                Some(t.into())
            }
            SceneId::FallBack => {
                let i = sc.level as usize;
                let f = self.fallguys[i].clone();
                let src = Src { op: f.what.clone(), nation: f.nation.clone() };
                match (f.mood, c) {
                    (0, 0) => {
                        self.files += 1; self.power += 3;
                        self.remember(true, &f.name, &format!("they took the fall for {} and never said a word", f.what), 3);
                        self.fallguys[i].fate = "Back inside, loyal to you".into();
                        Some(format!("{} gets a quiet office and an unlisted number. They bring you a file on the way in.", f.name))
                    }
                    (0, 1) => {
                        if f.how == 1 { self.fallguys[i].fate = "Promise broken".into(); self.enqueue(2, 5, Kind::Leak, src); Some("They nod slowly. Promises, it seems, were for other people.".into()) }
                        else { self.remember(true, &f.name, &format!("you looked after them after {}", f.what), 1); self.fallguys[i].fate = "Retired, grateful".into(); Some("They shake your hand and go.".into()) }
                    }
                    (_, 3) | (0, 2) => Some(self.silence_for_good(i, if f.mood == 2 { 40 } else { 25 })),
                    (1, 0) => { self.budget -= 50; self.fallguys[i].fate = "Paid off".into(); Some("The book is cancelled. The advance is returned, with interest, by you.".into()) }
                    (1, 1) => {
                        self.files -= 1;
                        if self.rng.pct(70) { self.fallguys[i].fate = "Book buried".into(); Some("The manuscript disappears into a classification review that will take ten years.".into()) }
                        else { self.fallguys[i].fate = "Talked".into(); self.leak_or_push(src, 25); Some("Chapters leak anyway.".into()) }
                    }
                    (1, _) => { self.fallguys[i].fate = "Published".into(); self.exposure += 8; self.leak_or_push(src, 30); Some("The book is a bestseller. Chapter nine is about you.".into()) }
                    (_, 0) => {
                        self.files -= 1;
                        if self.rng.pct(60) { self.exposure -= 5; self.fallguys[i].fate = "Discredited".into(); Some(format!("{}'s file makes them look like a bitter crank. Nobody listens.", f.name)) }
                        else { self.exposure += 10; self.fallguys[i].fate = "Talked".into(); self.leak_or_push(src, 30); Some("Leaking the file proves their point.".into()) }
                    }
                    (_, 1) => {
                        self.budget -= 60;
                        if self.rng.pct(70) { self.fallguys[i].fate = "Settled".into(); Some("They sign the agreement. The reporter loses a source.".into()) }
                        else { self.fallguys[i].fate = "Talked".into(); self.leak_or_push(src, 20); Some("They take the money and talk anyway.".into()) }
                    }
                    _ => {
                        self.exposure += 10; self.patience += 10; self.method -= 10; self.flags.cameclean += 1;
                        self.fallguys[i].fate = "Vindicated".into();
                        self.remember(true, &f.name, "you admitted they were blamed for your call", 1);
                        Some(format!("You confirm that {} was following orders. Yours.", f.name))
                    }
                }
            }
            _ => None,
        }
    }
}
