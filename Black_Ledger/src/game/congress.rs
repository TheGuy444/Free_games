//! Congress as a visible layer: named members with seats, terms, donors, moods and secrets,
//! the moves you can make on them, and congressional elections.

use super::*;

#[derive(Clone)]
pub struct Member {
    pub id: String, pub name: String, pub senate: bool, pub party: Party, pub state: String, pub role: String,
    /// Attitude toward you, -100 to 100.
    pub mood: i32, pub clout: i32, pub term: i32, pub donor: String,
    pub secret: Option<String>, pub known: bool,
    pub committee: bool, pub chair: bool,
    pub challenger: String, pub backed: bool, pub owes: i32, pub since: i32,
}

impl Member {
    pub fn title(&self) -> String { format!("{} {}", if self.senate { "Senator" } else { "Rep." }, self.name) }
}

/// Congress moves, one a month: (label, what it does).
pub const CONGRESS_MOVES: &[(&str, &str)] = &[
    ("Court", "Briefings, dinners, a favor for a constituent. Mood +8."),
    ("Dig for dirt", "Find out what they are hiding. They may notice."),
    ("Lean on them", "Use what you know. They will vote your way, and resent it."),
    ("Leak it", "End their career. It may be traced to you."),
    ("Back the challenger", "Quiet help for whoever runs against them next."),
];

fn slug(name: &str) -> String { name.to_lowercase().replace(' ', "_") }

impl Game {
    pub(super) fn new_congress() -> Vec<Member> {
        MEMBERS.iter().enumerate().map(|(i, m)| Member {
            id: slug(m.name), name: m.name.into(), senate: m.senate, party: if m.civic { Party::Civic } else { Party::Unity },
            state: m.state.into(), role: m.role.into(), mood: m.mood, clout: m.clout, term: m.term, donor: m.donor.into(),
            secret: if m.secret.is_empty() { None } else { Some(m.secret.into()) }, known: false,
            committee: m.committee, chair: m.chair, challenger: CHALLENGERS[i % CHALLENGERS.len()].into(), backed: false, owes: 0, since: 0,
        }).collect()
    }

    pub fn chair_name(&self) -> String {
        self.congress.iter().find(|m| m.chair).map_or("the committee chair".into(), |m| m.title())
    }

    /// Average mood of the oversight committee.
    pub fn committee_mood(&self) -> i32 {
        let c: Vec<i32> = self.congress.iter().filter(|m| m.committee).map(|m| m.mood * m.clout).collect();
        let w: i32 = self.congress.iter().filter(|m| m.committee).map(|m| m.clout).sum();
        if w == 0 { 0 } else { c.iter().sum::<i32>() / w }
    }

    pub fn congress_block(&self, i: usize, act: usize) -> Option<String> {
        let m = self.congress.get(i)?;
        if self.cmoved == self.turn { return Some("You already worked Congress this month.".into()); }
        match act {
            0 if m.mood >= 80 => Some("They could not like you more.".into()),
            1 if m.known && m.secret.is_none() => Some("You already know they are clean.".into()),
            1 if m.known => Some("You already know their secret.".into()),
            2 | 3 if !m.known => Some("You need dirt on them first.".into()),
            2 | 3 if m.secret.is_none() => Some("They are clean. There is nothing to use.".into()),
            2 if m.owes > 0 && m.mood >= 40 => Some("They are already in your pocket.".into()),
            4 if m.backed => Some("You are already backing their challenger.".into()),
            4 if m.term - self.turn > 9 || m.term > TERM => Some("Their seat is not up soon.".into()),
            _ => None,
        }
    }

