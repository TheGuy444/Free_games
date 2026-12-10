//! Pop-up situations: small dilemmas that land on the Director's desk between operations.
//! `{n}` in any text is a random country.

use super::*;

/// What a choice does. Unset fields change nothing.
#[derive(Clone, Copy)]
pub struct Fx {
    pub budget: i32, pub exposure: i32, pub safety: i32, pub power: i32, pub favor: i32, pub patience: i32,
    pub method: i32, pub files: i32, pub align: i32, pub evidence: i32,
    /// Chance in percent that it comes out as a scandal.
    pub risk: i32,
    /// A deed people remember: (good, who, what, weight).
    pub deed: Option<(bool, &'static str, &'static str, i32)>,
    pub text: &'static str,
    pub news: Option<(usize, &'static str, &'static str)>,
    /// A headline one to three months later.
    pub later: Option<(usize, &'static str, &'static str)>,
}
const FX: Fx = Fx { budget: 0, exposure: 0, safety: 0, power: 0, favor: 0, patience: 0, method: 0, files: 0, align: 0, evidence: 0, risk: 0, deed: None, text: "", news: None, later: None };

pub struct Sit { pub title: &'static str, pub speaker: &'static str, pub role: &'static str, pub body: &'static str, pub choices: &'static [(&'static str, Fx)] }

