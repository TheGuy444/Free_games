//! The Cyclops: a one-eyed giant that sleeps among the rocks of the Deep islands. Now and then,
//! while you're ashore, the ground shakes and it heaves itself up out of its bed of boulders
//! and comes for you.
//!
//! **It throws things.** First the great boulders it slept among (bigger cousins of the rocks
//! you break for stone): it lumbers to one, wrenches it up, raises it over its head and hurls
//! it at where you stand. A boulder that lands bursts into **two smaller rocks**, which it
//! picks up and throws in turn; a small rock smashes to gravel and is gone. When there isn't a
//! rock left within reach it turns on the **trees**: it wraps its arms round a trunk and heaves,
//! [`PUMPS`] times, until it rips the tree out roots and all, then throws that. With nothing
//! left to throw, it comes to stamp on you.
//!
//! **Dodging.** Every throw is aimed at the spot you stood on when it let go, and a rock takes
//! a couple of seconds to come down: run and it lands behind you. Each hit is massive (see
//! [`Size::dmg`], [`TREE_DMG`]); armor takes a little of the edge off (`World::guard`). At no
//! health you're knocked senseless and come to by your boat with something gone from your pack.
//!
//! **Fighting it.** Blades, spears and arrows ([`World::strike_cyclops`]); a blow lands twice
//! as hard while it's heaving at a tree with its back to you. Or take its ammunition away: the
//! boulders are rock like any other, and a good enough pick breaks them up for stone
//! ([`World::mine_boulder`]: an iron pick for a great boulder, a stone one for the halves).
//! Kill it for its eye ([`Item::CyclopsEye`]), meat and hide.
//!
//! Everything here rolls the giants' own dice (`Giants::rng`) so it never shifts the rest of
//! the world. Settings: `MonsterCfg::cyclops`, `cyclops_rarity`.

use crate::events::Event;
use crate::forage::Thing;
use crate::gear::Kit;
use crate::items::Item;
use crate::mining::{pick_def, PICKS};
use crate::skills::Skill;
use crate::world::{MsgKind, PlayerState, World};
use sg_engine::math::{angle_vec, v2, Vec2, Vec3};
use sg_engine::Rng;

/// Salt for the Cyclops's own dice (`seed ^ DICE`; see `monsters::MONSTERS`).
pub const DICE: u64 = 0xc1c1_0b5e;

/// Its hit points, in the same blows a hunted beast takes (a sword does 2). A land boss: the
/// biggest beast ashore has 6, so this is a long fight with a sword (75 landed blows, fewer
/// with its back turned while it heaves at a tree), not a few swings.
pub const CYCLOPS_HP: f32 = 150.0;
/// Your health while it's on you.
pub const YOU_HP: f32 = 100.0;
/// Chance a tick, while you're ashore on an island, that it wakes (~40 minutes as designed).
const WAKE_CHANCE: f32 = 1.0 / 4000.0;
/// Ticks it takes to heave itself up out of the ground.
pub const WAKE_TICKS: u16 = 8;
/// Ticks to wrench a rock up (or hoist a torn-up tree).
pub const LIFT_TICKS: u16 = 3;
/// Ticks it holds a rock over its head before it lets fly: your warning.
pub const WINDUP_TICKS: u16 = 2;
const RECOVER_TICKS: u16 = 2;
/// Heaves it takes to pull a tree out, and the ticks in each.
pub const PUMPS: u8 = 3;
pub const PUMP_TICKS: u16 = 3;
/// Ticks from raising its foot to bringing it down.
pub const STOMP_TICKS: u16 = 3;
const LEAVE_TICKS: u16 = 16;
pub const DEATH_TICKS: u16 = 20;
/// How far it strides a tick (a walking captain goes 0.15, running 0.3).
pub const STRIDE: f32 = 0.11;
/// How far it throws.
pub const THROW_RANGE: f32 = 3.2;
/// How far it looks for something to throw.
pub const SEEK_R: f32 = 7.0;
/// Its body's radius on the ground (your reach to it is your weapon's plus this).
pub const BODY_R: f32 = 0.22;
/// A stamp hits anyone this close.
pub const STOMP_R: f32 = 0.45;
pub const STOMP_DMG: f32 = 30.0;
/// A torn-up tree: a long trunk that comes down across a wide patch.
pub const TREE_DMG: f32 = 50.0;
pub const TREE_HIT_R: f32 = 0.5;
/// Each point of armor guard takes this share off a hit.
const GUARD_EASE: f32 = 0.05;
/// Great boulders laid round where it wakes.
pub const LAIR_BOULDERS: usize = 3;
/// Most boulders left lying about the islands at once (the oldest go first).
const MAX_BOULDERS: usize = 24;
/// Ticks till an uprooted tree grows back (twice a felled one).
const UPROOT_REGROW: u64 = 1800;
/// It loses interest if you keep this far off for [`BORED_TICKS`].
const BORED_R: f32 = 9.0;
const BORED_TICKS: u16 = 40;
/// Your health comes back this much a tick once it's gone.
const MEND: f32 = 0.5;
/// Wearing the Cyclops-eye headdress ashore, every beast within this far bolts (most only
/// shy at 0.5 to 1.4; your bow reaches 1.6, so it's no hat to hunt in).
pub const DREAD_R: f32 = 2.2;

