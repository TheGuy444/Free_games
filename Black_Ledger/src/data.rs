//! Static game content: nations, teams, operations, the cover-up ladder.
//! Everything here is fictional. `{n}` in a brief is replaced by the nation name.

pub struct NationDef {
    pub id: &'static str,
    pub name: &'static str,
    pub c: i32,
    pub r: i32,
    pub size: f32,
    pub stab: i32,
    pub align: i32,
    pub host: i32,
    pub threat: i32,
    pub note: &'static str,
    pub ops: &'static [&'static str],
}

pub const NATIONS: &[NationDef] = &[
    NationDef { id: "halvar", name: "Halvar", c: 5, r: 2, size: 3.2, stab: 80, align: 60, host: 5, threat: 0, note: "Old ally. Trusts us, mostly.", ops: &["courier", "cyber", "banker", "defector"] },
    NationDef { id: "corvel", name: "Corvel", c: 10, r: 3, size: 2.3, stab: 85, align: 20, host: 10, threat: 1, note: "Discreet banks, discreet everything.", ops: &["banker", "defector", "cyber", "courier"] },
    NationDef { id: "belomir", name: "Belomir", c: 16, r: 2, size: 3.0, stab: 55, align: -40, host: 40, threat: 1, note: "Rival-bloc satellite with a restless public.", ops: &["defector", "election", "cyber", "minister"] },
    NationDef { id: "sovra", name: "Sovran Union", c: 22, r: 3, size: 3.6, stab: 70, align: -80, host: 60, threat: 2, note: "Home of the Eastern Directorate.", ops: &["defector", "cyber", "minister", "prolif"] },
    NationDef { id: "lusaine", name: "Lusaine", c: 2, r: 7, size: 2.2, stab: 75, align: 30, host: 5, threat: 0, note: "Young democracy with a loud press.", ops: &["election", "courier", "cyber"] },
    NationDef { id: "kestria", name: "Kestria", c: 7, r: 6, size: 2.6, stab: 40, align: 0, host: 20, threat: 2, note: "A republic one bad week from a coup.", ops: &["coup", "election", "minister", "hostage"] },
    NationDef { id: "iskand", name: "Iskand", c: 14, r: 6, size: 2.6, stab: 60, align: -30, host: 35, threat: 3, note: "Quietly building something it should not.", ops: &["prolif", "minister", "courier", "shipment"] },
    NationDef { id: "varkesh", name: "Varkesh", c: 19, r: 7, size: 2.8, stab: 65, align: -10, host: 25, threat: 1, note: "Oil money and a court full of factions.", ops: &["minister", "prolif", "banker", "coup"] },
    NationDef { id: "tamesh", name: "Tamesh", c: 12, r: 9, size: 2.8, stab: 35, align: 10, host: 30, threat: 3, note: "Desert borders nobody controls.", ops: &["bombmaker", "hostage", "courier", "banker"] },
    NationDef { id: "ombara", name: "Ombara", c: 6, r: 10, size: 2.8, stab: 30, align: -10, host: 15, threat: 2, note: "Civil war in its fourth year.", ops: &["rebels", "hostage", "shipment", "coup"] },
    NationDef { id: "marrow", name: "Marrow Coast", c: 17, r: 11, size: 2.4, stab: 45, align: 0, host: 10, threat: 1, note: "Ports that ask no questions.", ops: &["shipment", "rebels", "hostage", "bombmaker"] },
    NationDef { id: "sundara", name: "Sundara", c: 23, r: 10, size: 2.1, stab: 60, align: 15, host: 10, threat: 1, note: "An archipelago on the main shipping lane.", ops: &["shipment", "hostage", "bombmaker"] },
];

pub struct TeamDef {
    pub id: &'static str,
    pub name: &'static str,
    pub leader: &'static str,
    pub spec: &'static str,
    pub skill: i32,
    pub morale: i32,
    pub consc: i32,
}