pub const SITUATIONS: &[Sit] = &[
    Sit { title: "A journalist taken in {n}", speaker: "Paul Weir", role: "Station Chief",
        body: "\u{201c}An Arden reporter was snatched outside her hotel in {n}. A local gang, not ideological. They want money.\u{201d}",
        choices: &[
            ("Send a team to get her out (25 budget).", Fx { budget: -25, safety: 2, align: -5, deed: Some((true, "the press corps", "you got a kidnapped reporter out of {n}", 2)), text: "She is home in four days. The press corps is unusually warm toward you.", later: Some((0, "Freed reporter tells her story", "She thanks \u{201c}people I'll never be allowed to name.\u{201d}")), ..FX }),
            ("Pay the ransom quietly (40 budget).", Fx { budget: -40, risk: 20, text: "The money changes hands. She is released on a roadside.", later: Some((WIRE, "Kidnappings for ransom rise in {n}", "Police say gangs believe foreigners pay.")), ..FX }),
            ("Leave it to the local police.", Fx { safety: -2, text: "The police raid goes badly. She survives, barely.", news: Some((1, "Arden reporter wounded in botched {n} rescue", "Colleagues ask why Arden did nothing.")), ..FX }),
        ] },
    Sit { title: "Troops massing near {n}", speaker: "Iris Vance", role: "Head of Security",
        body: "\u{201c}Satellite passes show three armored divisions moving toward {n}'s border. Sovran markings. We have maybe a week.\u{201d}",
        choices: &[
            ("Brief the President at once.", Fx { favor: 8, safety: 2, text: "The President calls Sovra's premier. The divisions slow down.", ..FX }),
            ("Leak the photos to the press to shame them.", Fx { safety: 5, exposure: 5, method: 5, text: "The photos are on every front page. The divisions turn back. Sovra asks how we got them.", news: Some((0, "Satellite images show Sovran armor near {n}", "Officials will not say where the images came from.")), ..FX }),
            ("Sit on it and watch.", Fx { safety: -4, files: 1, text: "You learn a great deal about Sovran logistics. {n} learns about it the hard way.", news: Some((WIRE, "Skirmishes on {n} border", "Both sides accuse each other.")), ..FX }),
        ] },
    Sit { title: "The senator's son", speaker: "Jonah Reed", role: "NIA Press Office",
        body: "\u{201c}Senator Hollis's son was arrested in {n} with a bag of pills and a rented sports car. Hollis sits on the committee. He is asking for help, very quietly.\u{201d}",
        choices: &[
            ("Make the charges go away.", Fx { patience: 10, files: 1, method: 8, risk: 15, text: "The boy is on a plane by morning. Hollis owes you, and you have the paperwork.", ..FX }),
            ("Let the law take its course.", Fx { patience: -5, method: -3, deed: Some((true, "the Justice Department", "you refused to fix a senator's son's arrest", 1)), text: "Hollis will not forget it. Neither will the prosecutors who heard about it.", ..FX }),
        ] },
    Sit { title: "Lights out in the capital", speaker: "Dev Sato", role: "Wire team lead",
        body: "\u{201c}Someone took down a third of Arden's power grid for six hours. The fingerprints point to a cell working out of {n}.\u{201d}",
        choices: &[
            ("Attribute it publicly and impose costs.", Fx { safety: 3, align: -10, favor: 5, text: "The President names {n} on television. Sanctions follow.", news: Some((2, "President blames {n} for blackout", "\u{201c}There will be consequences.\u{201d}")), ..FX }),
            ("Hack back, hard.", Fx { safety: 5, method: 10, align: -15, risk: 20, deed: Some((false, "people in {n}", "you darkened half of {n} in revenge for a blackout", 1)), text: "{n}'s capital goes dark for two days. Hospitals run on generators.", later: Some((WIRE, "Blackout in {n} blamed on foreign hackers", "Two patients died when generators failed.")), ..FX }),
            ("Patch quietly and say nothing.", Fx { safety: -2, text: "The grid is hardened. The public is told it was a squirrel.", ..FX }),
        ] },
    Sit { title: "An old asset in need", speaker: "Paul Weir", role: "Station Chief",
        body: "\u{201c}Kasim ran our best network in {n} for twenty years. Now his wife needs surgery and he has nothing. He's not threatening anything. He's just asking.\u{201d}",
        choices: &[
            ("Pay for the surgery (20 budget).", Fx { budget: -20, deed: Some((true, "your old network in {n}", "you paid for Kasim's wife's surgery", 1)), safety: 1, text: "The surgery goes well. Word gets around among people who matter.", ..FX }),
            ("He was paid for his work. No.", Fx { safety: -1, text: "Kasim stops answering. So do two of his friends.", ..FX }),
        ] },
    Sit { title: "The analyst and the laptop", speaker: "Iris Vance", role: "Head of Security",
        body: "\u{201c}One of our analysts was pulled over drunk last night. There was a classified laptop on the back seat. The local police have it, and so, possibly, does a reporter.\u{201d}",
        choices: &[
            ("Report it properly to the Inspector General.", Fx { exposure: 4, patience: 5, method: -5, text: "A bad week of headlines, and nothing worse.", news: Some((0, "NIA laptop lost in drunk-driving arrest", "The agency says no data was compromised.")), ..FX }),
            ("Retrieve the laptop and bury the arrest.", Fx { method: 8, risk: 25, evidence: 0, text: "The laptop comes back. The arrest record does not exist.", ..FX }),
        ] },
    Sit { title: "Hollywood calls", speaker: "Jonah Reed", role: "NIA Press Office",
        body: "\u{201c}A studio wants to make a film about the agency. They want access, advisers and a tour. In return, we get to read the script.\u{201d}",
        choices: &[
            ("Cooperate and polish the script.", Fx { budget: -5, favor: 4, exposure: -4, text: "The hero is a principled Director who looks a lot like you.", later: Some((2, "Spy thriller tops the box office", "Critics call it \u{201c}agency propaganda with great car chases.\u{201d}")), ..FX }),
            ("Refuse. Nothing good comes of it.", Fx { text: "They make it anyway. The villain is the Director.", later: Some((1, "New spy film paints agency as rogue", "The Director character is \u{201c}not based on anyone.\u{201d}")), ..FX }),
        ] },
    Sit { title: "Siege at the embassy in {n}", speaker: "Paul Weir", role: "Station Chief",
        body: "\u{201c}A crowd has breached the outer wall of our embassy in {n}. Thirty staff inside. The local police are watching and not moving.\u{201d}",
        choices: &[
            ("Negotiate through the local government.", Fx { align: 5, safety: 1, text: "It takes eleven hours. Everyone walks out.", ..FX }),
            ("Send in a team to evacuate by force.", Fx { safety: 2, method: 8, align: -15, risk: 15, text: "The helicopters get everyone out. Three protesters die in the crush.", news: Some((WIRE, "Deaths as Arden evacuates {n} embassy", "Video shows chaos at the gates.")), ..FX }),
            ("Burn the files and hold.", Fx { safety: -2, files: -1, text: "The crowd gets in. They find ashes. Staff are released a day later.", ..FX }),
        ] },
    Sit { title: "A list for sale", speaker: "Iris Vance", role: "Head of Security",
        body: "\u{201c}An arms dealer in {n} is offering a list of everyone who bought from him in five years. Some are militants. Some are governments we sell to.\u{201d}",
        choices: &[
            ("Buy it (30 budget).", Fx { budget: -30, files: 2, safety: 3, text: "The list is worth every cent. Two names are friends of the President.", ..FX }),
            ("Buy it, then arrest him (30 budget).", Fx { budget: -30, files: 1, safety: 4, method: 5, text: "You get the list and he gets a cell. His customers get nervous.", ..FX }),
            ("Hand him to {n}'s police.", Fx { align: 8, deed: Some((true, "the police of {n}", "you handed them an arms dealer", 1)), text: "{n}'s police make the arrest and take the credit.", ..FX }),
        ] },
    Sit { title: "A pet project", speaker: "{chair}", role: "Oversight Committee",
        body: "\u{201c}A word, Director. Senator Ames would very much like a new NIA training center in his home state. He sits on my committee. I'm only passing it along.\u{201d}",
        choices: &[
            ("Build it (25 budget).", Fx { budget: -25, patience: 12, text: "Ames cuts the ribbon. The committee is in a better mood.", ..FX }),
            ("Politely decline.", Fx { patience: -4, method: -2, text: "Ames remembers it at the next budget hearing.", ..FX }),
        ] },
    Sit { title: "Dirt on the Treasury", speaker: "Iris Vance", role: "Head of Security",
        body: "\u{201c}A Treasury auditor came to us, not to the Inspector General. She says the Treasury Secretary has been moving money for a Sovran bank. She has documents.\u{201d}",
        choices: &[
            ("Keep the documents.", Fx { files: 1, power: 3, method: 5, text: "The Treasury Secretary now has a file in your safe.", ..FX }),
            ("Send her to the Inspector General.", Fx { patience: 6, favor: -5, deed: Some((true, "the Treasury auditor", "you sent her whistleblowing to the proper channels", 1)), text: "The Secretary resigns within the month. The President is not pleased to lose him.", news: Some((0, "Treasury Secretary resigns over Sovran bank ties", "The Inspector General's report is damning.")), ..FX }),
        ] },
    Sit { title: "A defector at a party", speaker: "Ana Ruiz", role: "Kestrel team lead",
        body: "\u{201c}A Sovran trade attaché in {n} just whispered to our officer at a reception: he wants out, tonight. He has nothing on him. He says he knows things.\u{201d}",
        choices: &[
            ("Take him tonight.", Fx { safety: 3, align: -5, files: 1, text: "He is on a plane by dawn. Most of what he knows is real.", news: Some((WIRE, "Sovran diplomat missing in {n}", "Sovra accuses Arden of kidnapping.")), ..FX }),
            ("Tell him to wait a month and prove himself.", Fx { text: "He agrees. You never hear from him again.", ..FX }),
        ] },
    Sit { title: "Ugly pictures", speaker: "Iris Vance", role: "Head of Security",
        body: "\u{201c}Photos from a partner prison in {n}, where we sometimes send questions. Prisoners hooded and beaten. A guard has them and wants money.\u{201d}",
        choices: &[
            ("Buy the photos and the guard's silence (35 budget).", Fx { budget: -35, method: 10, risk: 20, deed: Some((false, "prisoners in {n}", "you paid to bury photos of abuse in {n}", 1)), text: "The photos are in your safe. The prison stays open.", ..FX }),
            ("Cut ties with the prison and report it.", Fx { exposure: 6, safety: -2, align: -10, method: -10, deed: Some((true, "rights groups", "you exposed abuse at a partner prison in {n}", 2)), text: "It is a bad month for Arden's image, and a good one for its conscience.", news: Some((0, "Arden cuts ties with {n} prison after abuse report", "Rights groups welcome the move.")), ..FX }),
            ("Ignore it.", Fx { risk: 30, text: "The guard sells the photos to someone else.", later: Some((1, "Photos show abuse at {n} prison used by Arden", "The NIA declined to comment.")), ..FX }),
        ] },
    Sit { title: "An interview request", speaker: "Jonah Reed", role: "NIA Press Office",
        body: "\u{201c}The Arden Courier wants a long interview with you. On the record. They say it's a profile, but their best investigative reporter is the one asking.\u{201d}",
        choices: &[
            ("Do it, and be candid.", Fx { exposure: -6, favor: -2, method: -3, text: "The profile is fair. Some readers like you.", later: Some((0, "The Director: a rare interview", "\u{201c}We do hard things so others don't have to.\u{201d}")), ..FX }),
            ("Do it, and spin everything.", Fx { exposure: 3, risk: 10, text: "You charm the reporter. She notices what you didn't say.", ..FX }),
            ("Decline.", Fx { text: "The profile runs without you. It is called \u{201c}The Invisible Director.\u{201d}", ..FX }),
        ] },
];

