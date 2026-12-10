//! Your shipmates: the two hands who sign on at the Crown dock once you've built a ship of your
//! own, their hunger, the mutiny when it goes unanswered, and the work you can hand them.
//!
//! - **Signing on.** Cast off from a Crown hub in a hull you built and two hands come up the
//!   gangway from the dock. Lose them and the dock makes up the number the next time you cast off.
//! - **Hunger.** Each mate has a belly (`satiety`, 100 = full) that empties over about nine
//!   minutes, faster while they work ashore. Below half they eat what the hold has (see
//!   [`FOODS`]), and in port they eat from hub storage, or from the warehouse at your cove.
//!   Food spoils where it's stowed unless there's salt with it (see `larder.rs`): fish first.
//! - **Mutiny.** Hungry hands grow discontent; starving ones fast. When it boils over they come
//!   aft with cutlasses to take the ship from you. You fight them at the helm: **Space** swings,
//!   **Shift** guards. Watch for a raised blade: guard it and he's left open. Beat them and they
//!   throw down their blades. Lose and they put you over the side in the longboat and sail her
//!   off as pirates.
//! - **Work.** Ashore on an island, **O** sends the hands ashore to gather stones and knap them
//!   into round shot; they bring the shot aboard when you row back. Docked at your cove, the
//!   same order has them cast shot from the warehouse's iron. Otherwise they stay with the ship.

use crate::ai::Ai;
use crate::items::Item;
use crate::ship::{Faction, HullKind};
use crate::skills::Skill;
use crate::terrain::Terrain;
use crate::world::{DockSite, MsgKind, PlayerState, World};
use sg_engine::math::Vec2;

/// Hands who sign on at the Crown dock.
pub const MATES_FROM_DOCK: usize = 2;
pub const SATIETY_MAX: f32 = 100.0;
/// A full belly empties in about nine minutes (900 ticks of 0.6 s).
pub const HUNGER_PER_TICK: f32 = SATIETY_MAX / 900.0;
/// Hard work ashore makes them hungrier.
pub const WORK_HUNGER: f32 = 1.6;
/// A mate eats when his belly drops below this.
pub const EAT_BELOW: f32 = 55.0;
/// Below this a mate is hungry, and grumbles.
pub const HUNGRY: f32 = 20.0;
/// Discontent at which the crew rises (0..100).
pub const MUTINY_AT: f32 = 100.0;

/// What the crew eats, in the order they eat it, and how much each fills a belly. Fish goes
/// off fastest (see `larder.rs`), so it's eaten first and the rations are kept for when the
/// catch runs out. Food added elsewhere (a new catch, say) only needs a line here.
pub const FOODS: [(Item, f32); 3] = [(Item::Fish, 35.0), (Item::Rations, 50.0), (Item::Grain, 20.0)];

/// How much one of `item` fills a mate's belly, if it's food.
pub fn food_value(item: Item) -> Option<f32> {
    FOODS.iter().find(|f| f.0 == item).map(|f| f.1)
}

/// Shot from a hand recipe comes out several to a make (see `crafting::CRAFTS`).
pub fn hand_yield(t: crate::forage::Thing) -> usize {
    use crate::forage::Thing;
    match t {
        Thing::Goods(Item::RoundShot) => KNAP_SHOT as usize,
        Thing::Goods(Item::Grape) => 3,
        _ => 1,
    }
}

/// Stones a mate knaps into round shot, and the shot it makes.
pub const KNAP_STONES: u8 = 3;
pub const KNAP_SHOT: u32 = 2;
/// Ticks to knap a batch.
pub const KNAP_TICKS: u8 = 4;
/// Ticks between casts when the hands run your cove's workbench (1 iron makes 6 round shot).
pub const CAST_EVERY: u64 = 20;

