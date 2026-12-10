//! Charting a course, leaving the wheel, the anchor, and going over the side.
//!
//! - **Chart a course.** Open the chart ([N] at the helm, or [E] at the chart table on deck),
//!   pick a port, an island or any spot of open sea, and the mate takes the wheel and sails
//!   her there on her own: tacking upwind, giving the shoals a wide berth, and furling and
//!   letting go the anchor when she arrives. Take the wheel and steer ([A]/[D]) and you've
//!   taken her back.
//! - **Leave the wheel.** [Y] at the helm and you walk the deck while she sails. With no course
//!   set, the mate holds her on the heading she had.
//! - **Anchor.** [K] lets the anchor go (she stops dead and rides to it, no leeway, no drift)
//!   or weighs it. Setting sail or charting a course weighs it for you.
//! - **Over the side.** With the anchor down you can go over the rail into the sea, swim and
//!   dive (where the bottom is in reach), and climb back aboard up her side.
//! - **Swim ashore.** Nobody is ferried to the beach: lying off an island, [L] lets the anchor
//!   go and puts you over the side nearest the shore, and you swim in and wade out onto the
//!   sand yourself. To leave, walk back into the sea, swim out to her and climb up her side.
//!
//! Where the captain is (`Station`) lives here on the world, so the systems know whether
//! anyone has their hands on the wheel; the deck walking itself is the client's
//! (`deck.rs`, `game/deck.rs`). Nothing here rolls dice.

use crate::ai::{Ai, Role};
use crate::ship::HullKind;
use crate::terrain::{IslandKind, Owner};
use crate::world::{MsgKind, PlayerState, World};
use sg_engine::math::{v2, Dir8, Vec2};

/// How close (world units, ~10 m each) she has to come to her destination to have arrived.
pub const ARRIVE_R: f32 = 3.0;
/// Give up on a destination the mate can't find a way to after this many tries.
const REPLAN_TRIES: u8 = 3;

/// Where the captain is while the ship is at sea.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Station {
    /// At the wheel: the helm's keys are yours.
    #[default]
    Helm,
    /// Walking the deck while the mate has the wheel.
    Deck,
    /// Over the side, in the sea.
    Overboard,
}

/// Somewhere you can chart a course to.
#[derive(Clone, Debug, PartialEq)]
pub struct Destination {
    pub name: String,
    /// Where it is on the chart (an island's or a harbor's middle, or the spot you picked).
    pub at: Vec2,
    /// The 10 m navigation cell she sails for: open water she fits in.
    pub goal: (i32, i32),
}

/// A course the mate is sailing.
#[derive(Clone, Debug)]
pub struct Course {
    pub dest: Destination,
    /// The route (the AI's path-follower does the steering).
    pub(crate) nav: Ai,
    pub(crate) fails: u8,
}

#[derive(Clone, Debug, Default)]
pub struct Voyage {
    pub station: Station,
    pub course: Option<Course>,
    /// The anchor is down (the ship's id: it comes up if you change ships).
    pub anchor: Option<u32>,
}

impl Voyage {
    pub fn anchored(&self, ship: u32) -> bool {
        self.anchor == Some(ship)
    }
}

impl World {
    /// Whether this ship is riding to her anchor: let go with [K], or over a shoal to fish
    /// ([G]). It's the same anchor either way.
    pub fn at_anchor(&self, ship: u32) -> bool {
        self.voyage.anchored(ship) || self.fishery.anchored(ship).is_some()
    }

    /// Whether the captain has their hands on the wheel.
    pub fn at_helm(&self) -> bool {
        self.pstate == PlayerState::Sailing && self.voyage.station == Station::Helm
    }

    /// The nearest 10 m cell of open water a hull of this kind fits in, near `p`.
    pub fn sea_room_near(&self, p: Vec2, kind: HullKind, max_r: f32) -> Option<(i32, i32)> {
        let ok = |q: Vec2| {
            let c = (q.x.floor() as i32, q.y.floor() as i32);
            let at = v2(c.0 as f32 + 0.5, c.1 as f32 + 0.5);
            (self.fits_at(kind, at, Dir8::N) && self.fits_at(kind, at, Dir8::E) && !self.in_dock_zone(at)).then_some(c)
        };
        if let Some(c) = ok(p) {
            return Some(c);
        }
        let mut r = 1.0;
        while r <= max_r {
            let n = ((r * 6.0) as i32).max(8);
            for k in 0..n {
                let a = k as f32 / n as f32 * std::f32::consts::TAU;
                if let Some(c) = ok(p + v2(a.cos(), a.sin()) * r) {
                    return Some(c);
                }
            }
            r += 1.0;
        }
        None
    }