impl Game {
    fn sub(&self, t: &str, n: usize) -> String { t.replace("{n}", self.nation_name(n)) }

    /// Maybe queue a situation this month.
    pub(super) fn maybe_situation(&mut self) {
        if !self.rng.chance(0.55) { return; }
        let turn = self.turn;
        let ok: Vec<usize> = (0..SITUATIONS.len()).filter(|&i| self.sit_seen.iter().find(|s| s.0 == i).map_or(true, |s| turn - s.1 >= 10)).collect();
        if ok.is_empty() { return; }
        let i = ok[self.rng.idx(ok.len())];
        self.sit_seen.retain(|s| s.0 != i);
        self.sit_seen.push((i, turn));
        let mut s = Scene::new(SceneId::Situation);
        s.level = i as i32;
        s.nation = self.rng.idx(self.nations.len());
        self.scenes.push_back(s);
    }

    pub(super) fn situation_view(&self, sc: &Scene) -> SceneView {
        let st = &SITUATIONS[sc.level as usize];
        let choices: Vec<String> = st.choices.iter().map(|c| self.sub(c.0, sc.nation)).collect();
        let n = choices.len();
        SceneView { title: self.sub(st.title, sc.nation), speaker: st.speaker.replace("{chair}", &self.chair_name()), role: st.role.into(), body: self.sub(st.body, sc.nation), choices, enabled: vec![true; n] }
    }

