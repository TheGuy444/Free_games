//! The Attorney General's case against you, and the last stand you can make before you are removed.

use super::*;

const AG_NAMES: &[&str] = &["Walter Pryce", "Diane Okafor", "Martin Ashby", "Ruth Calder", "Simon Achebe"];

/// A legal case being built against the Director.
#[derive(Clone)]
pub struct Case { pub ag: String, pub evidence: i32, pub exhibits: Vec<(i32, String, i32)>, pub acted: i32, pub opened: i32, pub drift: i32 }

/// Ways to fight the case, one a month: (label, description, budget, files, capital, favor needed, risk %).
pub const CASE_MOVES: &[(&str, &str, i32, i32, i32, i32, i32)] = &[
    ("Hire the best lawyers in the capital", "Slow, expensive and perfectly legal. Evidence -8.", 30, 0, 0, 0, 0),
    ("Cooperate, carefully", "Give them something true and small. Evidence -12, exposure up a little.", 0, 0, 0, 0, 0),
    ("Shred the archive", "Evidence -18. If caught, obstruction becomes evidence.", 15, 0, 0, 0, 25),
    ("Lean on a witness", "Evidence -22. If it comes out, it is witness tampering.", 0, 1, 0, 0, 20),
    ("Leak the Attorney General's own file", "Evidence -35 and a new Attorney General.", 0, 2, 0, 0, 30),
    ("Get the President to fire the Attorney General", "Halves the evidence. Needs a President who likes you.", 0, 0, 2, 70, 35),
];

impl Game {
    pub fn ag_name(&self) -> &'static str { AG_NAMES[(self.ag_idx as usize).min(AG_NAMES.len() - 1)] }

    /// Adds evidence to the case, opening one if needed.
    pub(super) fn add_evidence(&mut self, what: &str, pts: i32) {
        if self.case.is_none() {
            let ag = self.ag_name().to_string();
            self.case = Some(Case { ag: ag.clone(), evidence: 0, exhibits: vec![], acted: 0, opened: self.turn, drift: 0 });
            self.news(0, &format!("Attorney General {} opens inquiry into NIA Director", ag), "The Justice Department confirms a preliminary investigation.");
            self.log(&format!("Attorney General {} has opened a case file on you.", ag), "dirty");
        }
        let turn = self.turn;
        let c = self.case.as_mut().unwrap();
        c.evidence += pts;
        c.exhibits.insert(0, (turn, what.to_string(), pts));
        c.exhibits.truncate(12);
    }

    /// Monthly drift of the case. Returns a report line if something notable happened.
    pub(super) fn case_month(&mut self) -> Option<Report> {
        let (exp, ig) = (self.exposure, self.checks[IG]);
        let turn = self.turn;
        let c = self.case.as_mut()?;
        let fresh = c.exhibits.first().map_or(false, |e| turn - e.0 < 4);
        let d = exp / 15 + ig - if exp < 20 && !fresh { 5 } else { 0 };
        c.evidence += d; c.drift += d;
        c.evidence = c.evidence.clamp(0, 120);
        if c.evidence == 0 && turn - c.opened > 4 {
            let ag = c.ag.clone();
            self.case = None;
            self.news(0, &format!("Attorney General {} closes NIA inquiry", ag), "\u{201c}Insufficient evidence,\u{201d} a spokesperson says.");
            return Some(Report { title: "Case closed".into(), good: true, text: format!("Attorney General {} has closed the case against you.", ag) });
        }
        if c.evidence >= 75 && self.rng.chance(0.5) {
            let ag = c.ag.clone();
            self.news(1, &format!("Grand jury hears witnesses in NIA probe"), &format!("Attorney General {}'s team is said to be close.", ag));
        }
        None
    }

    pub fn case_block(&self, i: usize) -> Option<String> {
        let c = self.case.as_ref()?;
        let m = CASE_MOVES.get(i)?;
        if c.acted == self.turn { return Some("You already moved on the case this month.".into()); }
        if self.budget < m.2 { return Some(format!("Needs {} budget.", m.2)); }
        if self.files < m.3 { return Some(format!("Needs {} file{}.", m.3, if m.3 > 1 { "s" } else { "" })); }
        if self.capital < m.4 { return Some(format!("Needs {} capital.", m.4)); }
        if self.president.favor < m.5 { return Some(format!("Needs the President's favor at {} or more.", m.5)); }
        None
    }