    /// The places worth sailing to: the Crown hubs, your coves, and the islands in your log
    /// (ones you've sailed to: see `bounty.rs`), nearest first.
    pub fn destinations(&self) -> Vec<Destination> {
        let Some(s) = self.player_ship() else { return Vec::new() };
        let (here, kind) = (s.center(), s.kind);
        let mut v = Vec::new();
        for (k, &isl) in self.terrain.hubs.iter().enumerate() {
            let dock = self.terrain.hub_dock(k);
            let at = self.terrain.islands[isl].center;
            v.push(Destination { name: self.terrain.hub_name(k).to_string(), at, goal: dock });
        }
        for (k, isl) in self.terrain.islands.iter().enumerate() {
            if isl.kind == IslandKind::Hub || !(isl.kind.claimable() || isl.kind == IslandKind::Starter) || !self.charted(k) || !self.logged(k) {
                continue;
            }
            // lie off the shore she can row in from, on the side nearest you
            let off = isl.center + (here - isl.center).norm() * (isl.radius + 2.5);
            let Some(goal) = self.sea_room_near(off, kind, 10.0) else { continue };
            let name = if isl.owner == Owner::Player { format!("{} (your cove)", isl.name) } else { isl.name.clone() };
            v.push(Destination { name, at: isl.center, goal });
        }
        v.sort_by(|a, b| a.at.dist(here).partial_cmp(&b.at.dist(here)).unwrap());
        v
    }

    /// A destination at any spot on the chart: the named place there if there is one, else
    /// the open water nearest it.
    pub fn destination_at(&self, p: Vec2) -> Option<Destination> {
        let kind = self.player_ship()?.kind;
        if let Some(d) = self.destinations().into_iter().filter(|d| d.at.dist(p) < 8.0).min_by(|a, b| a.at.dist(p).partial_cmp(&b.at.dist(p)).unwrap()) {
            return Some(d);
        }
        let goal = self.sea_room_near(p, kind, 14.0)?;
        Some(Destination { name: "the spot you marked".into(), at: v2(goal.0 as f32 + 0.5, goal.1 as f32 + 0.5), goal })
    }

    /// Give the mate a course: they take the wheel and sail her there.
    pub fn set_course(&mut self, dest: Destination) -> Result<String, String> {
        if self.pstate != PlayerState::Sailing {
            return Err("You need to be at sea to chart a course".into());
        }
        if self.crew.mutiny.is_some() {
            return Err("Not with the crew in mutiny!".into());
        }
        let pid = self.player;
        let Some(s) = self.player_ship() else { return Err("You have no ship".into()) };
        if s.is_longboat() {
            return Err("A longboat has no mate to sail her: row her yourself".into());
        }
        if s.boarding.is_some() {
            return Err("Not in the middle of a boarding action!".into());
        }
        let c = s.center();
        if c.dist(v2(dest.goal.0 as f32 + 0.5, dest.goal.1 as f32 + 0.5)) < ARRIVE_R {
            return Err(format!("You're already at {}", dest.name));
        }
        let kind = s.kind;
        if self.find_path((c.x as i32, c.y as i32), dest.goal, kind).is_empty() {
            return Err(format!("The mate can't find a way to {} from here", dest.name));
        }
        if self.voyage.anchor.take().is_some() {
            self.msg("Weigh anchor!", MsgKind::Info);
        }
        if let Some(s) = self.ship_mut(pid) {
            if s.sail == 0 {
                s.sail = 2;
            }
        }
        // the fishing's over too
        if matches!(self.work, Some(crate::world::Work::Shoal(_))) {
            self.work = None;
        }
        let km = c.dist(dest.at) * 0.01;
        let text = format!("Course set for {} ({:.1} km). The mate has the wheel.", dest.name, km);
        self.voyage.course = Some(Course { dest, nav: Ai::new(pid, Role::Consort), fails: 0 });
        Ok(text)
    }

    /// Call off the course (you take the wheel back, or change your mind at the chart).
    pub fn clear_course(&mut self, why: &str) {
        if self.voyage.course.take().is_some() && !why.is_empty() {
            self.msg(why.to_string(), MsgKind::Info);
        }
    }

    /// Let go the anchor, or weigh it.
    pub fn toggle_anchor(&mut self) -> Result<String, String> {
        if self.pstate != PlayerState::Sailing {
            return Err("Not now".into());
        }
        let pid = self.player;
        let Some(s) = self.player_ship() else { return Err("You have no ship".into()) };
        if s.is_longboat() {
            return Err("A longboat has no anchor".into());
        }
        if self.at_anchor(pid) {
            if self.voyage.station == Station::Overboard {
                return Err("You can't weigh anchor from the water: climb back aboard first".into());
            }
            self.voyage.anchor = None;
            // anchored over a shoal: weighing it brings the lines in too (`fishing_tick`)
            if matches!(self.work, Some(crate::world::Work::Shoal(_))) {
                self.work = None;
                return Ok("Lines in, and the anchor's aweigh. [W] make sail".into());
            }
            return Ok("Anchor's aweigh. [W] make sail".into());
        }
        if s.boarding.is_some() {
            return Err("Not in the middle of a boarding action!".into());
        }
        let fast = s.speed_now > 0.9;
        self.voyage.anchor = Some(pid);
        self.clear_course("");
        if let Some(s) = self.ship_mut(pid) {
            s.sail = 0;
            s.move_acc = 0.0;
        }
        Ok(if fast {
            "Let go the anchor! She snubs up hard, sails coming in.".into()
        } else {
            "Let go the anchor! She rides to it. You can go over the side for a swim.".into()
        })
    }