/// A rock it can throw: a great boulder, or one of the two halves a boulder bursts into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Big,
    Small,
}

impl Size {
    /// Its radius on the ground (a plain island rock is 0.25 to 0.55).
    pub fn radius(self) -> f32 {
        match self {
            Size::Big => 0.42,
            Size::Small => 0.26,
        }
    }
    /// What it does to you when it lands on you (before armor).
    pub fn dmg(self) -> f32 {
        match self {
            Size::Big => 60.0,
            Size::Small => 35.0,
        }
    }
    /// How close it has to come down to hit you.
    pub fn hit_r(self) -> f32 {
        self.radius() + 0.08
    }
    /// Stones you can break off it before it's gone.
    pub fn pieces(self) -> u8 {
        match self {
            Size::Big => 6,
            Size::Small => 3,
        }
    }
    /// The pick tier it takes (`mining::PICKS`): iron for a great boulder, stone for a half.
    pub fn tier(self) -> u8 {
        match self {
            Size::Big => 2,
            Size::Small => 1,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Size::Big => "great boulder",
            Size::Small => "boulder half",
        }
    }
}

/// A boulder lying on an island: there for it to throw, or for you to break up.
#[derive(Clone, Debug)]
pub struct Boulder {
    pub id: u32,
    pub pos: Vec2,
    pub size: Size,
    pub island: usize,
    /// Pieces left to break off.
    pub left: u8,
    /// Shapes its look.
    pub seed: f32,
}

/// What it has in its hands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    Rock(Size),
    /// A tree it tore up (the prop index, for its look).
    Tree(usize),
}

impl Held {
    pub fn dmg(self) -> f32 {
        match self {
            Held::Rock(s) => s.dmg(),
            Held::Tree(_) => TREE_DMG,
        }
    }
    pub fn hit_r(self) -> f32 {
        match self {
            Held::Rock(s) => s.hit_r(),
            Held::Tree(_) => TREE_HIT_R,
        }
    }
}

/// Something it threw, in the air.
#[derive(Clone, Debug)]
pub struct Missile {
    pub what: Held,
    pub from: Vec2,
    pub to: Vec2,
    /// Ticks flown, and the ticks the flight takes.
    pub t: u16,
    pub dur: u16,
}