    pub(super) fn situation_choose(&mut self, sc: &Scene, c: usize) -> Option<String> {
        let st = &SITUATIONS[sc.level as usize];
        let f = st.choices.get(c)?.1;
        let n = sc.nation;
        self.budget += f.budget; self.exposure += f.exposure; self.safety += f.safety; self.power += f.power;
        self.favor(f.favor); self.patience += f.patience; self.method += f.method; self.files += f.files;
        self.nations[n].align += f.align;
        if f.evidence > 0 { let t = self.sub(st.title, n); self.add_evidence(&t, f.evidence); }
        if let Some((good, who, what, w)) = f.deed { let (who, what) = (self.sub(who, n), self.sub(what, n)); self.remember(good, &who, &what, w); }
        if let Some((o, h, b)) = f.news { let (h, b) = (self.sub(h, n), self.sub(b, n)); self.news(o, &h, &b); }
        if let Some((o, h, b)) = f.later { let (h, b) = (self.sub(h, n), self.sub(b, n)); self.later_news(1, 3, o, &h, &b, 0); }
        let mut out = self.sub(f.text, n);
        if f.risk > 0 && self.rng.pct(f.risk) {
            let t = self.sub(st.title, n);
            self.scandal(&format!("The truth about \u{201c}{}\u{201d}", t.to_lowercase()));
            out.push_str(" Then it leaks.");
        }
        Some(out)
    }
}