    /// One Congress move a month on member `i`.
    pub fn congress_move(&mut self, i: usize, act: usize) -> Result<String, String> {
        self.busy()?;
        if i >= self.congress.len() || act >= CONGRESS_MOVES.len() { return Err("No such move.".into()); }
        if let Some(b) = self.congress_block(i, act) { return Err(b); }
        self.cmoved = self.turn;
        let who = self.congress[i].title();
        let out = match act {
            0 => {
                let same = self.congress[i].party == self.president.party;
                self.congress[i].mood += if same { 10 } else { 7 };
                format!("{} enjoys the briefing and the dinner after.", who)
            }
            1 => {
                let gauge = self.team_ready(4);
                let p = 45 + if gauge { 15 } else { 0 } + self.power / 5;
                let found = self.rng.pct(p);
                let noticed = self.rng.pct(15 + 5 * self.checks[IG]);
                let mut t = if !found { format!("Gauge comes back with nothing on {}. Yet.", who) }
                    else if let Some(s) = self.congress[i].secret.clone() { self.congress[i].known = true; self.method += 5; format!("Gauge finds it: {}. The file is in your safe.", s) }
                    else { self.congress[i].known = true; format!("{} is clean. Genuinely clean.", who) };
                if noticed {
                    self.congress[i].mood -= 25; self.exposure += 4;
                    self.add_evidence(&format!("Surveillance of {}", who), 6);
                    self.news(1, &format!("{} accuses NIA of spying on Congress", who), "The agency denies it.");
                    t.push_str(" And they noticed.");
                }
                t
            }
            2 => {
                let m = &mut self.congress[i];
                m.mood = m.mood.max(40); m.owes += 1;
                self.method += 10; self.power += 2;
                if self.rng.pct(15) { self.scandal(&format!("Blackmailing {}", who)); format!("{} folds, then calls a reporter.", who) }
                else { format!("{} reads the file twice and asks what you need.", who) }
            }
            3 => {
                let secret = self.congress[i].secret.clone().unwrap_or_else(|| "nothing much".into());
                self.method += 8; self.exposure += 3;
                let party = self.congress[i].party;
                for m in self.congress.iter_mut().filter(|m| m.party == party) { m.mood -= 6; }
                let traced = self.rng.pct(25);
                self.oust(i, &format!("resigned after it came out that {}", secret));
                if traced { self.scandal(&format!("Leaking dirt on {}", who)); }
                format!("{} resigns within the week.{}", who, if traced { " The leak is traced back to the NIA." } else { "" })
            }
            _ => {
                self.congress[i].backed = true; self.method += 5;
                let ch = self.congress[i].challenger.clone();
                if self.rng.pct(15) { self.congress[i].mood -= 30; format!("Money and oppo research reach {}. {} finds out.", ch, who) }
                else { format!("Money and oppo research reach {}, through three cutouts.", ch) }
            }
        };
        self.clamp_all();
        self.log(&out, if act <= 1 { "note" } else { "dirty" });
        Ok(out)
    }

    /// A member leaves Congress; whoever ran against them takes the seat.
    pub(super) fn oust(&mut self, i: usize, why: &str) {
        let old = self.congress[i].clone();
        self.former.push((old.title(), why.to_string(), self.turn));
        self.news(0, &format!("{} {}", old.title(), why), &format!("{} is expected to take the seat.", old.challenger));
        let k = self.rng.idx(CHALLENGERS.len());
        let next_ch = CHALLENGERS[(k + i) % CHALLENGERS.len()].to_string();
        let secret = if self.rng.chance(0.5) { Some(SECRETS[self.rng.idx(SECRETS.len())].to_string()) } else { None };
        let mood = if old.backed { 45 } else { self.rng.range(-25, 20) };
        let term = if old.senate { old.term + 36 } else { old.term + 12 };
        let m = &mut self.congress[i];
        m.id = slug(&old.challenger); m.name = old.challenger.clone(); m.party = old.party.other();
        m.mood = mood; m.owes = if old.backed { 1 } else { 0 }; m.secret = secret; m.known = false;
        m.backed = false; m.challenger = next_ch; m.since = self.turn; m.term = term;
        if old.chair { self.log(&format!("{} now chairs the Oversight Committee.", self.congress[i].title()), "note"); }
    }

    /// Congressional elections in an election month.
    pub(super) fn congress_elections(&mut self, reports: &mut Vec<Report>) {
        let turn = self.turn;
        for i in 0..self.congress.len() {
            if self.congress[i].term != turn { continue; }
            let m = self.congress[i].clone();
            let tide = if m.party == self.president.party { self.president.approval - 50 } else { 50 - self.president.approval };
            let p = (60 + tide / 2 - if m.backed { 25 } else { 0 }).clamp(15, 90);
            if self.rng.pct(p) {
                self.congress[i].term += if m.senate { 36 } else { 12 };
                if m.backed { self.congress[i].mood -= 10; }
                self.congress[i].backed = false;
                reports.push(Report { title: format!("{} re-elected", m.title()), good: m.mood >= 0, text: format!("{} beats {} in {}.", m.name, m.challenger, m.state) });
            } else {
                let ch = m.challenger.clone();
                self.oust(i, &format!("loses {} to {}", m.state, ch));
                reports.push(Report { title: format!("{} defeated", m.title()), good: m.mood < 0, text: format!("{} takes the seat{}.", ch, if m.backed { ", and knows who helped" } else { "" }) });
            }
        }
    }

    /// The friendliest committee member becomes chair (after the power move).
    pub(super) fn seat_friendly_chair(&mut self) {
        let best = (0..self.congress.len()).filter(|&i| self.congress[i].committee).max_by_key(|&i| self.congress[i].mood);
        if let Some(b) = best {
            for m in &mut self.congress { if m.chair { m.chair = false; m.role = "Oversight Committee".into(); } }
            self.congress[b].chair = true; self.congress[b].role = "Chair, Oversight Committee".into();
        }
    }
}