impl Missile {
    /// How far along its flight, 0..1, `alpha` into the current tick.
    pub fn frac(&self, alpha: f32) -> f32 {
        ((self.t as f32 + alpha) / self.dur as f32).clamp(0.0, 1.0)
    }
    /// Where it is over the ground, and how high above it (world units).
    pub fn at(&self, alpha: f32) -> (Vec2, f32) {
        let s = self.frac(alpha);
        let p = self.from + (self.to - self.from) * s;
        let hand = 1.35;
        let arc = 0.6 + self.from.dist(self.to) * 0.18;
        (p, hand * (1.0 - s) + 4.0 * arc * s * (1.0 - s))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Heaving itself up out of the ground (ticks left).
    Waking(u16),
    /// Looking for something to throw, going for it, or closing on you.
    Seek,
    /// Wrenching up a rock or hoisting a tree it tore out (ticks left).
    Lift(u16),
    /// Arms round a tree, heaving: which heave, and ticks left in it.
    Uproot { prop: usize, pump: u8, t: u16 },
    /// Holding it over its head, about to throw (ticks left).
    Windup(u16),
    /// Just thrown (ticks left).
    Recover(u16),
    /// Foot raised over you (ticks left).
    Stomp(u16),
    /// Lumbering off, bored or having knocked you flat (ticks left).
    Leaving(u16),
    /// Toppling over dead (ticks left).
    Dying(u16),
}

#[derive(Clone, Debug)]
pub struct Cyclops {
    pub island: usize,
    pub pos: Vec2,
    pub prev: Vec2,
    /// Which way it faces (0 north, clockwise, like the walker).
    pub heading: f32,
    pub hp: f32,
    pub act: Act,
    pub held: Option<Held>,
    /// Where it last saw you.
    pub aim: Vec2,
    /// The tick you last struck at it (one blow a tick).
    pub struck_at: u64,
    pub(crate) bored: u16,
    /// It has just stamped at you: next time it'd rather grab a rock lying at its feet.
    pub(crate) stamped: bool,
}

impl Cyclops {
    /// Still a danger (and still worth striking).
    pub fn active(&self) -> bool {
        !matches!(self.act, Act::Dying(_) | Act::Leaving(_))
    }
    pub fn dead(&self) -> bool {
        matches!(self.act, Act::Dying(_))
    }
    /// How far up out of the ground it is, 0..1.
    pub fn risen(&self) -> f32 {
        match self.act {
            Act::Waking(t) => 1.0 - t as f32 / WAKE_TICKS as f32,
            _ => 1.0,
        }
    }
    /// Its arms: 0 down at its sides, 1 right up over its head.
    pub fn raise(&self) -> f32 {
        match (self.act, self.held) {
            (Act::Lift(t), Some(Held::Rock(_))) => 0.3 + 0.4 * (1.0 - t as f32 / LIFT_TICKS as f32),
            (Act::Lift(t), Some(Held::Tree(_))) => 0.5 + 0.3 * (1.0 - t as f32 / LIFT_TICKS as f32),
            (Act::Windup(_), _) => 1.0,
            (_, Some(_)) => 0.7,
            _ => 0.0,
        }
    }
    /// Heaving at a tree: how far into this heave, 0..1 (and which heave).
    pub fn heave(&self) -> Option<(u8, f32)> {
        match self.act {
            Act::Uproot { pump, t, .. } => Some((pump, 1.0 - t as f32 / PUMP_TICKS as f32)),
            _ => None,
        }
    }
    /// How far it's toppled over, dead, 0..1.
    pub fn fallen(&self) -> f32 {
        match self.act {
            // it goes over in about four seconds, then lies there
            Act::Dying(t) => ((DEATH_TICKS - t) as f32 / 6.0).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }
    /// Its foot up, about to stamp: 0..1.
    pub fn foot(&self) -> f32 {
        match self.act {
            Act::Stomp(t) => t as f32 / STOMP_TICKS as f32,
            _ => 0.0,
        }
    }
    /// What it's doing, for the banner.
    pub fn doing(&self) -> &'static str {
        match (self.act, self.held) {
            (Act::Waking(_), _) => "rising out of the ground",
            (Act::Windup(_), Some(Held::Tree(_))) => "TREE UP! Run!",
            (Act::Windup(_), _) => "ROCK UP! Run!",
            (Act::Uproot { .. }, _) => "heaving at a tree: strike its back!",
            (Act::Stomp(_), _) => "FOOT RAISED! Get clear!",
            (Act::Lift(_), _) | (Act::Seek, Some(_)) => "carrying something to throw",
            (Act::Seek, None) => "looking for something to throw",
            (Act::Recover(_), _) => "just thrown",
            (Act::Leaving(_), _) => "lumbering off",
            (Act::Dying(_), _) => "falling",
        }
    }
}

/// The giants of the islands: the Cyclops when it's up, the boulders lying about, whatever it
/// has in the air, and your health while it's after you.
#[derive(Clone, Debug)]
pub struct Giants {
    pub cyclops: Option<Cyclops>,
    pub boulders: Vec<Boulder>,
    pub missiles: Vec<Missile>,
    /// Trees it tore out (prop index): a torn pit shows instead of a stump.
    pub uprooted: Vec<usize>,
    pub you_hp: f32,
    /// Ticks to show the last hit on screen.
    pub hurt: u32,
    pub slain: u32,
    pub knockouts: u32,
    /// It knocked you out: it leaves at the end of its tick.
    pub(crate) send_off: bool,
    pub(crate) next_id: u32,
    pub rng: Rng,
}

impl Giants {
    pub fn new(seed: u64) -> Giants {
        Giants {
            cyclops: None,
            boulders: Vec::new(),
            missiles: Vec::new(),
            uprooted: Vec::new(),
            you_hp: YOU_HP,
            hurt: 0,
            slain: 0,
            knockouts: 0,
            send_off: false,
            next_id: 1,
            rng: Rng::new(seed ^ DICE),
        }
    }

    /// Lay a boulder at `pos` on `island`.
    pub fn lay(&mut self, pos: Vec2, size: Size, island: usize) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let seed = self.rng.range_f(0.0, 1.0);
        self.boulders.push(Boulder { id, pos, size, island, left: size.pieces(), seed });
        if self.boulders.len() > MAX_BOULDERS {
            self.boulders.remove(0);
        }
        id
    }

    pub fn boulder(&self, id: u32) -> Option<&Boulder> {
        self.boulders.iter().find(|b| b.id == id)
    }
}

fn heading_to(d: Vec2) -> f32 {
    d.x.atan2(-d.y)
}

impl World {
    /// How far off beasts bolt from you because of what's on your head (0: nothing).
    pub fn dread_r(&self) -> f32 {
        let p = &self.captain.pack;
        if p.headdress && p.headdress_on && self.land.walker_at.is_some() {
            DREAD_R
        } else {
            0.0
        }
    }