    /// Leave the wheel and walk the deck (the client moves you about).
    pub fn leave_helm(&mut self) -> Result<String, String> {
        if !self.at_helm() {
            return Err("Not now".into());
        }
        if self.crew.mutiny.is_some() {
            return Err("Leave the wheel with the crew in mutiny? Never!".into());
        }
        let Some(s) = self.player_ship() else { return Err("You have no ship".into()) };
        if s.is_longboat() {
            return Err("There's no deck to walk in a longboat".into());
        }
        if s.boarding.is_some() {
            return Err("Not in the middle of a boarding action!".into());
        }
        let moving = s.sail > 0 && !self.at_anchor(s.id);
        self.voyage.station = Station::Deck;
        Ok(if self.voyage.course.is_some() {
            "You leave the wheel to the mate and walk the deck. [E] at the wheel to take it back".into()
        } else if moving {
            "\"Hold her steady,\" you tell the mate, and leave the wheel. [E] at the wheel to take it back".into()
        } else {
            "You leave the wheel and walk the deck. [E] at the wheel to take it back".into()
        })
    }

    /// Back at the wheel.
    pub fn take_helm(&mut self) {
        if self.pstate == PlayerState::Sailing {
            if self.voyage.station == Station::Overboard {
                self.swim_leave();
            }
            self.voyage.station = Station::Helm;
        }
    }

    /// Over the rail into the sea. Only with the anchor down: she'd sail off without you.
    pub fn go_overboard(&mut self, at: Vec2) -> Result<String, String> {
        if self.pstate != PlayerState::Sailing || self.voyage.station != Station::Deck {
            return Err("Not now".into());
        }
        let pid = self.player;
        if !self.at_anchor(pid) {
            let moving = self.player_ship().map(|s| s.speed_now > 0.05 || s.sail > 0).unwrap_or(false);
            return Err(if moving {
                "She'd sail on without you! Let go the anchor first [K]".into()
            } else {
                "Let go the anchor first [K], or she'll drift off without you".into()
            });
        }
        self.voyage.station = Station::Overboard;
        self.diver.swimming = true;
        self.diver.under = false;
        self.diver.pos = at;
        self.diver.breath = self.diver.breath.max(self.breath_max() / 2);
        Ok("Over the rail you go, into the sea with a splash! [E] by her side to climb back aboard".into())
    }

    /// Up her side and back on deck.
    pub fn climb_aboard(&mut self) {
        if self.voyage.station == Station::Overboard {
            self.swim_leave();
            self.voyage.station = Station::Deck;
        }
    }

    /// Whether a swimmer at `p` is close enough to her side to climb up it.
    pub fn by_ship_side(&self, p: Vec2) -> bool {
        self.player_ship().map(|s| crate::ship::Ship::covers(s.kind, s.pos, s.facing, p, 0.32)).unwrap_or(false)
    }

    /// Wade out of the sea onto an island's beach, from a swim off your anchored ship: you're
    /// ashore on it, and she rides to her anchor until you swim back out to her.
    pub fn wade_ashore(&mut self, island: usize, at: Vec2) -> Result<String, String> {
        if self.pstate != PlayerState::Sailing || self.voyage.station != Station::Overboard {
            return Err("Not now".into());
        }
        let Some(isl) = self.terrain.islands.get(island) else { return Err("No island there".into()) };
        if isl.kind == IslandKind::Hub {
            return Err("The Crown's harbor masters want ships at the pier, not captains on the beach: dock [Enter]".into());
        }
        let name = isl.name.clone();
        self.swim_leave();
        self.voyage.station = Station::Helm;
        self.voyage.course = None;
        self.pstate = PlayerState::Ashore(island);
        self.crew.landing = Some(at);
        if self.crew.order == crate::crew::Order::MakeShot && !self.crew.mates.is_empty() {
            self.msg("Your hands swim ashore after you to gather stones for shot", MsgKind::Info);
        }
        Ok(name)
    }