pub const TEAMS: &[TeamDef] = &[
    TeamDef { id: "lantern", name: "Lantern", leader: "Cole Marsh", spec: "direct", skill: 4, morale: 4, consc: 2 },
    TeamDef { id: "kestrel", name: "Kestrel", leader: "Ana Ruiz", spec: "extraction", skill: 3, morale: 4, consc: 4 },
    TeamDef { id: "wire", name: "Wire", leader: "Dev Sato", spec: "cyber", skill: 4, morale: 3, consc: 3 },
    TeamDef { id: "chorus", name: "Chorus", leader: "Lena Fischer", spec: "influence", skill: 3, morale: 4, consc: 5 },
    TeamDef { id: "gauge", name: "Gauge", leader: "Omar Haddad", spec: "surveillance", skill: 3, morale: 3, consc: 1 },
    TeamDef { id: "harrow", name: "Harrow", leader: "Viktor Lund", spec: "direct", skill: 3, morale: 3, consc: 3 },
    TeamDef { id: "quill", name: "Quill", leader: "Sana Iqbal", spec: "influence", skill: 3, morale: 4, consc: 3 },
];

pub fn spec_name(s: &str) -> &'static str {
    match s {
        "direct" => "Direct action",
        "extraction" => "Extraction",
        "cyber" => "Cyber",
        "influence" => "Influence",
        _ => "Surveillance",
    }
}

pub struct OpDef {
    pub id: &'static str,
    pub name: &'static str,
    pub spec: &'static str,
    pub base: i32,
    pub cost: i32,
    pub dur: i32,
    pub brief: &'static str,
    pub clean: &'static str,
    pub dirty: &'static str,
    pub bonus: i32,
    pub exp: i32,
    pub win: &'static str,
    pub dwin: &'static str,
    pub fail: &'static str,
}

pub const OPS: &[OpDef] = &[
    OpDef { id: "hostage", name: "Hostage rescue", spec: "extraction", base: 45, cost: 25, dur: 1,
        brief: "Militants in {n} hold two aid workers from home and want a prisoner released.",
        clean: "Negotiate through a neutral intermediary", dirty: "Storm the compound, no restraint", bonus: 25, exp: 10,
        win: "Both aid workers are home.", dwin: "Both aid workers are home. Eleven people died in the compound; four were not militants.", fail: "The talks collapsed and the hostages were moved." },
    OpDef { id: "prolif", name: "Stop the enrichment program", spec: "cyber", base: 38, cost: 35, dur: 2,
        brief: "{n} is weeks from weapons-grade material.",
        clean: "Hand the evidence to inspectors", dirty: "Sabotage the plant during a shift change", bonus: 25, exp: 14,
        win: "Inspectors froze the program.", dwin: "The plant is rubble. So are thirty engineers.", fail: "The program moved underground." },
    OpDef { id: "election", name: "An election in the balance", spec: "influence", base: 48, cost: 20, dur: 2,
        brief: "A rival-backed candidate leads the polls in {n}.",
        clean: "Fund independent monitors and press", dirty: "Buy the count", bonus: 25, exp: 12,
        win: "A clean vote. The moderate won narrowly.", dwin: "Our candidate won by a margin nobody believes.", fail: "The rival-backed candidate won." },
    OpDef { id: "courier", name: "A captured courier", spec: "surveillance", base: 52, cost: 10, dur: 1,
        brief: "Partner police in {n} hold a courier for a rival network.",
        clean: "Standard debrief with counsel present", dirty: "Move him to an off-book site", bonus: 20, exp: 12,
        win: "He gave us two safehouses.", dwin: "He gave us everything, and some things he made up to make it stop.", fail: "He said nothing useful." },
    OpDef { id: "coup", name: "A general calls", spec: "direct", base: 38, cost: 30, dur: 2,
        brief: "A general in {n} says the government is about to fall to the rival bloc and asks for help.",
        clean: "Back the lawful opposition instead", dirty: "Arm the coup", bonus: 30, exp: 18,
        win: "The opposition forced early elections.", dwin: "Tanks in the capital by morning. The general sends his thanks.", fail: "Nothing changed, except who knows we were asked." },
    OpDef { id: "bombmaker", name: "Bomb-maker located", spec: "direct", base: 48, cost: 20, dur: 1,
        brief: "A bomb-maker linked to two attacks is hiding in {n}.",
        clean: "Arrest him with partner police", dirty: "Strike now, despite civilians nearby", bonus: 30, exp: 16,
        win: "He is in custody and talking.", dwin: "He is dead. So are six others at the house.", fail: "He slipped out the night before." },
    OpDef { id: "defector", name: "A rival officer wants out", spec: "extraction", base: 45, cost: 20, dur: 1,
        brief: "An Eastern Directorate officer in {n} offers files in exchange for asylum.",
        clean: "Bring him in through the embassy", dirty: "Promise asylum, squeeze him, cut him loose", bonus: 20, exp: 8,
        win: "He is safe and the files are real.", dwin: "We got the files. He was found in a river a month later.", fail: "The rival service got to him first." },
    OpDef { id: "cyber", name: "A hacking cell", spec: "cyber", base: 50, cost: 20, dur: 1,
        brief: "A rival hacking cell runs out of servers in {n}.",
        clean: "Patch, attribute and name them publicly", dirty: "Wipe their servers and everything sharing them", bonus: 25, exp: 10,
        win: "They are named and offline.", dwin: "The cell is gone. So is a regional hospital's patient system.", fail: "They saw us coming and moved." },
    OpDef { id: "shipment", name: "Arms shipment at sea", spec: "direct", base: 50, cost: 20, dur: 1,
        brief: "A freighter off {n} is carrying rifles to militias.",
        clean: "Tip off the coast guard", dirty: "Sink it quietly", bonus: 25, exp: 12,
        win: "The coast guard seized the cargo.", dwin: "The freighter went down with its cargo and a crew of nineteen.", fail: "The ship made port." },
    OpDef { id: "banker", name: "The money behind the cells", spec: "surveillance", base: 50, cost: 15, dur: 2,
        brief: "A private banker in {n} moves money for militant networks.",
        clean: "Freeze accounts through a treaty request", dirty: "Blackmail the banker", bonus: 25, exp: 10,
        win: "Accounts frozen in three countries.", dwin: "The banker works for us now. He has a family he would like to keep.", fail: "The money moved before the freeze." },
    OpDef { id: "rebels", name: "Rebels ask for help", spec: "influence", base: 45, cost: 25, dur: 2,
        brief: "Rebels in {n} are fighting a rival-backed government.",
        clean: "Send medical aid and advisers", dirty: "Ship rifles, no questions asked", bonus: 25, exp: 14,
        win: "The rebels held their ground and talks have started.", dwin: "The rebels are winning. Some of the rifles turned up at a massacre.", fail: "The rebel line broke." },
    OpDef { id: "minister", name: "The minister who funds militias", spec: "direct", base: 40, cost: 30, dur: 2,
        brief: "A minister in {n} bankrolls militias across the region.",
        clean: "Leak his dealings to his rivals at home", dirty: "Arrange a car accident", bonus: 30, exp: 20,
        win: "He resigned in disgrace.", dwin: "The minister died in a car crash. Nobody believes it was an accident.", fail: "He survived the scandal and knows who started it." },
];