    /// Fight the case. One move a month.
    pub fn case_move(&mut self, i: usize) -> Result<String, String> {
        self.busy()?;
        if self.case.is_none() { return Err("There is no case against you.".into()); }
        if let Some(b) = self.case_block(i) { return Err(b); }
        let m = CASE_MOVES[i];
        self.budget -= m.2; self.files -= m.3; self.capital -= m.4;
        let caught = self.rng.pct(m.6 + 5 * self.checks[IG]) && m.6 > 0;
        let turn = self.turn;
        let ag = self.case.as_ref().unwrap().ag.clone();
        let c = self.case.as_mut().unwrap();
        c.acted = turn;
        let out = match i {
            0 => { c.evidence -= 8; "Three senior partners take your case. The Attorney General's office slows to a crawl.".to_string() }
            1 => { c.evidence -= 12; self.exposure += 4; self.method -= 5; "You give them a true story about a small thing. They take it.".into() }
            2 => {
                if caught { self.add_evidence("A night clerk saw the shredders running", 22); self.method += 10; "A night clerk saw the shredders. Obstruction is now part of the case.".into() }
                else { c.evidence -= 18; self.method += 10; "The burn bags go out with the trash. Several boxes no longer exist.".into() }
            }
            3 => {
                if caught { self.add_evidence("A witness reports being threatened", 25); self.method += 12; "The witness tells the prosecutors about your visit.".into() }
                else { c.evidence -= 22; self.method += 12; "The witness's memory becomes suddenly unreliable.".into() }
            }
            4 => {
                c.evidence -= 35; self.ag_idx += 1; c.ag = AG_NAMES[(self.ag_idx as usize).min(AG_NAMES.len() - 1)].into();
                self.method += 15; self.power += 3;
                self.news(1, &format!("Attorney General {} resigns after personal scandal", ag), "The timing raises eyebrows in the capital.");
                if caught { self.scandal(&format!("Smearing Attorney General {}", ag)); }
                format!("{} resigns within the week. {} inherits a weaker case.", ag, self.ag_name())
            }
            _ => {
                c.evidence /= 2; self.ag_idx += 1; c.ag = AG_NAMES[(self.ag_idx as usize).min(AG_NAMES.len() - 1)].into();
                self.favor(-20); self.method += 15; self.power += 5; self.president.approval -= 5;
                self.news(0, &format!("President fires Attorney General {}", ag), "Critics call it a cover-up; the White House calls it a reset.");
                if caught { self.scandal(&format!("Firing the Attorney General to protect the Director")); }
                format!("{} is fired. Half the case walks out the door with them.", ag)
            }
        };
        if let Some(c) = self.case.as_mut() { c.evidence = c.evidence.max(0); }
        self.clamp_all();
        self.log(&out, if i <= 1 { "clean" } else { "dirty" });
        Ok(out)
    }

    /// A last stand before removal. kind 0: committee fires you, 1: indictment.
    pub(super) fn last_stand(&mut self, kind: i32) {
        if self.scenes.iter().any(|s| s.id == SceneId::LastStand) { return; }
        let mut s = Scene::new(SceneId::LastStand);
        s.level = kind;
        self.scenes.push_front(s);
    }

    pub(super) fn network_odds(&self) -> i32 { clamp(self.power - 12 * self.stands, 10, 95) }

    /// Options in a last stand: (kind, label, enabled).
    fn stand_options(&self, sc: &Scene) -> Vec<(usize, String, bool)> {
        let mut v = vec![];
        v.push((0, format!("Call in your network: every favor, every friend ({}% with {} power).", self.network_odds(), self.power), self.power >= 30));
        v.push((1, format!("Let them know what is in your files (2 files, {}%).", if sc.level == 0 { 90 } else { 65 }), self.files >= 2));
        v.push((2, format!("Ask President {} to step in (75%).", self.president.name), self.president.favor >= 50));
        if let Some(g) = self.goodwill() { v.push((3, format!("Call a witness: {} (80%).", self.deeds[g].who), true)); }
        v.push((4, "Go quietly.".into(), true));
        v
    }

    pub(super) fn stand_view(&self, sc: &Scene) -> SceneView {
        let (title, speaker, role, body) = if sc.level == 0 {
            ("The committee votes on you", self.chair_name(), "Oversight Committee".to_string(),
                "\u{201c}The committee has lost patience, Director. We vote tomorrow on a resolution demanding your removal. I would use tonight well.\u{201d}".to_string())
        } else {
            let ag = self.case.as_ref().map_or(self.ag_name().to_string(), |c| c.ag.clone());
            ("The grand jury is ready", ag, "Attorney General".to_string(),
                "\u{201c}We have enough, Director. The indictment will be unsealed on Monday. Your lawyers may want to call mine.\u{201d}".to_string())
        };
        let opts = self.stand_options(sc);
        SceneView { title: title.into(), speaker, role, body, choices: opts.iter().map(|o| o.1.clone()).collect(), enabled: opts.iter().map(|o| o.2).collect() }
    }

    pub(super) fn stand_choose(&mut self, sc: &Scene, c: usize) -> Option<String> {
        let opts = self.stand_options(sc);
        let kind = opts.get(c).map_or(4, |o| o.0);
        let fired = sc.level == 0;
        let ok = match kind {
            0 => { let p = self.network_odds(); self.power -= 20; self.rng.pct(p) }
            1 => { self.files -= 2; self.method += 15; self.exposure += 5; self.rng.pct(if fired { 90 } else { 65 }) }
            2 => { self.favor(-30); self.president.approval -= 5; self.rng.pct(75) }
            3 => { let g = self.goodwill().unwrap(); self.deeds[g].used = true; self.rng.pct(80) }
            _ => false,
        };
        if kind == 4 || !ok {
            self.over = Some(if fired { Over::Fired } else { Over::Indicted });
            return Some(if kind == 4 { "You clear your desk before they can make you.".into() } else { "It is not enough. Not this time.".into() });
        }
        self.stands += 1;
        let how = ["Senators get calls from donors, generals and old friends.", "A few members read a few pages and change their minds.",
            "The President makes it clear that removing you means fighting the White House.", "An old friend tells the room what you once did right."][kind];
        if fired {
            self.patience = 35;
            self.news(2, "NIA Director survives committee vote", "The resolution failed by three votes.");
            Some(format!("{} The vote fails. You keep the chair.", how))
        } else {
            if let Some(c) = self.case.as_mut() { c.evidence = 55; }
            self.exposure = self.exposure.min(75);
            self.news(1, "Grand jury declines to indict NIA Director", "Prosecutors were said to be stunned.");
            Some(format!("{} The grand jury declines to indict. The case limps on.", how))
        }
    }
}