    /// Put the Cyclops-eye headdress on, or take it off. Err if you haven't one.
    pub fn toggle_headdress(&mut self) -> Result<String, String> {
        let p = &mut self.captain.pack;
        if !p.headdress {
            return Err(String::new());
        }
        p.headdress_on = !p.headdress_on;
        Ok(if p.headdress_on {
            "You put on the Cyclops-eye headdress. Every beast about turns and bolts".into()
        } else {
            "You take off the headdress and tuck it under your arm. The beasts settle".into()
        })
    }

    /// Where you stand ashore on an island, if you are.
    fn ashore_at(&self) -> Option<(usize, Vec2)> {
        match self.pstate {
            PlayerState::Ashore(isl) => self.land.walker_at.map(|p| (isl, p)),
            _ => None,
        }
    }

    /// Firm ground on island `isl` that a giant can stand on.
    pub fn giant_ground(&self, isl: usize, p: Vec2) -> bool {
        let i = &self.terrain.islands[isl];
        self.terrain.height_at(p) > 0.05 && p.dist(i.center) < i.radius * 1.4
    }

    /// Wake a Cyclops near you (debug, or its own wake roll). It only comes ashore on an
    /// island, on firm ground a few dozen paces off; false if there's nowhere for it.
    pub fn raise_cyclops(&mut self) -> bool {
        if self.giants.cyclops.is_some() {
            return false;
        }
        let Some((isl, me)) = self.ashore_at() else { return false };
        let a0 = self.giants.rng.range_f(0.0, std::f32::consts::TAU);
        let mut lair = None;
        'look: for ring in [2.4f32, 2.0, 2.8, 1.6] {
            for k in 0..24 {
                let p = me + angle_vec(a0 + k as f32 / 24.0 * std::f32::consts::TAU) * ring;
                if self.giant_ground(isl, p) && self.terrain.height_at(p) > 0.1 {
                    lair = Some(p);
                    break 'look;
                }
            }
        }
        let Some(at) = lair else { return false };
        // the bed of great boulders it slept among, round it
        let mut laid = 0;
        for k in 0..12 {
            if laid == LAIR_BOULDERS {
                break;
            }
            // behind it and to the sides, away from you
            let away = heading_to(at - me);
            let a = away + [0.0f32, 1.1, -1.1, 0.55, -0.55, 1.6, -1.6, 0.3, -0.3, 0.8, -0.8, 1.3][k] + self.giants.rng.range_f(-0.2, 0.2);
            let p = at + angle_vec(a) * self.giants.rng.range_f(0.75, 1.15);
            if self.giant_ground(isl, p) {
                self.giants.lay(p, Size::Big, isl);
                laid += 1;
            }
        }
        self.giants.you_hp = YOU_HP;
        self.giants.cyclops = Some(Cyclops {
            island: isl,
            pos: at,
            prev: at,
            heading: heading_to(me - at),
            hp: CYCLOPS_HP,
            act: Act::Waking(WAKE_TICKS),
            held: None,
            aim: me,
            struck_at: 0,
            bored: 0,
            stamped: false,
        });
        self.msg("The ground shakes. Among the rocks something vast heaves itself upright: a CYCLOPS!", MsgKind::Bad);
        true
    }

    /// Send it off (debug). False if none is about.
    pub fn banish_cyclops(&mut self) -> bool {
        match self.giants.cyclops.as_mut() {
            Some(c) if c.active() => {
                c.act = Act::Leaving(LEAVE_TICKS);
                c.held = None;
                true
            }
            _ => false,
        }
    }

    /// The weapon you'd strike it with from `from`: a blade if you're at its legs, a spear a
    /// step further, a bow from a bowshot. (A bolas won't go round legs like tree trunks.)
    pub fn cyclops_kit(&self, from: Vec2) -> Option<Kit> {
        let c = self.giants.cyclops.as_ref().filter(|c| c.active() && !matches!(c.act, Act::Waking(_)))?;
        let d = c.pos.dist(from) - BODY_R;
        let pack = &self.captain.pack;
        crate::gear::KitClass::HUNT_ORDER.into_iter().filter(|class| !class.snares()).filter_map(|class| pack.kit(class)).find(|k| d < k.reach)
    }

    /// Strike at it from `from`: one blow or arrow a tick. Twice as hard while it's heaving at
    /// a tree with its back to you. Kill it for its eye, meat and hide.
    pub fn strike_cyclops(&mut self, from: Vec2) -> Result<String, String> {
        let kit = self.cyclops_kit(from).ok_or("The Cyclops is out of reach of anything you carry")?;
        let now = self.tick;
        let c = self.giants.cyclops.as_mut().unwrap();
        if c.struck_at == now {
            return Err(String::new());
        }
        c.struck_at = now;
        if kit.thing == Thing::Bow {
            self.captain.pack.quiver = self.captain.pack.quiver.saturating_sub(1);
        }
        let chance = kit.chance_at(self.level());
        let hit = self.giants.rng.chance(chance);
        self.wear_tool(kit.thing);
        let verb = kit.class().verb();
        if !hit {
            return Ok(format!("{} glances off its hide", verb));
        }
        let c = self.giants.cyclops.as_mut().unwrap();
        let back = matches!(c.act, Act::Uproot { .. });
        let dmg = kit.dmg as f32 * if back { 2.0 } else { 1.0 };
        c.hp -= dmg;
        let at = c.pos;
        self.events.push(Event::Float { pos: at, text: format!("-{:.0}", dmg), color: 0xffd060 });
        if self.giants.cyclops.as_ref().unwrap().hp <= 0.0 {
            return Ok(self.cyclops_slain());
        }
        let left = self.giants.cyclops.as_ref().unwrap().hp / CYCLOPS_HP * 100.0;
        Ok(if back {
            format!("{} bites deep into its back while it heaves! ({:.0}%)", verb, left)
        } else {
            format!("{} strikes the Cyclops! ({:.0}%)", verb, left)
        })
    }

    /// It's dead: it topples, and you take what you can carry off it.
    fn cyclops_slain(&mut self) -> String {
        let Some(c) = self.giants.cyclops.as_mut() else { return String::new() };
        c.act = Act::Dying(DEATH_TICKS);
        let dropped = c.held.take();
        let at = c.pos;
        if let Some(Held::Rock(s)) = dropped {
            let isl = c.island;
            self.giants.lay(at + v2(0.3, 0.1), s, isl);
        }
        self.giants.slain += 1;
        let mut got: Vec<String> = Vec::new();
        for (t, n) in [(Thing::Goods(Item::CyclopsEye), 1), (Thing::Meat, 4), (Thing::Hide, 3)] {
            let k = (0..n).filter(|_| self.captain.pack.add(t)).count();
            if k > 0 {
                got.push(format!("{} {}", k, t.name().to_lowercase()));
            }
        }
        self.gain_exp(250);
        self.events.push(Event::Smash { pos: Vec3::from2(at, 0.0), size: 2.0, wood: false });
        let got = if got.is_empty() { "your pack is too full to take anything".into() } else { got.join(", ") };
        format!("The Cyclops staggers... and crashes to the ground! CYCLOPS SLAIN! You take {}", got)
    }

    /// A rock, a tree or a foot comes down on you, or a beast's teeth or horns find you
    /// (`World::beasts_bite`): armor takes the edge off; at nothing left you're knocked out.
    pub(crate) fn hits_you(&mut self, dmg: f32, why: &str, at: Vec2) {
        if self.god_mode {
            return;
        }
        let ease = (1.0 - GUARD_EASE * self.guard() as f32).max(0.4);
        let d = dmg * ease;
        self.giants.you_hp = (self.giants.you_hp - d).max(0.0);
        self.giants.hurt = 10;
        self.events.push(Event::Float { pos: at, text: format!("-{:.0}", d), color: 0xff5040 });
        if self.giants.you_hp <= 0.0 {
            self.knocked_out(why);
        } else {
            self.msg(format!("{} ({:.0} health left)", why, self.giants.you_hp), MsgKind::Bad);
        }
    }

    /// Knocked senseless: you come to by your boat, and something has gone from your pack.
    fn knocked_out(&mut self, why: &str) {
        self.giants.knockouts += 1;
        let loose: Vec<usize> = (0..self.captain.pack.slots.len()).filter(|&i| !self.captain.pack.slots[i].kept()).collect();
        let lost = if loose.is_empty() {
            None
        } else {
            let k = loose[self.giants.rng.range_i(0, loose.len() as i32 - 1) as usize];
            Some(self.captain.pack.slots.remove(k))
        };
        let what = match lost {
            Some(t) => format!(" Your {} is gone.", t.name().to_lowercase()),
            None => String::new(),
        };
        self.giants.you_hp = YOU_HP * 0.5;
        self.giants.send_off = true;
        self.land.calm();
        self.events.push(Event::KnockedOut);
        self.msg(format!("{} Everything goes white... You come to by your boat, aching all over.{}", why, what), MsgKind::Bad);
    }

    /// One swing of your pick at boulder `id`: stone, and with luck iron ore, like any rock.
    /// A great boulder takes an iron pick; its halves a stone one.
    pub fn mine_boulder(&mut self, id: u32) -> Result<String, String> {
        let pick = self.captain.pack.pick().ok_or("You need a pick to break rock: a wooden one is 2 branches and 2 grass twine [K]")?;
        let pd = pick_def(pick).expect("a pick in PICKS");
        let b = self.giants.boulder(id).ok_or("It's gone")?.clone();
        if pd.tier < b.size.tier() {
            let need = PICKS.iter().rev().find(|p| p.tier >= b.size.tier()).map(|p| p.thing.name().to_lowercase()).unwrap_or_default();
            let a = if need.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
            return Err(format!("Your {} skids off the {}: it takes {} {} or better", pick.name().to_lowercase(), b.size.name(), a, need));
        }
        let lvl = self.captain.skills.level(Skill::Mining) as f32;
        let ore = pd.ore > 0.0 && self.land.rng.chance((pd.ore + 0.01 * lvl).min(0.85));
        let got = if ore { Thing::Goods(Item::IronOre) } else { Thing::Stone };
        if let Some(why) = self.captain.pack.refuse(got) {
            return Err(why);
        }
        let hit = self.land.rng.chance(pd.bite + 0.01 * lvl);
        self.wear_tool(pick);
        if !hit {
            return Ok("Your pick rings off the boulder".into());
        }
        self.captain.pack.add(got);
        self.xp(Skill::Mining, if ore { 8 } else { 4 });
        let what = if ore { "a lump of iron ore" } else { "a stone" };
        let gone = {
            let bm = self.giants.boulders.iter_mut().find(|x| x.id == id).unwrap();
            bm.left = bm.left.saturating_sub(1);
            bm.left == 0
        };
        if gone {
            self.giants.boulders.retain(|x| x.id != id);
            self.events.push(Event::Smash { pos: Vec3::from2(b.pos, 0.0), size: 0.6, wood: false });
            return Ok(format!("You break off {}. The {} is broken up: one less for the Cyclops to throw", what, b.size.name()));
        }
        Ok(format!("You break off {} from the {}", what, b.size.name()))
    }

    /// The boulder within `r` of `p` you could break, nearest first.
    pub fn boulder_near(&self, p: Vec2, r: f32) -> Option<u32> {
        self.giants
            .boulders
            .iter()
            .filter(|b| b.pos.dist(p) < r + b.size.radius())
            .min_by(|a, b| (a.pos.dist(p) - a.size.radius()).total_cmp(&(b.pos.dist(p) - b.size.radius())))
            .map(|b| b.id)
    }

    /// The nearest standing tree on island `isl` within `r` of `p`.
    fn giant_tree(&self, isl: usize, p: Vec2, r: f32) -> Option<usize> {
        self.terrain
            .props
            .iter()
            .enumerate()
            .filter(|(i, q)| q.island == Some(isl) && crate::forage::timber(q.kind).is_some() && q.pos.dist(p) < r && !self.land.felled(*i))
            .min_by(|a, b| a.1.pos.dist(p).total_cmp(&b.1.pos.dist(p)))
            .map(|(i, _)| i)
    }

    /// Step the giant toward `goal`, stopping `stop` short. Over rough ground (or into the sea)
    /// it tries a little to either side.
    fn giant_stride(&self, c: &mut Cyclops, goal: Vec2, stop: f32) {
        let d = goal - c.pos;
        let len = d.len();
        if len < 1e-4 {
            return;
        }
        c.heading = heading_to(d);
        if len <= stop {
            return;
        }
        let step = STRIDE.min(len - stop);
        let base = d.y.atan2(d.x);
        for off in [0.0f32, 0.6, -0.6, 1.2, -1.2] {
            let a = base + off;
            let next = c.pos + v2(a.cos(), a.sin()) * step;
            if self.giant_ground(c.island, next) {
                c.pos = next;
                return;
            }
        }
    }

    pub(crate) fn cyclops_tick(&mut self) {
        let now = self.tick;
        self.giants.hurt = self.giants.hurt.saturating_sub(1);
        {
            let land = &self.land;
            self.giants.uprooted.retain(|&i| land.felled(i));
        }
        let me = self.ashore_at();
        self.missiles_tick(me.map(|m| m.1));
        let Some(mut c) = self.giants.cyclops.take() else {
            self.giants.send_off = false;
            // (not while something's still biting you)
            if self.giants.hurt == 0 {
                self.giants.you_hp = (self.giants.you_hp + MEND).min(YOU_HP);
            }
            if self.monsters.cyclops && me.is_some() {
                let chance = (WAKE_CHANCE * self.monsters.cyclops_rarity).clamp(0.0, 1.0);
                if self.giants.rng.chance(chance) {
                    self.raise_cyclops();
                }
            }
            return;
        };
        c.prev = c.pos;
        // you're its prey only while you're ashore on its island
        let you = me.filter(|m| m.0 == c.island).map(|m| m.1);
        if let Some(p) = you {
            c.aim = p;
        }
        if c.active() && !matches!(c.act, Act::Waking(_)) {
            let far = you.map(|p| p.dist(c.pos) > BORED_R).unwrap_or(true);
            c.bored = if far { c.bored + 1 } else { 0 };
            if c.bored > BORED_TICKS {
                if you.is_some() {
                    self.msg("The Cyclops loses sight of you, roars, and stomps off inland.", MsgKind::Good);
                }
                c.act = Act::Leaving(LEAVE_TICKS);
                c.held = None;
            }
        }
        c.act = match c.act {
            Act::Waking(0) => Act::Seek,
            Act::Waking(t) => {
                if let Some(p) = you {
                    c.heading = heading_to(p - c.pos);
                }
                Act::Waking(t - 1)
            }
            Act::Seek => self.cyclops_seek(&mut c, you),
            Act::Lift(0) => Act::Seek,
            Act::Lift(t) => Act::Lift(t - 1),
            Act::Windup(0) => {
                // let fly at where you stand now
                let what = c.held.take().unwrap_or(Held::Rock(Size::Small));
                let fwd = angle_vec(c.heading);
                let from = c.pos + fwd * 0.12;
                let mut to = c.aim;
                if to.dist(from) > THROW_RANGE {
                    to = from + (to - from).norm() * THROW_RANGE;
                }
                let dur = (from.dist(to) / 0.7).ceil().clamp(3.0, 6.0) as u16;
                self.giants.missiles.push(Missile { what, from, to, t: 0, dur });
                Act::Recover(RECOVER_TICKS)
            }
            Act::Windup(t) => {
                c.heading = heading_to(c.aim - c.pos);
                Act::Windup(t - 1)
            }
            Act::Recover(0) => Act::Seek,
            Act::Recover(t) => Act::Recover(t - 1),
            Act::Uproot { prop, pump, t } => {
                if self.land.felled(prop) {
                    // you felled it out from under it
                    Act::Seek
                } else if t > 0 {
                    Act::Uproot { prop, pump, t: t - 1 }
                } else {
                    let at = self.terrain.props[prop].pos;
                    self.events.push(Event::Smash { pos: Vec3::from2(at, 0.0), size: 0.3 + 0.25 * pump as f32, wood: true });
                    if pump < PUMPS {
                        let m = match pump {
                            1 => "The Cyclops wraps its arms round a tree and heaves: the ground cracks round the trunk!",
                            _ => "It heaves again: the roots tear and the tree leans!",
                        };
                        if you.is_some() {
                            self.msg(m, MsgKind::Warn);
                        }
                        Act::Uproot { prop, pump: pump + 1, t: PUMP_TICKS }
                    } else {
                        self.land.trees.insert(prop, (0, Some(now + UPROOT_REGROW)));
                        self.land.fruit.remove(&prop);
                        self.giants.uprooted.push(prop);
                        c.held = Some(Held::Tree(prop));
                        if you.is_some() {
                            self.msg("With a last heave it rips the tree out of the ground, roots and all!", MsgKind::Bad);
                        }
                        Act::Lift(LIFT_TICKS)
                    }
                }
            }
            Act::Stomp(0) => {
                let foot = c.pos + angle_vec(c.heading) * 0.18;
                self.events.push(Event::Smash { pos: Vec3::from2(foot, 0.0), size: 0.8, wood: false });
                if let Some(p) = you {
                    if p.dist(foot) < STOMP_R {
                        self.hits_you(STOMP_DMG, "Its foot slams down on you!", p);
                    }
                }
                Act::Recover(RECOVER_TICKS + 1)
            }
            Act::Stomp(t) => Act::Stomp(t - 1),
            Act::Leaving(0) | Act::Dying(0) => {
                self.giants.cyclops = None;
                return;
            }
            Act::Leaving(t) => {
                let away = you.map(|p| c.pos + (c.pos - p).norm() * 3.0).unwrap_or(c.pos + angle_vec(c.heading));
                self.giant_stride(&mut c, away, 0.0);
                Act::Leaving(t - 1)
            }
            Act::Dying(t) => Act::Dying(t - 1),
        };
        // it knocked you flat this tick: it's done with you
        if std::mem::take(&mut self.giants.send_off) && c.active() {
            c.act = Act::Leaving(LEAVE_TICKS);
            c.held = None;
        }
        self.giants.cyclops = Some(c);
    }

    /// Pick what to do next: throw what it holds, fetch a rock, tear up a tree, or close in and stamp.
    fn cyclops_seek(&mut self, c: &mut Cyclops, you: Option<Vec2>) -> Act {
        let Some(me) = you else {
            c.held = None;
            return Act::Leaving(LEAVE_TICKS);
        };
        let d = c.pos.dist(me);
        // the nearest rock it can get its hands on
        let rock = self
            .giants
            .boulders
            .iter()
            .filter(|b| b.island == c.island && b.pos.dist(c.pos) < SEEK_R)
            .min_by(|a, b| a.pos.dist(c.pos).total_cmp(&b.pos.dist(c.pos)))
            .map(|b| (b.id, b.pos, b.size));
        let at_feet = c.held.is_none() && rock.is_some_and(|(_, at, size)| c.pos.dist(at) <= BODY_R + size.radius() + 0.08);
        // right under it with its hands empty: it stamps, once, then goes back to fetching
        // something to throw if there's anything left. With something in its hands it backs
        // off to throw it.
        let ammo = || rock.is_some() || self.giant_tree(c.island, c.pos, SEEK_R).is_some();
        if d < STOMP_R + 0.05 && c.held.is_none() && !(c.stamped && ammo()) {
            c.stamped = true;
            self.msg("The Cyclops raises its great foot over you! Get clear!", MsgKind::Bad);
            return Act::Stomp(STOMP_TICKS);
        }
        if let Some(h) = c.held {
            if d < 0.9 {
                // too close to throw: it backs off a few strides first
                let back = c.pos + (c.pos - me).norm() * 1.0;
                let was = c.pos;
                self.giant_stride(c, back, 0.0);
                c.heading = heading_to(me - c.pos);
                if c.pos.dist(was) > 0.01 {
                    return Act::Seek;
                }
            }
            if d <= THROW_RANGE {
                c.heading = heading_to(me - c.pos);
                let m = match h {
                    Held::Rock(Size::Big) => "The Cyclops raises the great boulder over its head... RUN!",
                    Held::Rock(Size::Small) => "The Cyclops hefts a rock over its head... RUN!",
                    Held::Tree(_) => "The Cyclops swings the uprooted tree back over its shoulder... RUN!",
                };
                self.msg(m, MsgKind::Bad);
                return Act::Windup(WINDUP_TICKS);
            }
            self.giant_stride(c, me, THROW_RANGE * 0.8);
            return Act::Seek;
        }
        if let Some((id, at, size)) = rock {
            if at_feet {
                c.stamped = false;
                self.giants.boulders.retain(|b| b.id != id);
                c.held = Some(Held::Rock(size));
                c.heading = heading_to(at - c.pos);
                return Act::Lift(LIFT_TICKS);
            }
            self.giant_stride(c, at, BODY_R + size.radius());
            return Act::Seek;
        }
        // no rocks left: the trees
        if let Some(prop) = self.giant_tree(c.island, c.pos, SEEK_R) {
            let at = self.terrain.props[prop].pos;
            if c.pos.dist(at) <= BODY_R + 0.12 {
                c.stamped = false;
                c.heading = heading_to(at - c.pos);
                return Act::Uproot { prop, pump: 1, t: PUMP_TICKS };
            }
            self.giant_stride(c, at, BODY_R + 0.06);
            return Act::Seek;
        }
        // nothing to throw at all: it comes to stamp on you
        self.giant_stride(c, me, STOMP_R * 0.7);
        Act::Seek
    }

    /// Everything in the air comes down: on you, maybe. A great boulder bursts in two; a small
    /// rock or a tree smashes and is gone.
    fn missiles_tick(&mut self, you: Option<Vec2>) {
        let mut landed = Vec::new();
        for m in &mut self.giants.missiles {
            m.t += 1;
            if m.t >= m.dur {
                landed.push(m.clone());
            }
        }
        self.giants.missiles.retain(|m| m.t < m.dur);
        for m in landed {
            let land = self.terrain.height_at(m.to) > 0.0;
            if land {
                let size = match m.what {
                    Held::Rock(s) => s.radius() * 2.5,
                    Held::Tree(_) => 1.4,
                };
                self.events.push(Event::Smash { pos: Vec3::from2(m.to, 0.0), size, wood: matches!(m.what, Held::Tree(_)) });
            } else {
                self.events.push(Event::Splash { pos: m.to });
            }
            if let Some(p) = you {
                if p.dist(m.to) < m.what.hit_r() {
                    let why = match m.what {
                        Held::Rock(Size::Big) => "The great boulder smashes down on you!",
                        Held::Rock(Size::Small) => "A rock crashes into you!",
                        Held::Tree(_) => "The tree comes crashing down on you!",
                    };
                    self.hits_you(m.what.dmg(), why, p);
                }
            }
            // a great boulder bursts into two halves, there to be thrown again
            if let (Held::Rock(Size::Big), true) = (m.what, land) {
                let isl = self.giants.cyclops.as_ref().map(|c| c.island).or_else(|| self.terrain.island_at(m.to));
                if let Some(isl) = isl {
                    let dir = (m.to - m.from).norm();
                    let side = v2(-dir.y, dir.x);
                    for s in [1.0f32, -1.0] {
                        let p = m.to + side * (0.32 * s) + dir * 0.12;
                        if self.giant_ground(isl, p) {
                            self.giants.lay(p, Size::Small, isl);
                        }
                    }
                }
            }
        }
    }
}