// --- the fight
/// Your health in a mutiny, and each mutineer's.
pub const YOU_HP: f32 = 12.0;
pub const MUTINEER_HP: f32 = 7.0;
/// Cutlass reach on deck, in metres.
pub const REACH: f32 = 1.5;
/// How fast a mutineer comes aft, metres a tick.
pub const ADVANCE: f32 = 1.2;
/// A blade that lands.
pub const BLOW: f32 = 2.0;
/// Ticks between a mutineer's swings, once he's on you.
const SWING_GAP: u8 = 3;
/// Ticks a mutineer is left open after you guard his swing.
const STAGGER: u8 = 2;
/// A spear's thrust reaches this much further than a cutlass on deck: you can take a man
/// coming on before his blade can reach you.
pub const SPEAR_DECK_REACH: f32 = 1.2;
/// How far down the deck you can throw a spear, in metres (an arrow reaches any man you can see).
pub const SPEAR_DECK_THROW: f32 = 9.0;
/// What a thrown spear adds to a cutlass blow on deck.
pub const SPEAR_THROW_BLOW: f32 = 1.5;
/// Ticks to nock the next arrow, or draw your cutlass again after a throw.
const LOOSE_GAP: u8 = 2;

/// What you do in one exchange on deck: your keys this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeckMove {
    /// Swing your cutlass (or thrust your spear at a man just out of a cutlass's reach).
    pub strike: bool,
    /// Guard (held).
    pub guard: bool,
    /// Loose an arrow at the nearest man coming on.
    pub shoot: bool,
    /// Throw your spear at the nearest man in a throw.
    pub throw: bool,
}

const NAMES: [&str; 12] = [
    "Tobias Wren",
    "Mags Holloway",
    "Ezra Pike",
    "Nell Corrigan",
    "Silas Rook",
    "Ada Finch",
    "Jory Marsh",
    "Bess Tolliver",
    "Hob Garrity",
    "Wynn Calloway",
    "Dace Merrow",
    "Kit Saltonstall",
];

/// What you've told the hands to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Order {
    /// Stay with the ship (and mind it).
    #[default]
    StayAboard,
    /// Make shot: gather stones and knap them ashore, or cast iron at your cove.
    MakeShot,
    /// Work the fields at your cove (see `holdings.rs`): faster growth, harvest and re-sow.
    Farm,
}

/// A mate at work ashore.
#[derive(Clone, Debug)]
pub struct Shore {
    pub island: usize,
    pub pos: Vec2,
    pub prev: Vec2,
    /// Heading in radians (0 = north, clockwise), as people are drawn.
    pub heading: f32,
    /// The stone he's walking to (forage index).
    pub target: Option<usize>,
    /// Ticks left knapping a batch.
    pub knap: u8,
}

#[derive(Clone, Debug)]
pub struct Mate {
    pub name: String,
    pub satiety: f32,
    /// Shirt color, so you know who's who.
    pub shirt: u32,
    /// Ashore working, or `None` aboard.
    pub ashore: Option<Shore>,
}

impl Mate {
    pub fn hungry(&self) -> bool {
        self.satiety < HUNGRY
    }
    pub fn mood(&self) -> &'static str {
        match self.satiety {
            s if s <= 0.0 => "starving",
            s if s < HUNGRY => "hungry",
            s if s < EAT_BELOW => "peckish",
            _ => "fed",
        }
    }
}

/// A mate who's come aft with a cutlass.
#[derive(Clone, Debug)]
pub struct Mutineer {
    pub mate: usize,
    /// Metres forward of the helm.
    pub dist: f32,
    pub hp: f32,
    /// Ticks to his next swing.
    pub cd: u8,
    /// Blade raised: it falls next tick.
    pub windup: bool,
    /// Left open after you turned his blade.
    pub stagger: u8,
    /// Arrows and spears stuck in him (drawn).
    pub shafts: u8,
}

impl Mutineer {
    /// Man `k` of a fight, coming on from `dist` metres off.
    pub fn new(k: usize, dist: f32) -> Mutineer {
        Mutineer { mate: k, dist, hp: MUTINEER_HP, cd: 0, windup: false, stagger: 0, shafts: 0 }
    }
    pub fn up(&self) -> bool {
        self.hp > 0.0
    }
}

#[derive(Clone, Debug)]
pub struct Mutiny {
    pub you_hp: f32,
    pub men: Vec<Mutineer>,
    /// Ticks before you can swing again.
    pub swing_cd: u8,
    /// Guarding this tick (Shift held).
    pub guard: bool,
    /// The last thing that happened, for the HUD.
    pub last: String,
    pub start: u64,
    /// Your swing landed this tick (the client flashes the blade).
    pub struck: bool,
    /// Spears you've thrown down the deck, with their wear: yours again if you hold it.
    pub thrown: Vec<(crate::forage::Thing, u32)>,
}