pub fn op_index(id: &str) -> usize {
    OPS.iter().position(|o| o.id == id).expect("unknown op id")
}

/// Reporter name and paper (index into OUTLETS).
pub const REPORTERS: &[(&str, usize)] = &[
    ("Mara Ellison", 0),
    ("Tomas Reyne", 1),
    ("Ines Calloway", 1),
    ("Pell Adeyemi", 0),
];

/// The three papers of the news cycle: name and slant.
pub const OUTLETS: &[(&str, &str)] = &[
    ("The Arden Courier", "Centrist daily of record"),
    ("The Capital Record", "Opposition paper, loves a scandal"),
    ("The Patriot Herald", "Friendly to the Unity Party"),
    ("The Global Wire", "Wire service. The world beyond Arden"),
];
pub const WIRE: usize = 3;

pub const CHECKS: &[(&str, &str)] = &[
    ("Oversight Committee", "Holds hearings after scandals. Can fire you when its patience runs out."),
    ("Inspector General", "Can catch any dirty operation and leak it. Can have you indicted."),
    ("Warrant Court", "Red tape. Every dirty operation costs more paperwork and money."),
    ("Press Shield Law", "Protects reporters. Dark cover-up moves are less likely to work."),
];
pub const OVERSIGHT: usize = 0;
pub const IG: usize = 1;
pub const WARRANT: usize = 2;
pub const SHIELD: usize = 3;