    /// How far out from her a swimmer from the beach can go to reach your anchored ship
    /// (world units from her middle), if she's riding to her anchor off the island you're on.
    /// Past the shallows the sea is too deep to swim in, except out to her and back.
    pub fn ship_swim_reach(&self) -> Option<(Vec2, f32)> {
        let s = self.player_ship()?;
        if s.is_longboat() || !self.at_anchor(s.id) || !matches!(self.pstate, PlayerState::Ashore(_)) {
            return None;
        }
        let c = s.center();
        let r = self.crew.landing.map(|l| l.dist(c)).unwrap_or(0.0) + 1.5;
        Some((c, r.max(s.spec().length)))
    }

    /// Swim from the beach up to her side and climb aboard: back at sea, on her deck.
    pub fn swim_back_aboard(&mut self) {
        if matches!(self.pstate, PlayerState::Ashore(_)) {
            self.swim_leave();
            self.pstate = PlayerState::Sailing;
            self.crew.landing = None;
            self.voyage.station = Station::Deck;
            self.mates_come_aboard();
        }
    }

    /// Whether a swimmer off your ship can go here: any water that isn't a hull or dry land.
    pub fn sea_swimmable(&self, p: Vec2) -> bool {
        self.terrain.height_at(p) <= 0.03 && !self.ships.iter().any(|s| s.alive && crate::ship::Ship::covers(s.kind, s.pos, s.facing, p, 0.05))
    }

    /// Every tick, after the orders: the anchor holds her, and the mate sails the course.
    pub(crate) fn voyage_tick(&mut self) {
        let pid = self.player;
        if self.pstate != PlayerState::Sailing || pid == 0 {
            // docked, ashore, captured...: the voyage is over, and you're back at the wheel
            if self.pstate != PlayerState::Sailing {
                self.voyage.course = None;
                if self.voyage.station == Station::Overboard {
                    self.swim_leave();
                }
                self.voyage.station = Station::Helm;
                if !matches!(self.pstate, PlayerState::Ashore(_)) {
                    self.voyage.anchor = None;
                }
            }
            return;
        }
        // a new ship (took a prize, shifted your flag, lost her): the anchor stays with the old one
        if self.voyage.anchor.is_some_and(|a| a != pid) {
            self.voyage.anchor = None;
        }
        if self.voyage.course.as_ref().is_some_and(|c| c.nav.ship != pid) {
            self.voyage.course = None;
        }
        let Some(i) = self.ship_idx(pid) else { return };
        if self.ships[i].is_longboat() {
            self.voyage.course = None;
            self.voyage.anchor = None;
            if self.voyage.station == Station::Overboard {
                self.swim_leave();
            }
            self.voyage.station = Station::Helm;
            return;
        }
        // mutiny or a boarding: all hands, and you back at the wheel
        if self.crew.mutiny.is_some() || self.ships[i].boarding.is_some() {
            self.clear_course("The mate leaves the wheel to you");
            if self.voyage.station != Station::Helm {
                if self.voyage.station == Station::Overboard {
                    self.swim_leave();
                }
                self.voyage.station = Station::Helm;
                self.msg("You're back at the wheel!", MsgKind::Bad);
            }
        }
        if self.voyage.anchored(pid) {
            let s = &mut self.ships[i];
            if s.sail > 0 {
                // making sail weighs it
                self.voyage.anchor = None;
                self.msg("Anchor's aweigh", MsgKind::Info);
            } else {
                s.ctl_turn = 0;
                s.move_acc = 0.0;
                // riding to her anchor: she carries no way
                s.way = 0.0;
                s.leeway_acc = 0.0;
                s.drift_acc = 0.0;
                return;
            }
        }
        let Some(mut course) = self.voyage.course.take() else { return };
        // a hand on the wheel at the helm takes her back
        if self.voyage.station == Station::Helm && self.ships[i].ctl_turn != 0 {
            self.msg("You take the wheel back from the mate", MsgKind::Info);
            return;
        }
        let goal = course.dest.goal;
        if self.arrived(i, goal, ARRIVE_R) {
            let name = course.dest.name.clone();
            let s = &mut self.ships[i];
            s.sail = 0;
            s.move_acc = 0.0;
            s.ctl_turn = 0;
            self.voyage.anchor = Some(pid);
            self.msg(format!("Arrived off {}. The mate furls the sails and lets go the anchor.", name), MsgKind::Good);
            return;
        }
        match self.follow_path(i, &mut course.nav, goal) {
            Some(to) => {
                course.fails = 0;
                let t = self.steer_turn(i, to);
                let h = self.steer_heading(i, to);
                let s = &mut self.ships[i];
                s.ctl_turn = t;
                s.ctl_heading = h;
                if s.sail == 0 {
                    s.sail = 2;
                }
            }
            None => {
                course.fails += 1;
                if course.fails >= REPLAN_TRIES {
                    self.msg(format!("The mate can't find a way to {}, and holds her as she goes", course.dest.name), MsgKind::Warn);
                    return;
                }
            }
        }
        self.voyage.course = Some(course);
    }
}