impl Mutiny {
    /// A fight on deck against `men`, begun at tick `start`.
    pub fn new(men: Vec<Mutineer>, last: String, start: u64) -> Mutiny {
        Mutiny { you_hp: YOU_HP, men, swing_cd: 0, guard: false, last, start, struck: false, thrown: Vec::new() }
    }
    /// The nearest man still on his feet, however far off.
    pub fn nearest(&self, within: f32) -> Option<usize> {
        self.men.iter().enumerate().filter(|(_, m)| m.up() && m.dist <= within).min_by(|a, b| a.1.dist.partial_cmp(&b.1.dist).unwrap()).map(|(i, _)| i)
    }
    pub fn standing(&self) -> usize {
        self.men.iter().filter(|m| m.up()).count()
    }
    /// The nearest mutineer still on his feet within reach.
    pub fn in_reach(&self) -> Option<usize> {
        self.men.iter().enumerate().filter(|(_, m)| m.up() && m.dist <= REACH + 0.4).min_by(|a, b| a.1.dist.partial_cmp(&b.1.dist).unwrap()).map(|(i, _)| i)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Crew {
    pub mates: Vec<Mate>,
    /// 0 content .. 100 mutiny.
    pub discontent: f32,
    pub order: Order,
    pub mutiny: Option<Mutiny>,
    /// You've launched a ship of your own: the dock will send you hands.
    pub earned: bool,
    /// Shot the hands made ashore, going aboard with them.
    pub haul: u32,
    /// Stones they've gathered ashore, waiting to be knapped.
    pub stones: u32,
    /// Where the boat is drawn up while you're ashore.
    pub landing: Option<Vec2>,
    /// Warnings already given this bout of hunger (bits).
    pub(crate) warned: u8,
    pub(crate) next_name: usize,
}

impl Crew {
    pub fn aboard(&self) -> usize {
        self.mates.iter().filter(|m| m.ashore.is_none()).count()
    }
    pub fn ashore(&self) -> usize {
        self.mates.len() - self.aboard()
    }
}

/// Where a stone lies, if it's one you could pick up on this island.
fn stone_on(t: &Terrain, f: &crate::forage::Forage, island: usize) -> bool {
    f.thing == crate::forage::Thing::Stone && f.gone_until.is_none() && t.island_at(f.pos) == Some(island)
}

impl World {
    // ---------------------------------------------------------------- signing on

    /// Hands from the dock make up your crew to two. Called as you cast off from a Crown hub.
    pub fn sign_on_mates(&mut self) {
        if !self.crew.earned || self.crew.mates.len() >= MATES_FROM_DOCK {
            return;
        }
        if self.player_ship().map(|s| s.is_longboat()).unwrap_or(true) {
            return;
        }
        let mut names = Vec::new();
        while self.crew.mates.len() < MATES_FROM_DOCK {
            let k = (self.rng.range_i(0, NAMES.len() as i32 - 1) as usize + self.crew.next_name) % NAMES.len();
            self.crew.next_name += 1;
            let name = NAMES[k];
            if self.crew.mates.iter().any(|m| m.name == name) {
                continue;
            }
            let shirt = [0x4a7a3a, 0xb07a2a, 0x7a4a8a, 0x2a6a7a][self.crew.mates.len() % 4];
            self.crew.mates.push(Mate { name: name.into(), satiety: SATIETY_MAX, shirt, ashore: None });
            names.push(name);
        }
        self.crew.discontent = 0.0;
        self.crew.warned = 0;
        self.msg(format!("{} come up the gangway from the dock and sign on. Keep them fed, or they'll take the ship.", names.join(" and ")), MsgKind::Good);
    }

    /// Toggle the hands' order. Returns what they're doing now.
    pub fn crew_order_toggle(&mut self) -> String {
        if self.crew.mates.is_empty() {
            return "You've no shipmates to give orders to".into();
        }
        self.crew.order = match self.crew.order {
            Order::StayAboard => Order::MakeShot,
            Order::MakeShot => Order::Farm,
            Order::Farm => Order::StayAboard,
        };
        let m = match (self.crew.order, &self.pstate) {
            (Order::MakeShot, PlayerState::Ashore(_)) => "The hands row ashore to gather stones and knap them into round shot",
            (Order::MakeShot, PlayerState::Docked(DockSite::Cove(_))) => "The hands set to casting round shot from the warehouse's iron",
            (Order::MakeShot, _) => "The hands will make shot when you're ashore on an island, or at your cove",
            (Order::Farm, PlayerState::Docked(DockSite::Cove(_))) => "The hands go up to the fields to tend, harvest and sow",
            (Order::Farm, _) => "The hands will work the fields when you're docked at your cove",
            (Order::StayAboard, PlayerState::Ashore(_)) => "You call the hands back aboard",
            (Order::StayAboard, _) => "The hands stay with the ship",
        };
        if self.crew.order != Order::MakeShot {
            self.mates_come_aboard();
        }
        self.msg(m, MsgKind::Info);
        m.into()
    }

    /// Mates ashore row back out with what they made.
    pub fn mates_come_aboard(&mut self) {
        let any = self.crew.mates.iter().any(|m| m.ashore.is_some());
        for m in &mut self.crew.mates {
            m.ashore = None;
        }
        let shot = std::mem::take(&mut self.crew.haul);
        self.crew.stones = 0;
        if !any && shot == 0 {
            return;
        }
        let pid = self.player;
        let stowed = self.ship_mut(pid).map(|s| s.stow(Item::RoundShot, shot)).unwrap_or(0);
        if shot > stowed {
            self.msg(
                format!("Your hands row back out with {} round shot, but the hold takes only {}: the rest stays on the beach", shot, stowed),
                MsgKind::Warn,
            );
        } else if shot > 0 {
            self.msg(format!("Your hands row back out and stow {} round shot they knapped ashore", stowed), MsgKind::Good);
        } else {
            self.msg("Your hands row back out to the ship", MsgKind::Info);
        }
    }

    // ---------------------------------------------------------------- the tick

    pub fn crew_tick(&mut self) {
        if self.crew.mates.is_empty() {
            self.crew.mutiny = None;
            return;
        }
        if self.crew.mutiny.is_some() {
            return; // fought in apply_intent
        }
        self.hunger_tick();
        self.work_ashore_tick();
        self.cove_tick();
        self.discontent_tick();
    }

    /// Bellies empty; below half, they eat.
    fn hunger_tick(&mut self) {
        for k in 0..self.crew.mates.len() {
            let rate = if self.crew.mates[k].ashore.is_some() { HUNGER_PER_TICK * WORK_HUNGER } else { HUNGER_PER_TICK };
            let m = &mut self.crew.mates[k];
            m.satiety = (m.satiety - rate).max(0.0);
            if m.satiety < EAT_BELOW {
                if let Some(v) = self.take_food() {
                    let m = &mut self.crew.mates[k];
                    m.satiety = (m.satiety + v).min(SATIETY_MAX);
                }
            }
        }
    }

    /// One mouthful from wherever the crew can reach food: the hold, then hub storage or the
    /// cove warehouse when you're docked. Returns how much it fills.
    fn take_food(&mut self) -> Option<f32> {
        let pid = self.player;
        for &(item, v) in &FOODS {
            if let Some(s) = self.ship_mut(pid) {
                if !s.is_longboat() && s.hold.take(item, 1) == 1 {
                    return Some(v);
                }
            }
        }
        match self.pstate {
            PlayerState::Docked(DockSite::Hub(h)) => {
                for &(item, v) in &FOODS {
                    if self.captain.storage[h].take(item, 1) == 1 {
                        return Some(v);
                    }
                }
            }
            PlayerState::Docked(DockSite::Cove(c)) => {
                if let Some(cv) = self.cove_mut(c) {
                    for &(item, v) in &FOODS {
                        if cv.warehouse.take(item, 1) == 1 {
                            return Some(v);
                        }
                    }
                }
            }
            _ => {}
        }
        None
    }

    fn discontent_tick(&mut self) {
        let starving = self.crew.mates.iter().filter(|m| m.satiety <= 0.0).count() as f32;
        let hungry = self.crew.mates.iter().filter(|m| m.hungry()).count() as f32;
        let d = &mut self.crew.discontent;
        if hungry == 0.0 {
            *d = (*d - 0.5).max(0.0);
            if *d < 20.0 {
                self.crew.warned = 0;
            }
            return;
        }
        *d = (*d + starving * 0.6 + (hungry - starving) * 0.15).min(MUTINY_AT);
        let d = *d;
        let warn = |w: &mut World, bit: u8, text: String, kind: MsgKind| {
            if w.crew.warned & bit == 0 {
                w.crew.warned |= bit;
                w.msg(text, kind);
            }
        };
        warn(self, 1, "The hands are hungry and there's nothing to feed them: rations or fish in the hold (salt keeps it from spoiling)".into(), MsgKind::Warn);
        if starving > 0.0 {
            warn(self, 2, "Your hands are starving. They've stopped meeting your eye.".into(), MsgKind::Bad);
        }
        if d >= 50.0 {
            warn(self, 4, "There's talk of mutiny below decks".into(), MsgKind::Bad);
        }
        if d >= 85.0 {
            let who = self.crew.mates[0].name.clone();
            warn(self, 8, format!("{} is sharpening a cutlass and watching the helm. Feed them now!", who), MsgKind::Bad);
        }
        if d >= MUTINY_AT {
            let can = self.pstate == PlayerState::Sailing
                && self.crew.aboard() == self.crew.mates.len()
                && self.player_ship().map(|s| !s.is_longboat() && s.boarding.is_none() && s.sinking.is_none()).unwrap_or(false);
            if can {
                self.start_mutiny();
            } else {
                // they bide their time until you're back at the helm
                self.crew.discontent = MUTINY_AT - 0.01;
            }
        }
    }

    // ---------------------------------------------------------------- mutiny

    pub fn start_mutiny(&mut self) {
        if self.crew.mates.is_empty() || self.crew.mutiny.is_some() {
            return;
        }
        let men = (0..self.crew.mates.len()).map(|k| Mutineer::new(k, 6.0 + k as f32 * 2.0)).collect();
        let who = self.crew.mates[0].name.clone();
        self.crew.mutiny = Some(Mutiny::new(men, format!("{} draws a cutlass", who), self.tick));
        if let Some(s) = self.ship_mut(self.player) {
            s.sail = 0;
            s.ctl_turn = 0;
            s.ctl_fire = [false, false];
        }
        self.work = None;
        self.msg(format!("MUTINY! {} leads the hands aft to take the ship. [Space] swing  [Shift] guard", who), MsgKind::Bad);
    }

    /// One tick of the fight on deck: `mv` is what you do this tick.
    pub fn mutiny_tick(&mut self, mv: DeckMove) {
        let Some(mut mt) = self.crew.mutiny.take() else { return };
        if let Some(s) = self.ship_mut(self.player) {
            s.ctl_turn = 0;
            s.ctl_fire = [false, false];
        }
        let names: Vec<String> = self.crew.mates.iter().map(|m| m.name.clone()).collect();
        self.deck_round(&mut mt, &names, mv);
        // how it ends
        if mt.you_hp <= 0.0 {
            self.crew.mutiny = None;
            self.mutineers_take_ship();
        } else if mt.standing() == 0 {
            self.crew.mutiny = None;
            self.recover_thrown(&mt);
            self.crew.discontent = 0.0;
            self.crew.warned = 0;
            self.xp(Skill::Command, 40);
            self.msg("The mutineers throw down their cutlasses. The ship is yours. Feed them, or they'll rise again.", MsgKind::Good);
        } else {
            self.crew.mutiny = Some(mt);
        }
    }

    /// Spears you threw in a fight you've won, picked up off the deck and back in your pack
    /// (as worn as they went), as far as there's room.
    pub(crate) fn recover_thrown(&mut self, mt: &Mutiny) {
        let mut back = 0;
        for &(t, wear) in &mt.thrown {
            if self.take_back(t, wear) {
                back += 1;
            }
        }
        if back > 0 {
            self.msg(
                if back == 1 { "You pull your spear out of the planking".to_string() } else { format!("You gather up your {} spears", back) },
                MsgKind::Info,
            );
        }
    }

    /// One exchange of blades on deck, the same in a mutiny and a boarding: your move (`mv`: a
    /// swing, an arrow or a thrown spear, unless you're guarding), then each man of `mt` who's
    /// up comes on, raises his blade, and brings it down; a raised blade you guard leaves him
    /// open. `names[m.mate]` names each man. Returns the blows you took this tick.
    pub(crate) fn deck_round(&mut self, mt: &mut Mutiny, names: &[String], mv: DeckMove) -> u32 {
        let guard = mv.guard;
        mt.guard = guard;
        mt.struck = false;
        let mut cuts = 0;
        let cutlass = self.captain.skills.level(Skill::Cutlass) as f32;
        // your move
        if mt.swing_cd > 0 {
            mt.swing_cd -= 1;
        } else if guard {
        } else if mv.throw {
            self.deck_throw(mt, names);
        } else if mv.shoot {
            self.deck_shoot(mt, names);
        } else if mv.strike && mt.in_reach().is_none() && self.captain.pack.spear().is_some() {
            self.deck_thrust(mt, names);
        } else if mv.strike {
            mt.swing_cd = 1;
            match mt.in_reach() {
                Some(i) => {
                    let open = mt.men[i].stagger > 0;
                    let name = names.get(mt.men[i].mate).cloned().unwrap_or_default();
                    if open || self.rng.chance(0.7 + cutlass * 0.004) {
                        let dmg = BLOW + cutlass / 25.0 + if open { 1.0 } else { 0.0 };
                        let m = &mut mt.men[i];
                        m.hp = (m.hp - dmg).max(0.0);
                        m.dist += 0.8;
                        m.windup = false;
                        m.cd = m.cd.max(1);
                        mt.struck = true;
                        mt.last = if m.hp <= 0.0 {
                            format!("{} goes down and throws away the cutlass", name)
                        } else if open {
                            format!("You cut {} while the guard's open!", name)
                        } else {
                            format!("Your blade catches {}", name)
                        };
                        self.xp(Skill::Cutlass, 10);
                    } else {
                        mt.last = format!("{} parries your swing", name);
                    }
                }
                None => mt.last = "You swing at the air: they're not close yet".into(),
            }
        }
        // theirs
        for k in 0..mt.men.len() {
            let name = names.get(mt.men[k].mate).cloned().unwrap_or_default();
            let m = &mut mt.men[k];
            if !m.up() {
                continue;
            }
            if m.stagger > 0 {
                m.stagger -= 1;
                continue;
            }
            if m.dist > REACH {
                m.dist = (m.dist - ADVANCE).max(REACH * 0.8);
                continue;
            }
            if m.windup {
                m.windup = false;
                m.cd = SWING_GAP;
                if guard {
                    m.stagger = STAGGER;
                    mt.last = format!("You turn {}'s blade! Strike now [Space]", name);
                } else if self.rng.chance(0.75) {
                    // armor takes the edge off (`crafting::Armor`)
                    let cut = BLOW * (1.0 - 0.08 * self.guard() as f32);
                    mt.you_hp = (mt.you_hp - cut).max(0.0);
                    mt.last = format!("{}'s cutlass cuts you", name);
                    cuts += 1;
                } else {
                    mt.last = format!("{} swings wide", name);
                }
            } else if m.cd > 0 {
                m.cd -= 1;
            } else {
                m.windup = true;
                mt.last = format!("{} raises a cutlass! [Shift] guard", name);
            }
        }
        cuts
    }

    /// Your spear's thrust at the nearest man, a pace further than a cutlass reaches.
    fn deck_thrust(&mut self, mt: &mut Mutiny, names: &[String]) {
        mt.swing_cd = 1;
        let Some(kit) = self.captain.pack.spear() else { return };
        let Some(i) = mt.nearest(REACH + 0.4 + SPEAR_DECK_REACH) else {
            mt.last = "You thrust at the air: they're not close yet".into();
            return;
        };
        let cutlass = self.captain.skills.level(Skill::Cutlass) as f32;
        let name = names.get(mt.men[i].mate).cloned().unwrap_or_default();
        self.wear_tool(kit.thing);
        if self.rng.chance(kit.chance_at(self.level()) + cutlass * 0.004) {
            let m = &mut mt.men[i];
            m.hp = (m.hp - (BLOW + cutlass / 25.0)).max(0.0);
            m.dist += 0.8;
            m.windup = false;
            m.cd = m.cd.max(1);
            mt.struck = true;
            mt.last = if m.hp <= 0.0 {
                format!("Your spear takes {} before the blade can reach you", name)
            } else {
                format!("Your spear catches {} as he comes on", name)
            };
            self.xp(Skill::Cutlass, 10);
        } else {
            mt.last = format!("{} knocks your spear aside", name);
        }
    }

    /// An arrow at the nearest man on his feet: it reaches any of them, and best before he's on
    /// you (a man at your blade's length is harder to shoot clean).
    fn deck_shoot(&mut self, mt: &mut Mutiny, names: &[String]) {
        let Some(kit) = self.captain.pack.ranged() else {
            mt.last = if self.captain.pack.count(crate::forage::Thing::Bow) > 0 { "Your quiver's empty".into() } else { "You've no bow".into() };
            return;
        };
        let Some(i) = mt.nearest(f32::MAX) else { return };
        mt.swing_cd = LOOSE_GAP;
        self.captain.pack.quiver -= 1;
        self.wear_tool(kit.thing);
        let name = names.get(mt.men[i].mate).cloned().unwrap_or_default();
        let close = mt.men[i].dist <= REACH;
        let chance = kit.chance_at(self.level()) - if close { 0.15 } else { 0.0 };
        if self.rng.chance(chance) {
            let m = &mut mt.men[i];
            m.hp = (m.hp - kit.dmg as f32).max(0.0);
            m.shafts = m.shafts.saturating_add(1);
            // it stops him in his tracks, and spoils a blade he had up
            m.dist += 0.3;
            m.windup = false;
            m.cd = m.cd.max(1);
            mt.last = if m.hp <= 0.0 { format!("Your arrow drops {}", name) } else { format!("Your arrow takes {} in the shoulder", name) };
            self.xp(Skill::Cutlass, 6);
        } else {
            mt.last = format!("Your arrow whips past {}", name);
        }
    }

    /// Throw your spear at the nearest man in a throw: a heavy blow, and the spear stays on the
    /// deck till the fight's done (`recover_thrown`).
    fn deck_throw(&mut self, mt: &mut Mutiny, names: &[String]) {
        let Some(kit) = self.captain.pack.spear() else {
            mt.last = "You've no spear to throw".into();
            return;
        };
        let Some(i) = mt.nearest(SPEAR_DECK_THROW) else {
            mt.last = "Nobody close enough to throw at".into();
            return;
        };
        mt.swing_cd = LOOSE_GAP;
        let (spear, worn) = self.let_go_of(kit.thing);
        if let Some(w) = worn {
            mt.thrown.push((spear, w));
        }
        let name = names.get(mt.men[i].mate).cloned().unwrap_or_default();
        if self.rng.chance(kit.chance_at(self.level()) - crate::gear::THROW_AIM) {
            let m = &mut mt.men[i];
            m.hp = (m.hp - (BLOW + SPEAR_THROW_BLOW)).max(0.0);
            m.shafts = m.shafts.saturating_add(1);
            m.dist += 0.6;
            m.windup = false;
            m.cd = m.cd.max(2);
            mt.last =
                if m.hp <= 0.0 { format!("Your spear drives {} to the planks", name) } else { format!("Your spear strikes {} and knocks him back", name) };
            self.xp(Skill::Cutlass, 12);
        } else {
            mt.last = format!("Your spear sticks quivering in the deck past {}", name);
        }
    }

    /// You lost: over the side in the longboat, and your hands sail her off under the black flag.
    fn mutineers_take_ship(&mut self) {
        let Some(i) = self.ship_idx(self.player) else { return };
        let ship = self.ships[i].clone();
        let lb = self.spawn_longboat(&ship);
        let leader = self.crew.mates.first().map(|m| m.name.clone()).unwrap_or_else(|| "the bosun".into());
        let s = &mut self.ships[i];
        s.faction = Faction::Pirate;
        s.captain = leader.clone();
        s.derelict = false;
        s.sail = 2;
        s.band = 0;
        s.ctl_turn = 0;
        let mut ai = Ai::new(ship.id, crate::ai::Role::Pirate);
        // they leave you to the sea rather than finish you
        ai.ignore_player_until = self.tick + 200;
        self.ais.push(ai);
        self.player = lb;
        self.captain.ships_lost += 1;
        self.ship_taken(ship.id, "the mutineers".into());
        self.crew.mates.clear();
        self.crew.discontent = 0.0;
        self.crew.order = Order::StayAboard;
        self.crew.haul = 0;
        self.work = None;
        self.complete(8);
        self.msg(format!("The mutineers put you over the side. {} sails the {} off under the black flag.", leader, ship.name), MsgKind::Bad);
    }

    // ---------------------------------------------------------------- work

    /// Hands ashore on an island gather stones and knap them into round shot.
    fn work_ashore_tick(&mut self) {
        let PlayerState::Ashore(isl) = self.pstate else {
            if self.crew.mates.iter().any(|m| m.ashore.is_some()) {
                self.mates_come_aboard();
            }
            return;
        };
        if self.crew.order != Order::MakeShot {
            return;
        }
        let Some(landing) = self.crew.landing else { return };
        // they go at a jog: two person-tiles a tick
        let step = crate::ship::TILE * 2.0;
        for k in 0..self.crew.mates.len() {
            if self.crew.mates[k].ashore.is_none() {
                let n = k as f32 - 0.5;
                let at = landing + sg_engine::math::v2(n * step, step * 0.5);
                self.crew.mates[k].ashore = Some(Shore { island: isl, pos: at, prev: at, heading: 0.0, target: None, knap: 0 });
            }
            let taken: Vec<usize> =
                self.crew.mates.iter().enumerate().filter(|(j, _)| *j != k).filter_map(|(_, m)| m.ashore.as_ref().and_then(|a| a.target)).collect();
            let sh = self.crew.mates[k].ashore.as_mut().unwrap();
            sh.prev = sh.pos;
            if sh.knap > 0 {
                sh.knap -= 1;
                if sh.knap == 0 {
                    self.crew.haul += KNAP_SHOT;
                    self.xp(Skill::Founding, 4);
                }
                continue;
            }
            if self.crew.stones >= KNAP_STONES as u32 {
                self.crew.stones -= KNAP_STONES as u32;
                sh.knap = KNAP_TICKS;
                continue;
            }
            // pick a stone nobody else is after
            let pos = sh.pos;
            let still = sh.target.filter(|&f| stone_on(&self.terrain, &self.land.forage[f], isl));
            let target = still.or_else(|| {
                self.land
                    .forage
                    .iter()
                    .enumerate()
                    .filter(|(i, f)| !taken.contains(i) && stone_on(&self.terrain, f, isl))
                    .min_by(|a, b| a.1.pos.dist(pos).partial_cmp(&b.1.pos.dist(pos)).unwrap())
                    .map(|(i, _)| i)
            });
            let sh = self.crew.mates[k].ashore.as_mut().unwrap();
            sh.target = target;
            let Some(f) = target else { continue };
            let goal = self.land.forage[f].pos;
            let d = goal - sh.pos;
            if d.len() <= step {
                sh.pos = goal;
                sh.target = None;
                self.crew.stones += 1;
                let now = self.tick;
                self.land.pick_up(f, now);
            } else {
                sh.heading = d.x.atan2(-d.y);
                sh.pos += d.norm() * step;
            }
        }
    }

    /// Base management: docked at your cove, the hands cast round shot from the warehouse's iron.
    fn cove_tick(&mut self) {
        let PlayerState::Docked(DockSite::Cove(c)) = self.pstate else { return };
        if self.crew.order != Order::MakeShot || !self.tick.is_multiple_of(CAST_EVERY) || self.crew.aboard() == 0 {
            return;
        }
        let Some(cv) = self.cove_mut(c) else { return };
        if cv.warehouse.take(Item::Iron, 1) == 1 {
            cv.warehouse.add(Item::RoundShot, 6);
            self.xp(Skill::Founding, 6);
            self.msg("Your hands cast 6 round shot at the cove's workbench", MsgKind::Good);
        }
    }

    /// Mates' spots in the hull's frame while all's well: one forward on lookout, one amidships.
    pub fn mate_deck_spot(kind: HullKind, k: usize) -> (f32, f32) {
        let a = kind.spec().length * 0.5;
        let c = kind.spec().beam * 0.5;
        match k {
            0 => (a * 0.5, c * 0.25),
            _ => (-a * 0.15, -c * 0.4),
        }
    }
}