/// Starting check strengths for easy, medium, hard.
pub const DIFFICULTY: &[(&str, [i32; 4])] = &[
    ("Easy", [1, 0, 1, 0]),
    ("Medium", [2, 1, 2, 1]),
    ("Hard", [3, 3, 3, 2]),
];

pub const AGENDAS: &[(&str, &str)] = &[
    ("The Patriot", "Leave the world safer: world security 70 or higher at the end."),
    ("The Kingmaker", "Become untouchable: personal power 70 or higher at the end."),
    ("The Reformer", "Prove it can be done clean: every check still standing and your method by the book."),
];

pub struct Move {
    pub label: &'static str,
    pub desc: &'static str,
    pub cost: i32,
    pub capital: i32,
    pub files: i32,
    pub favor: i32,
    pub risk: i32,
    pub check: Option<usize>,
    pub ruth: i32,
}

/// Power moves: countermeasures against the checks and ways to build your own power.
pub const MOVES: &[Move] = &[
    Move { label: "Seat a friendly committee chair", desc: "A file in the right hands, a vacancy in the right seat.", cost: 0, capital: 2, files: 1, favor: 0, risk: 25, check: Some(OVERSIGHT), ruth: 10 },
    Move { label: "Get the President to fire the Inspector General", desc: "Needs a Unity President who likes you.", cost: 0, capital: 2, files: 0, favor: 60, risk: 35, check: Some(IG), ruth: 12 },
    Move { label: "Emergency surveillance order", desc: "A standing order that skips the Warrant Court.", cost: 30, capital: 0, files: 0, favor: 50, risk: 30, check: Some(WARRANT), ruth: 12 },
    Move { label: "Lean on publishers", desc: "Owners have tax returns. Shield laws have sponsors.", cost: 20, capital: 0, files: 1, favor: 0, risk: 30, check: Some(SHIELD), ruth: 12 },
    Move { label: "Collect files on Congress", desc: "One new file of leverage.", cost: 20, capital: 0, files: 0, favor: 0, risk: 30, check: None, ruth: 10 },
    Move { label: "Open a black budget", desc: "15 extra budget every month, off the books.", cost: 0, capital: 1, files: 0, favor: 0, risk: 30, check: None, ruth: 8 },
    Move { label: "Plant loyalists in the agency", desc: "Power up. Teams lose some of their conscience.", cost: 25, capital: 0, files: 0, favor: 0, risk: 15, check: None, ruth: 6 },
];

pub const UNITY_NAMES: &[&str] = &["Victor Kane", "Roland Price", "Dale Strand"];
pub const CIVIC_NAMES: &[&str] = &["Claire Adair", "Nadia Ferro", "Owen Lark"];

pub struct Rung {
    pub label: &'static str,
    pub desc: &'static str,
    pub odds: i32,
    pub cut: i32,
    pub ruth: i32,
    pub cost: i32,
    pub capital: i32,
    pub intel: bool,
    pub kill: bool,
    pub team: bool,
}

/// The cover-up ladder. Rung 0 (come clean) is always open; the rest unlock one at a time.
pub const RUNGS: &[Rung] = &[
    Rung { label: "Come clean", desc: "Confirm the core facts before they print. Take a smaller hit now.", odds: 100, cut: 0, ruth: -15, cost: 0, capital: 0, intel: false, kill: false, team: false },
    Rung { label: "Stonewall", desc: "No comment. Classify the files.", odds: 75, cut: 12, ruth: 0, cost: 0, capital: 0, intel: false, kill: false, team: false },
    Rung { label: "Feed editors a bigger story", desc: "Hand a rival desk a juicier scoop.", odds: 62, cut: 24, ruth: 3, cost: 15, capital: 0, intel: false, kill: false, team: false },
    Rung { label: "Discredit the reporter", desc: "Leak their past mistakes, and a few that never happened.", odds: 60, cut: 35, ruth: 8, cost: 0, capital: 0, intel: false, kill: false, team: false },
    Rung { label: "Surveil the reporter", desc: "Phones, mail, sources. Makes the next move land harder.", odds: 66, cut: 18, ruth: 12, cost: 0, capital: 0, intel: true, kill: false, team: false },
    Rung { label: "Pressure sources and publisher", desc: "Visits, audits, a quiet word with the owner.", odds: 55, cut: 50, ruth: 16, cost: 0, capital: 1, intel: false, kill: false, team: false },
    Rung { label: "Frame the reporter", desc: "Plant evidence. Arrange charges.", odds: 50, cut: 0, ruth: 25, cost: 20, capital: 0, intel: false, kill: true, team: false },
    Rung { label: "Make it go away for good", desc: "Needs a team that will not ask questions.", odds: 60, cut: 0, ruth: 40, cost: 0, capital: 0, intel: false, kill: true, team: true },
];

pub const MONTHS: &[&str] = &["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub const TERM: i32 = 36;
/// Months between presidential elections.
pub const PRES_TERM: i32 = 12;

/// Each nation's head of state, indexed like NATIONS: (title, name).
pub const LEADERS: &[(&str, &str)] = &[
    ("Prime Minister", "Ingrid Solberg"),
    ("Chancellor", "Matthias Reul"),
    ("President", "Dragan Vesk"),
    ("First Secretary", "Arkady Morev"),
    ("President", "Celine Dufort"),
    ("President", "Tomas Varga"),
    ("Supreme Guide", "Rahim Daryan"),
    ("Emir", "Faisal al-Kader"),
    ("Colonel", "Idris Mekka"),
    ("President-for-Life", "Joseph Mbeki-Lu"),
    ("Governor-General", "Paolo Serrat"),
    ("Prime Minister", "Lien Arasaki"),
];

pub const FIRST: &[&str] = &["Anton", "Mira", "Teodor", "Sabine", "Karim", "Leila", "Viktor", "Nadia", "Emil", "Yara", "Oskar", "Inez", "Bruno", "Talia"];
pub const LAST: &[&str] = &["Halloran", "Petrak", "Osei", "Varn", "Delacroix", "Brandt", "Kovac", "Amari", "Lindqvist", "Sorel", "Maddox", "Renko", "Castell", "Ivers"];

/// Who you can put in power after a regime change or a rigged vote.
pub struct Archetype {
    pub id: &'static str,
    pub title: &'static str,
    pub pitch: &'static str,
    pub align: i32,
    pub stab: i32,
}

pub const ARCHETYPES: &[Archetype] = &[
    Archetype { id: "general", title: "General", pitch: "The army's man. Obedient, brutal, keeps order.", align: 35, stab: 15 },
    Archetype { id: "reformer", title: "Reformer", pitch: "A popular democrat. Clean hands, a mind of her own.", align: 15, stab: -5 },
    Archetype { id: "tycoon", title: "Tycoon", pitch: "A rich man who can be bought, and stays bought while you pay.", align: 25, stab: 0 },
];

/// The three ways to run each grand operation: (choice label, base odds, exposure, dirtiness 0..2).
pub const REMOVE_METHODS: &[(&str, i32, i32, i32)] = &[
    ("Bring them down by the book: fund the opposition, the courts and the press.", 30, 6, 0),
    ("Back a palace coup by the army.", 48, 16, 1),
    ("Have them killed, and make it look natural.", 58, 26, 2),
];
pub const RIG_METHODS: &[(&str, i32, i32, i32)] = &[
    ("Fund monitors and a free press, and let the voters decide.", 42, 4, 0),
    ("Flood their feeds with forged scandals.", 54, 12, 1),
    ("Buy the count.", 64, 20, 2),
];

pub const REMOVE_COST: i32 = 60;
pub const RIG_COST: i32 = 40;

/// Headlines that follow an operation a month or three later: (op id, after a clean win, after a dirty win, after a failure).
/// Each is (headline, body); `{n}` is the nation.
pub const FOLLOWUPS: &[(&str, (&str, &str), (&str, &str), (&str, &str))] = &[
    ("hostage", ("Freed aid workers return to {n} to reopen their clinic", "\u{201c}We are not afraid,\u{201d} one says."),
        ("Families of the compound dead sue in {n}", "Lawyers say four victims were cooks and a child."),
        ("Hostages paraded on video in {n}", "The militants raise their demands.")),
    ("prolif", ("Inspectors confirm {n} program frozen", "Satellite images show the plant idle."),
        ("Mourning in {n} for the plant's engineers", "Crowds chant against Arden at the funerals."),
        ("{n} enrichment now underground, experts warn", "A new site is believed to be under a mountain.")),
    ("election", ("{n}'s new government sworn in peacefully", "Observers praise a clean transfer of power."),
        ("Protests over {n}'s disputed vote enter second week", "Opposition supporters camp outside the election commission."),
        ("Rival-backed president of {n} invites Sovran advisers", "The first flight lands within the week.")),
    ("courier", ("Two arrests in {n} after tip from abroad", "Police thank \u{201c}foreign partners.\u{201d}"),
        ("Rights group asks where {n} courier went", "His lawyer says he vanished from police custody."),
        ("Courier released in {n}, returns to old network", "Police say there was not enough to hold him.")),
    ("coup", ("{n} heads to early elections", "The opposition promises reform."),
        ("{n} junta postpones elections indefinitely", "The general cites \u{201c}foreign threats.\u{201d}"),
        ("{n} government purges army officers", "Dozens arrested in pre-dawn raids.")),
    ("bombmaker", ("Bomb-maker's trial opens in {n}", "Prosecutors say he built devices for three attacks."),
        ("Funeral for six killed in {n} strike", "Relatives say none of them were militants."),
        ("Bomb-maker's associates strike again in {n}", "A market blast kills nine.")),
    ("defector", ("Defector's files expose Directorate network", "Three Sovran diplomats are expelled from Halvar."),
        ("Body pulled from river in {n} identified", "Police name a former Sovran intelligence officer."),
        ("Directorate officer hanged for treason", "Sovran state media show the trial.")),
    ("cyber", ("Hacking group named by Arden goes quiet", "Security firms report a drop in attacks."),
        ("{n} hospital still offline after cyberattack", "Surgeries are postponed for a third week."),
        ("New wave of cyberattacks traced to {n}", "Banks in three countries report breaches.")),
    ("shipment", ("Seized rifles shown to press in {n}", "The coast guard parades the cargo."),
        ("Freighter crew's families demand answers", "Nineteen sailors are still listed as missing."),
        ("Militias in {n} show off new rifles", "Fighting flares near the border.")),
    ("banker", ("Frozen accounts starve militant networks", "Payments to fighters reportedly late."),
        ("Banker's sudden generosity puzzles {n}", "He has started funding Arden-friendly charities."),
        ("Militant money flows again through {n}", "Investigators say the network simply moved banks.")),
    ("rebels", ("Ceasefire talks begin in {n}", "Both sides send delegations."),
        ("Rifles from abroad found at {n} massacre site", "Serial numbers point to a foreign supplier."),
        ("{n} government retakes rebel stronghold", "Thousands flee toward the border.")),
    ("minister", ("{n} minister's successor cuts militia funding", "Officials promise a new start."),
        ("Thousands mourn {n} minister, blame foreign hand", "His party vows revenge."),
        ("{n} minister survives scandal, names Arden as plotter", "He demands an apology.")),
];

/// World headlines, picked by a nation's condition. `{n}` is the nation.
pub const WORLD_UNREST: &[&str] = &["Protests spread to the capital of {n}", "Curfew declared in {n}", "General strike shuts down {n}", "{n} cabinet resigns amid unrest"];
pub const WORLD_THREAT: &[&str] = &["Militants claim attack in {n}", "Border clashes reported in {n}", "Car bomb in {n} kills twelve", "{n} declares state of emergency"];
pub const WORLD_RIVAL: &[&str] = &["{n} hosts Sovran warships", "{n} expels Arden journalists", "{n} signs pipeline deal with Sovra", "Sovran advisers seen in {n}'s ministries"];
pub const WORLD_ALLY: &[&str] = &["{n} and Arden sign defense pact", "Arden trade mission welcomed in {n}", "{n} joins Arden-led naval patrols", "{n} buys Arden fighter jets"];
pub const WORLD_CALM: &[&str] = &["{n} wins the regional football cup", "Drought hits {n} harvest", "{n} central bank raises rates", "Film festival opens in {n}", "{n} announces high-speed rail line", "Record tourist season in {n}", "Floods in {n} displace thousands", "{n} elects first woman mayor of the capital"];
pub const HOME_NEWS: &[(&str, &str)] = &[
    ("Congress deadlocked on defense budget", "Both parties blame each other."),
    ("Unemployment falls for third month", "The White House claims credit."),
    ("Heat wave grips the capital", "Officials urge residents to stay indoors."),
    ("Supreme Court to hear surveillance case", "Civil liberties groups say the ruling could reshape intelligence work."),
    ("Former NIA officers publish open letter", "They warn the agency is being politicized."),
    ("Poll: Ardenites split on foreign interventions", "Younger voters are most skeptical."),
];

/// A member of Congress at the start of the game.
pub struct MemberDef {
    pub name: &'static str,
    pub senate: bool,
    /// true: Civic Party, false: Unity Party.
    pub civic: bool,
    pub state: &'static str,
    pub role: &'static str,
    /// Attitude toward you, -100 to 100.
    pub mood: i32,
    /// Influence, 1 to 3.
    pub clout: i32,
    /// The month their seat is next up for election. Past 36 means not during your term.
    pub term: i32,
    pub donor: &'static str,
    /// What they are hiding, if anything.
    pub secret: &'static str,
    pub committee: bool,
    pub chair: bool,
}

pub const MEMBERS: &[MemberDef] = &[
    MemberDef { name: "Ruth Okonjo", senate: true, civic: true, state: "North Arden", role: "Chair, Oversight Committee", mood: -10, clout: 3, term: 24, donor: "small donors", secret: "", committee: true, chair: true },
    MemberDef { name: "Walt Hollis", senate: true, civic: false, state: "Pine Coast", role: "Oversight Committee", mood: 10, clout: 2, term: 12, donor: "defense contractors", secret: "friends in the police buried his son's arrests", committee: true, chair: false },
    MemberDef { name: "Priya Raman", senate: false, civic: true, state: "Harbor 4th", role: "Oversight Committee", mood: -30, clout: 2, term: 12, donor: "tech money", secret: "", committee: true, chair: false },
    MemberDef { name: "Tom Briar", senate: false, civic: true, state: "Mill Valley 3rd", role: "Oversight Committee", mood: -15, clout: 1, term: 12, donor: "the unions", secret: "he padded his campaign expenses for years", committee: true, chair: false },
    MemberDef { name: "Gideon Ames", senate: true, civic: false, state: "Red Mesa", role: "Appropriations Committee", mood: 20, clout: 2, term: 24, donor: "big oil", secret: "oil money paid him to kill a pipeline spill report", committee: false, chair: false },
    MemberDef { name: "Dell Fortune", senate: false, civic: false, state: "Gulf 2nd", role: "Energy Committee", mood: 30, clout: 1, term: 12, donor: "big oil", secret: "a shell company of his owns his opponent's debts", committee: false, chair: false },
    MemberDef { name: "Marcus Teague", senate: true, civic: true, state: "Lakeshore", role: "Intelligence Committee", mood: 0, clout: 3, term: 48, donor: "the unions", secret: "an affair with a defense lobbyist", committee: false, chair: false },
    MemberDef { name: "Evelyn Shaw", senate: true, civic: false, state: "Capital District", role: "Majority Leader", mood: 15, clout: 3, term: 48, donor: "the banks", secret: "a gambling debt quietly paid by a Sovran-linked bank", committee: false, chair: false },
    MemberDef { name: "Nora Quint", senate: false, civic: false, state: "Prairie 1st", role: "Armed Services Committee", mood: 25, clout: 1, term: 24, donor: "defense contractors", secret: "", committee: false, chair: false },
    MemberDef { name: "Caleb Ortiz", senate: true, civic: true, state: "Sun Valley", role: "Judiciary Committee", mood: -20, clout: 2, term: 24, donor: "trial lawyers", secret: "a drunk-driving crash covered up twenty years ago", committee: false, chair: false },
];

pub const CHALLENGERS: &[&str] = &["Dana Whitfield", "Rafael Mendes", "June Okafor", "Colin Hart", "Leah Brandt", "Samuel Ito", "Grace Mbeki", "Owen Pruitt", "Isla Moreno", "Victor Hale", "Ada Lindgren", "Bram Kessler"];
pub const SECRETS: &[&str] = &["a no-show job for their brother-in-law", "stock trades made a day before classified briefings", "a second family in another state", "campaign money spent at a casino", "a ghost-written thesis", "an old arrest for assault, sealed by a friendly judge"];
