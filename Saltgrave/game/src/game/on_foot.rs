//! Ashore: walking, what the captain can do where they stand, the pack, fields and work by hand.

use super::*;
use crate::audio::{Cue, Pick, Weapon};
use crate::crafting::{CraftAt, CRAFTS};

impl Game {
    /// Tie your ship up at the hub's berth, if she fits there.
    pub(super) fn berth_ship(&mut self, hub: usize) {
        self.world.berth(hub);
    }

    /// Step off at a hub: on deck by the gangway if she's at the berth, else on the pier.
    pub(super) fn go_ashore(&mut self, hub: usize) {
        self.berth_ship(hub);
        let sea = self.world.sea.frame_at_tick(self.world.tick, 0.0);
        let at = match walk::gangplank(&self.world, hub, &sea) {
            Some((deck, _)) => deck.xy(),
            None => self.world.terrain.harbors[hub].pier.1,
        };
        let mut wk = Walker::new(&self.world, hub, at);
        self.renderer.walk_yaw = wk.facing + 0.6;
        wk.prev_facing = wk.facing;
        self.walker = Some(wk);
        self.store_open = false;
        self.renderer.deck_pitch = 0.18;
        let name = self.world.terrain.hub_name(hub).to_string();
        self.say(format!("Moored at {}. Walk ashore [WASD] to the Crown store at the head of the pier.", name), MsgKind::Info);
    }

    /// Plan a walk to a point (OSRS click-to-walk). False if you're not ashore or can't get there.
    pub fn walk_to(&mut self, p: sg_engine::math::Vec2, run: bool) -> bool {
        let Some(wk) = &self.walker else { return false };
        let sea = self.world.sea.frame_at_tick(self.world.tick, 0.0);
        self.walk_route = wk.path_to(&self.world, &sea, walk::tile_of(p), 20_000);
        self.walk_run = run;
        !self.walk_route.is_empty() || wk.tile == walk::tile_of(p)
    }

    /// Whether a planned walk is still under way.
    pub fn walking(&self) -> bool {
        !self.walk_route.is_empty()
    }

    /// The prompts along the bottom while you're on foot or in the water: what E does here
    /// (if anything), then the keys.
    pub fn walk_prompts(&self) -> Vec<String> {
        let mut p = vec![if self.world.diver.swimming {
            if self.world.diver.under {
                "WASD swim · Space come up · ←→↑↓ look".to_string()
            } else {
                "WASD swim · Space dive · ←→↑↓ look".to_string()
            }
        } else if self.world.crew.mates.is_empty() {
            "WASD walk · Shift run · Space jump · ←→↑↓ look · K craft".to_string()
        } else {
            "WASD walk · Shift run · Space jump · ←→↑↓ look · K craft · O hands".to_string()
        }];
        if let Some((t, _)) = self.walk_action() {
            p.insert(0, t);
        }
        if let Some(t) = self.throw_prompt() {
            p.insert(p.len() - 1, t);
        }
        p
    }

    /// "[R] Throw your spear at the boar", when there's a beast in a throw and a spear in hand.
    fn throw_prompt(&self) -> Option<String> {
        if self.world.diver.swimming {
            return None;
        }
        let here = walk::tile_center(self.walker.as_ref()?.tile);
        let i = self.world.spear_throw_target(here)?;
        Some(format!("[R] Throw your spear at the {}", self.world.land.animals[i].kind.name()))
    }

    /// [R] ashore: throw your spear at the nearest beast in a throw.
    fn throw_spear(&mut self) {
        let Some(here) = self.walker.as_ref().map(|w| walk::tile_center(w.tile)) else { return };
        if self.world.captain.pack.spear().is_none() {
            self.say("You've no spear to throw: 2 branches, a stone and 2 grass twine [K]", MsgKind::Warn);
            return;
        }
        let Some(i) = self.world.spear_throw_target(here) else {
            self.say("Nothing in a spear's throw", MsgKind::Warn);
            return;
        };
        let at = self.world.land.animals[i].pos;
        if let Some(wk) = self.walker.as_mut() {
            let d = at - here;
            wk.facing = d.x.atan2(-d.y);
        }
        self.sfx(Cue::Swing(Weapon::Spear));
        match self.world.throw_spear(i, here) {
            Ok(h) => {
                self.sfx(if h.hit { Cue::Hit } else { Cue::Miss });
                let kind = if h.killed {
                    MsgKind::Good
                } else if h.hit {
                    MsgKind::Info
                } else {
                    MsgKind::Warn
                };
                self.say(h.text, kind);
            }
            Err(e) => self.say(e, MsgKind::Warn),
        }
        self.drain_events();
    }

    /// What E does where you're standing, if anything: (prompt, action).
    pub(super) fn walk_action(&self) -> Option<(String, WalkAct)> {
        let wk = self.walker.as_ref()?;
        let sea = self.world.sea.frame_at_tick(self.world.tick, 0.0);
        let here = walk::tile_center(wk.tile);
        if self.world.diver.swimming {
            if !self.world.diver.under && (wk.open_sea || self.world.ship_swim_reach().is_some()) && self.world.by_ship_side(here) {
                return Some(("[E] Climb back aboard".into(), WalkAct::ClimbAboard));
            }
            return Some(self.swim_action(here));
        }
        // rowed ashore (not swum): the boat's drawn up on the beach to row you back out
        if let Some(l) = wk.landing.filter(|_| self.world.ship_swim_reach().is_none()) {
            if here.dist(l) < 0.35 {
                return Some(("[E] Row back out to your ship".into(), WalkAct::Board));
            }
        }
        // your farm plots
        if let Some(i) = self.world.land.plot_near(here, 0.3) {
            let p = &self.world.land.plots[i];
            let now = self.world.tick;
            let t = match p.growth(now) {
                Some(g) if g >= 1.0 => format!("[E] Harvest the plot ({} produce)", p.yield_n()),
                Some(g) => {
                    let feed = self.world.captain.pack.count(Thing::Grass) + self.world.captain.pack.count(Thing::Branch) > 0
                        && p.compost < crate::forage::MAX_COMPOST;
                    if feed {
                        format!("Growing {}%: [E] dig in grass and branches as compost", (g * 100.0) as i32)
                    } else {
                        format!("The crop is {}% grown", (g * 100.0) as i32)
                    }
                }
                None => "[E] Sow the plot: 2 berries for seed, grass and branches for compost".into(),
            };
            return Some((t, WalkAct::Plot(i)));
        }
        if wk.at_hub {
            if let Some(a) = self.hub_action(wk, here, &sea) {
                return Some(a);
            }
        }
        if let Some(si) = self.world.site_near(wk.island, here) {
            let st = self.world.workshops.sites[si].station;
            let lvl = st.skill().map(|sk| format!(" ({} {})", sk.name(), self.world.captain.skills.level(sk))).unwrap_or_default();
            return Some((format!("[E] Work at the {}{}", st.name().to_lowercase(), lvl), WalkAct::Station));
        }
        // a spear you threw, lying where it fell
        if let Some(k) = self.world.dropped_near(here, crate::gear::PICK_UP_REACH) {
            let t = self.world.land.dropped[k].thing;
            return Some((format!("[E] Pick up your {}", t.name().to_lowercase()), WalkAct::Retrieve(k)));
        }
        // the Cyclops, if anything you carry reaches it
        if let Some(c) = self.world.giants.cyclops.as_ref().filter(|c| c.active()) {
            if let Some(k) = self.world.cyclops_kit(here) {
                let how = match k.thing {
                    Thing::Bow => format!("[E] Shoot at the Cyclops ({} arrows)", self.world.captain.pack.quiver),
                    Thing::Spear => "[E] Thrust your spear at the Cyclops".to_string(),
                    t => format!("[E] Strike the Cyclops with your {}", t.name().to_lowercase()),
                };
                let back = if matches!(c.act, crate::monsters::cyclops::Act::Uproot { .. }) { " (its back is turned!)" } else { "" };
                return Some((format!("{}{}", how, back), WalkAct::Cyclops));
            }
        }
        if let Some(i) = self.world.land.animal_near(here, crate::gear::MELEE_REACH) {
            let a = &self.world.land.animals[i];
            return Some(match self.world.hunt_kit(i, here) {
                Some(k) if k.thing == Thing::Bow => (format!("[E] Shoot the {} ({} arrows)", a.kind.name(), self.world.captain.pack.quiver), WalkAct::Hunt(i)),
                Some(k) => (format!("[E] Hunt the {} with your {}", a.kind.name(), k.thing.name().to_lowercase()), WalkAct::Hunt(i)),
                None => (format!("A {}: you'd need an axe, a sword, a spear or a bow to hunt it", a.kind.name()), WalkAct::NoAxe),
            });
        }
        if let Some(a) = self.land_action(wk, here, &sea) {
            return Some(a);
        }
        // a spear's length off
        if self.world.captain.pack.spear().is_some() {
            if let Some(i) = self.world.land.animal_near(here, crate::gear::SPEAR_REACH) {
                let a = &self.world.land.animals[i];
                return Some((format!("[E] Thrust your spear at the {}", a.kind.name()), WalkAct::Hunt(i)));
            }
        }
        // a bolas throw off, if it's not tangled already
        if self.world.captain.pack.bolas().is_some() {
            if let Some(i) = self.world.land.animal_near(here, crate::gear::BOLAS_REACH) {
                let a = &self.world.land.animals[i];
                if !a.snared(self.world.tick) {
                    let n = self.world.captain.pack.count(Thing::Bolas);
                    return Some((format!("[E] Throw a bolas at the {} ({} left)", a.kind.name(), n), WalkAct::Hunt(i)));
                }
            }
        }
        // a bowshot off
        if self.world.captain.pack.ranged().is_some() {
            if let Some(i) = self.world.land.animal_near(here, crate::gear::BOW_REACH) {
                let a = &self.world.land.animals[i];
                return Some((format!("[E] Shoot at the {} ({} arrows)", a.kind.name(), self.world.captain.pack.quiver), WalkAct::Hunt(i)));
            }
        }
        None
    }

    /// In the water: what's in reach on the reef, or just swimming.
    pub(super) fn swim_action(&self, here: sg_engine::math::Vec2) -> (String, WalkAct) {
        let w = &self.world;
        if !w.diver.under {
            return if w.water_depth(here) < crate::diving::MIN_DIVE_DEPTH {
                ("Wading: swim out a little to dive".into(), WalkAct::Swim)
            } else {
                ("[Space] Dive".into(), WalkAct::Swim)
            };
        }
        for i in w.reef_near(here, crate::gear::SPEAR_REACH) {
            if let Some(t) = w.reef_prompt(i) {
                let act = if t.starts_with("[E]") { WalkAct::Spear(i) } else { WalkAct::Swim };
                return (t, act);
            }
        }
        if let Some(&t) = w.oysters_near(here, crate::diving::HAND_REACH).first() {
            return ("[E] Prise open the oyster".into(), WalkAct::Oyster(t));
        }
        let left = w.diver.breath as f32 * crate::world::TICK_SECS;
        (format!("Under water: {:.0}s of breath left", left), WalkAct::Swim)
    }

    /// The sea carries a swimmer off your ship (a whirlpool's drag, a rogue wave breaking over
    /// them): move them by whole tiles, as far as there's open water, and keep the rest.
    fn swim_carry(&mut self) {
        let Some(wk) = self.walker.as_mut().filter(|w| w.open_sea) else { return };
        let mut rest = self.world.take_swim_drift();
        let mut guard = 0;
        while (rest.x.abs() >= walk::STEP || rest.y.abs() >= walk::STEP) && guard < 24 {
            guard += 1;
            let dx = if rest.x.abs() >= walk::STEP { rest.x.signum() as i32 } else { 0 };
            let dy = if rest.y.abs() >= walk::STEP { rest.y.signum() as i32 } else { 0 };
            let t = (wk.tile.0 + dx, wk.tile.1 + dy);
            if !self.world.sea_swimmable(walk::tile_center(t)) {
                rest = sg_engine::math::Vec2::default();
                break;
            }
            wk.tile = t;
            rest -= sg_engine::math::v2(dx as f32 * walk::STEP, dy as f32 * walk::STEP);
        }
        self.world.diver.drift = rest;
    }

    /// Keep the world's diver where the walker is: in the water, out of it, or up for air.
    pub(super) fn swim_sync(&mut self) {
        self.swim_carry();
        let Some(wk) = self.walker.as_ref() else { return };
        if wk.at_hub {
            return;
        }
        let sea = self.world.sea.frame_at_tick(self.world.tick, 0.0);
        let here = walk::tile_center(wk.tile);
        if wk.open_sea && wk.ground(&self.world, &sea) == Some(Ground::Land) {
            self.wade_ashore(here);
            return;
        }
        let wet = wk.ground(&self.world, &sea) == Some(Ground::Water);
        if wet && !self.world.diver.swimming {
            self.chopping = None;
            self.mining = None;
            self.crafting = None;
            self.world.swim_enter(here);
            self.drain_events();
        } else if !wet && self.world.diver.swimming {
            self.world.swim_leave();
        }
        self.world.swim_to(here);
    }

    /// Swum in off your ship and found sand underfoot: wade out onto the beach, ashore on the
    /// island. She rides to her anchor where you left her.
    pub(super) fn wade_ashore(&mut self, at: sg_engine::math::Vec2) {
        let Some(isl) = walk::wade_out_island(&self.world, at) else { return };
        let face = self.walker.as_ref().map(|w| w.facing);
        match self.world.wade_ashore(isl, at) {
            Ok(name) => {
                let mut wk = Walker::ashore(&self.world, isl, at);
                if let Some(f) = face {
                    wk.facing = f;
                    wk.prev_facing = f;
                    wk.face = f;
                }
                self.walker = Some(wk);
                self.walk_route.clear();
                self.world.land.walker_at = Some(walk::tile_center(self.walker.as_ref().unwrap().tile));
                let land = self.world.terrain.describe_land(isl);
                self.say(
                    format!(
                        "You wade out of the surf onto {}: {}. Your ship rides at anchor offshore: swim back out to her and [E] by her side to climb aboard.",
                        name, land
                    ),
                    MsgKind::Info,
                );
                self.drain_events();
            }
            Err(e) => self.say(e, MsgKind::Warn),
        }
    }

    /// The hub's own spots: the store, the shipwright, your helm.
    pub(super) fn hub_action(&self, wk: &Walker, here: sg_engine::math::Vec2, sea: &crate::sea::SeaFrame) -> Option<(String, WalkAct)> {
        let h = &self.world.terrain.harbors[wk.hub];
        if here.dist(h.door) < 0.34 {
            return Some(("[E] Enter the Crown store".into(), WalkAct::Store));
        }
        if here.dist(h.wright) < 0.36 {
            let t = match self.world.project(wk.hub) {
                Some(p) => format!("[E] Talk to the shipwright: the {} is {}% built", p.name, (p.progress() * 100.0) as i32),
                None => "[E] Talk to the shipwright: build a ship".into(),
            };
            return Some((t, WalkAct::Wright));
        }
        if let Some(helm) = walk::helm_spot(&self.world, wk.hub, sea) {
            if here.dist(helm.xy()) < 0.26 {
                return Some(("[E] Take the helm and cast off".into(), WalkAct::Helm));
            }
        }
        if walk::moored(&self.world, wk.hub).is_none()
            && self.world.player != 0
            && wk.ground(&self.world, sea) == Some(Ground::Pier)
            && here.dist(h.pier.1) < 0.6
        {
            return Some(("[E] Row out to your ship".into(), WalkAct::Helm));
        }
        None
    }

    /// Things on the land itself: what's lying about, and trees.
    pub(super) fn land_action(&self, wk: &Walker, here: sg_engine::math::Vec2, sea: &crate::sea::SeaFrame) -> Option<(String, WalkAct)> {
        if wk.ground(&self.world, sea) == Some(Ground::Land) {
            if let Some(f) = self.world.land.forage_near(here, 0.2) {
                let t = self.world.land.forage[f].thing;
                let what = match t {
                    Thing::Grass => "[E] Pull the tall grass (twine)".to_string(),
                    Thing::Berries => "[E] Pick berries off the bush".to_string(),
                    Thing::Limes => "[E] Pick limes off the bush".to_string(),
                    _ => format!("[E] Pick up the {}", t.name().to_lowercase()),
                };
                return Some((what, WalkAct::PickUp(f)));
            }
            if self.chopping.is_none() {
                if let Some(tree) = self.world.land.fruit_tree_near(&self.world.terrain, here, 0.32) {
                    let f = &self.world.land.fruit[&tree];
                    let what = if f.fruit == Thing::Apple { "an apple" } else { "a coconut" };
                    return Some((format!("[E] Pick {} ({} on the tree; pick it bare to fell it)", what, f.left), WalkAct::Fruit(tree)));
                }
            }
            if let Some(tree) = self.world.land.tree_near(&self.world.terrain, here, 0.32) {
                let kind = self.world.terrain.props[tree].kind;
                let name = match (kind, self.world.land.fruit.get(&tree).map(|f| f.fruit)) {
                    (_, Some(Thing::Apple)) => "apple tree (no more apples once it's down)",
                    (_, Some(_)) => "coconut palm (no more coconuts once it's down)",
                    (crate::terrain::PropKind::Oak, _) => "oak",
                    (crate::terrain::PropKind::Palm, _) => "palm",
                    _ => "pine",
                };
                if self.chopping.is_some() {
                    return Some((format!("Chopping the {}...", name), WalkAct::Chop(tree)));
                }
                return if self.world.captain.pack.has_axe() && !self.world.captain.pack.has_barrow() {
                    Some((format!("[E] Chop the {} (logs need a wheelbarrow to haul)", name), WalkAct::Chop(tree)))
                } else if self.world.captain.pack.has_axe() {
                    Some((format!("[E] Chop the {}", name), WalkAct::Chop(tree)))
                } else {
                    Some((format!("A {}: you need an axe to fell it [K] craft", name), WalkAct::NoAxe))
                };
            }
            if let Some(id) = self.world.boulder_near(here, 0.2) {
                let b = self.world.giants.boulder(id).unwrap();
                let name = b.size.name();
                if self.breaking.is_some() {
                    return Some((format!("Breaking up the {}...", name), WalkAct::Boulder(id)));
                }
                let pick = self.world.captain.pack.pick();
                let tier = pick.and_then(crate::mining::pick_def).map(|d| d.tier).unwrap_or(0);
                let need = crate::mining::PICKS.iter().rev().find(|p| p.tier >= b.size.tier()).map(|p| p.thing.name().to_lowercase()).unwrap_or_default();
                return Some(match pick {
                    Some(p) if tier >= b.size.tier() => {
                        let left = self.world.captain.pack.uses_left(p).map(|u| format!(", {} uses left", u)).unwrap_or_default();
                        (format!("[E] Break up the {} with your {} ({} stones left{})", name, p.name().to_lowercase(), b.left, left), WalkAct::Boulder(id))
                    }
                    _ => (format!("A {}: it takes a {} or better to break", name, need), WalkAct::NoPick),
                });
            }
            if let Some(rock) = self.world.land.rock_near(&self.world.terrain, here, 0.32) {
                if self.mining.is_some() {
                    return Some(("Breaking rock...".into(), WalkAct::Mine(rock)));
                }
                let vein = self.world.land.veins.get(&rock).copied();
                let pick = self.world.captain.pack.pick();
                let finds_ore = pick.and_then(crate::mining::pick_def).is_some_and(|d| d.ore > 0.0);
                let (what, gives) = match vein {
                    Some(v) => (v.name().to_lowercase(), format!("{}, stone", v.def().item.name().to_lowercase())),
                    None if pick.is_some() && !finds_ore => ("rock".to_string(), "stone".to_string()),
                    None => ("rock".to_string(), "stone, iron ore".to_string()),
                };
                let need = vein
                    .map(crate::mining::pick_for)
                    .filter(|&n| pick.and_then(crate::mining::pick_def).map(|d| d.tier).unwrap_or(0) < crate::mining::pick_def(n).unwrap().tier);
                return Some(match (pick, need) {
                    (Some(_), Some(n)) => (format!("A {} ({}): it takes a {} or better", what, gives, n.name().to_lowercase()), WalkAct::NoPick),
                    (Some(p), None) => {
                        let left = self.world.captain.pack.uses_left(p).map(|u| format!(", {} uses left", u)).unwrap_or_default();
                        (format!("[E] Break the {} with your {} ({}{})", what, p.name().to_lowercase(), gives, left), WalkAct::Mine(rock))
                    }
                    (None, _) => (format!("A {} ({}): you need a pick to break it [K] craft", what, gives), WalkAct::NoPick),
                });
            }
        }
        None
    }

    /// Rowing back aboard: timber and food in your pack go into the hold (food as rations), as
    /// far as there's room. Returns a note for the message.
    pub(super) fn stow_pack(&mut self) -> String {
        let pid = self.world.player;
        let Some(s) = self.world.ship(pid) else { return String::new() };
        if s.is_longboat() {
            return String::new();
        }
        let goods = self.world.captain.pack.unload_goods();
        let mut parts = Vec::new();
        for (i, n) in goods {
            let k = self.world.ship_mut(pid).unwrap().stow(i, n);
            if k > 0 {
                parts.push(format!("{} {}", k, i.name().to_lowercase()));
            }
            // what she can't haul goes back in the pack as ship's goods
            for _ in k..n {
                self.world.captain.pack.put_back(Thing::Goods(i));
            }
        }
        if parts.is_empty() {
            String::new()
        } else {
            format!(", stowing {} in the hold", parts.join(", "))
        }
    }

    /// Work a farm plot: sow it, feed it compost, or bring in the harvest.
    pub(super) fn tend_plot(&mut self, i: usize) {
        let now = self.world.tick;
        // the ground sets the pace: rich meadow and ash soil grow fast and heavy, heath and
        // scrub slow and thin (see `landscape`)
        let soil = self.world.terrain.fertility_at(self.world.land.plots[i].pos).max(0.3);
        let grow_on = |compost: u8| (crate::forage::Plot::grow_ticks(compost) as f32 / soil) as u64;
        let pack = &mut self.world.captain.pack;
        let plot = &mut self.world.land.plots[i];
        if plot.ripe(now) {
            let n = ((plot.yield_n() as f32 * (0.6 + 0.4 * soil)).round() as usize).max(1);
            let mut got = 0;
            for _ in 0..n {
                if pack.add(Thing::Produce) {
                    got += 1;
                }
            }
            plot.sown = None;
            plot.compost = 0;
            self.sfx(Cue::Harvest);
            self.say(format!("You bring in {} produce: food for the crew", got), MsgKind::Good);
            return;
        }
        // dig in what compost you carry
        let mut dug = 0;
        while plot.compost < crate::forage::MAX_COMPOST && (pack.take(Thing::Grass, 1) || pack.take(Thing::Branch, 1)) {
            plot.compost += 1;
            dug += 1;
        }
        let sow = plot.sown.is_none() && pack.count(Thing::Berries) >= 2;
        if dug > 0 || sow {
            self.sfx(Cue::Dig);
        }
        let pack = &mut self.world.captain.pack;
        let plot = &mut self.world.land.plots[i];
        match plot.sown {
            None => {
                if pack.take(Thing::Berries, 2) {
                    let grow = grow_on(plot.compost);
                    plot.sown = Some((now, now + grow));
                    self.say(
                        format!(
                            "You sow the berry seed{}: ripe in about {} minutes",
                            if dug > 0 { format!(" and dig in {} compost", dug) } else { String::new() },
                            (grow as f32 * 0.6 / 60.0).ceil()
                        ),
                        MsgKind::Good,
                    );
                } else if dug > 0 {
                    self.say(format!("You dig {} compost into the bed. Now it needs 2 berries for seed", dug), MsgKind::Info);
                } else {
                    self.say("Sowing needs 2 berries for seed (pick them off a bush)", MsgKind::Warn);
                }
            }
            Some((a, _)) => {
                if dug > 0 {
                    // compost speeds what's left of the growing
                    let grow = grow_on(plot.compost);
                    plot.sown = Some((a, a + grow));
                    self.say(format!("You dig in {} compost: the crop perks up", dug), MsgKind::Info);
                } else {
                    self.say("The crop is growing. Grass and branches dug in as compost would hurry it", MsgKind::Info);
                }
            }
        }
    }

    /// Walk-tick work: swinging at a tree, or making something by hand.
    pub(super) fn walk_work(&mut self) {
        let moved = self.walker.as_ref().map(|w| w.steps > 0).unwrap_or(true);
        if let Some(tree) = self.chopping {
            if moved || !self.world.captain.pack.has_axe() {
                self.chopping = None;
            } else {
                match self.world.chop(tree) {
                    Err(why) => {
                        self.chopping = None;
                        self.say(format!("{}. Hand your timber in at the store or stow it aboard", why), MsgKind::Warn);
                    }
                    Ok(c) => {
                        self.sfx(Cue::Chop);
                        if c.felled {
                            let at = self.world.terrain.props[tree].pos;
                            self.sound.cue(Cue::TreeFalls, Some(at));
                        }
                        if let Some(item) = c.log {
                            self.say(format!("You cut a log of {}", item.name().to_lowercase()), MsgKind::Good);
                        }
                        if c.felled {
                            self.chopping = None;
                            match c.fruit {
                                Some(f) => self.say(
                                    format!("Timber! The tree comes down, and with it its {} for good", if f == Thing::Apple { "apples" } else { "coconuts" }),
                                    MsgKind::Warn,
                                ),
                                None => self.say("Timber! The tree comes down.", MsgKind::Info),
                            }
                        }
                    }
                }
                self.drain_events();
            }
        }
        if let Some(rock) = self.mining {
            if moved || self.world.captain.pack.pick().is_none() || self.world.land.spent(rock) {
                self.mining = None;
            } else {
                match self.world.mine(rock) {
                    Ok(m) => {
                        let stop = m.contains("picked clean");
                        self.sfx(Cue::Mine);
                        if !m.starts_with("Your pick rings") {
                            self.sfx(Cue::Ore);
                        }
                        if stop {
                            self.sfx(Cue::RockBreaks);
                        }
                        if !m.starts_with("Your pick rings") {
                            self.say(m, MsgKind::Good);
                        }
                        if stop {
                            self.mining = None;
                        }
                    }
                    Err(e) => {
                        self.mining = None;
                        self.say(e, MsgKind::Warn);
                    }
                }
                self.drain_events();
            }
        }
        if let Some(id) = self.breaking {
            if moved || self.world.captain.pack.pick().is_none() || self.world.giants.boulder(id).is_none() {
                self.breaking = None;
            } else {
                match self.world.mine_boulder(id) {
                    Ok(m) => {
                        let stop = m.contains("broken up");
                        self.sfx(Cue::Mine);
                        if stop {
                            self.sfx(Cue::RockBreaks);
                        }
                        if !m.starts_with("Your pick rings") {
                            self.say(m, MsgKind::Good);
                        }
                        if stop {
                            self.breaking = None;
                        }
                    }
                    Err(e) => {
                        self.breaking = None;
                        self.say(e, MsgKind::Warn);
                    }
                }
                self.drain_events();
            }
        }
        if let Some((k, left)) = self.crafting {
            if moved {
                self.crafting = None;
                self.craft_more = 0;
                self.say("You stop what you were making", MsgKind::Warn);
            } else if left > 1 {
                self.crafting = Some((k, left - 1));
                self.sfx(Cue::Work(CRAFTS[k].at));
            } else {
                self.crafting = None;
                let at = self.craft_at();
                match self.world.make_craft(k, &at) {
                    Ok(m) => {
                        self.sfx(Cue::Work(CRAFTS[k].at));
                        self.sfx(Cue::Made);
                        self.say(m, MsgKind::Good);
                        if self.craft_more > 0 && self.world.craft_refuse(k, &at).is_none() {
                            self.craft_more -= 1;
                            self.crafting = Some((k, CRAFTS[k].ticks));
                        } else {
                            self.craft_more = 0;
                        }
                    }
                    Err(e) => {
                        self.craft_more = 0;
                        self.say(e, MsgKind::Warn);
                    }
                }
                self.drain_events();
            }
        }
    }

    /// Where you stand for the craft menu: your island, the spot in front of you (a plot or a
    /// station goes up there, and stations within reach of it count), and the hub if any.
    pub fn craft_at(&self) -> CraftAt {
        match self.walker.as_ref() {
            Some(wk) => {
                let pos = walk::tile_center(wk.tile) + angle_vec(wk.facing) * 0.25;
                CraftAt::at(wk.island, pos, wk.at_hub.then_some(wk.hub))
            }
            None => CraftAt::anywhere(),
        }
    }

    pub(super) fn walk_input(&mut self, inp: &Input) {
        let yaw = self.renderer.walk_yaw;
        let (fwd, right) = (angle_vec(yaw), angle_vec(yaw + std::f32::consts::FRAC_PI_2));
        let mut v = sg_engine::math::v2(0.0, 0.0);
        if inp.down(Key::W) {
            v += fwd;
        }
        if inp.down(Key::S) {
            v -= fwd;
        }
        if inp.down(Key::D) {
            v += right;
        }
        if inp.down(Key::A) {
            v -= right;
        }
        // any direction, not just the eight: you walk where the keys and the camera point
        self.walk_dir = if v.len_sq() > 0.01 { Some(v.norm()) } else { None };
        if self.walk_dir.is_some() {
            self.walk_route.clear();
        }
        if self.walk_dir.is_some() || self.walk_route.is_empty() {
            self.walk_run = inp.down(Key::Shift);
        }
        if self.wright_open {
            self.walk_dir = None;
            let hub = self.walker.as_ref().map(|w| w.hub).unwrap_or(0);
            let hulls = crate::shipyard::hub_hulls();
            if inp.pressed(Key::Escape) || inp.pressed(Key::E) {
                self.wright_open = false;
            } else if self.world.project(hub).is_none() {
                if inp.pressed(Key::Up) || inp.pressed(Key::W) {
                    self.wright_sel = (self.wright_sel + hulls.len() - 1) % hulls.len();
                } else if inp.pressed(Key::Down) || inp.pressed(Key::S) {
                    self.wright_sel = (self.wright_sel + 1) % hulls.len();
                } else if inp.pressed(Key::Enter) {
                    match self.world.lay_keel(hub, hulls[self.wright_sel]) {
                        Ok(m) => {
                            self.sfx(Cue::Hammer);
                            self.say(m, MsgKind::Good)
                        }
                        Err(e) => self.say(e, MsgKind::Warn),
                    }
                }
            } else if inp.pressed(Key::Enter) {
                match self.world.feed_project(hub) {
                    Ok((m, done)) => {
                        self.sfx(Cue::Hammer);
                        self.note(m.clone(), true);
                        self.say(m, MsgKind::Good);
                        if done {
                            self.wright_open = false;
                        }
                    }
                    Err(e) => self.say(e, MsgKind::Warn),
                }
            }
            return;
        }
        if self.craft_open {
            self.walk_dir = None;
            self.craft_input(inp);
            return;
        }
        if self.world.diver.swimming && inp.pressed(Key::Space) {
            self.world.dive_toggle();
            self.drain_events();
            return;
        }
        if inp.pressed(Key::Space) {
            self.jump();
        }
        if inp.pressed(Key::K) {
            if self.world.diver.swimming {
                self.say("You can't make things while you're swimming", MsgKind::Warn);
            } else {
                self.open_craft();
            }
            return;
        }
        if inp.pressed(Key::V) {
            if let Ok(m) = self.world.toggle_headdress() {
                self.sfx(Cue::Rustle);
                self.say(m, MsgKind::Info);
            }
        }
        if inp.pressed(Key::O) {
            self.world.crew_order_toggle();
            self.drain_events();
            return;
        }
        if inp.pressed(Key::R) && !self.world.diver.swimming {
            self.throw_spear();
            return;
        }
        if inp.pressed(Key::Escape) {
            self.open_pause();
            return;
        }
        if inp.pressed(Key::E) || inp.pressed(Key::Enter) {
            match self.walk_action().map(|a| a.1) {
                Some(WalkAct::Store) => {
                    self.store_open = true;
                    self.ui = DockUi::default();
                    // hand over the timber you carry
                    let hub = self.walker.as_ref().unwrap().hub;
                    let goods = self.world.captain.pack.unload_goods();
                    if !goods.is_empty() {
                        let list: Vec<String> = goods.iter().map(|(i, n)| format!("{} {}", n, i.name().to_lowercase())).collect();
                        for (i, n) in goods {
                            self.world.captain.storage[hub].add(i, n);
                        }
                        self.say(format!("You hand {} in to storage", list.join(", ")), MsgKind::Good);
                    }
                }
                Some(WalkAct::PickUp(f)) => {
                    if let Some(why) = self.world.captain.pack.refuse(self.world.land.forage[f].thing) {
                        self.say(why, MsgKind::Warn);
                    } else {
                        let t = self.world.land.pick_up(f, self.world.tick);
                        self.world.captain.pack.add(t);
                        self.sfx(Cue::PickUp(match t {
                            Thing::Grass => Pick::Grass,
                            Thing::Berries | Thing::Limes => Pick::Berries,
                            _ => Pick::Item,
                        }));
                        self.world.gain_exp(1);
                        let m = match t {
                            Thing::Grass => "You pull a handful of grass and twist it into twine".to_string(),
                            Thing::Berries => "You pick a handful of berries".to_string(),
                            Thing::Limes => "You pick a handful of limes".to_string(),
                            _ => format!("You pick up a {}", t.name().to_lowercase()),
                        };
                        self.say(m, MsgKind::Info);
                    }
                }
                Some(WalkAct::Chop(tree)) => {
                    if self.chopping.is_none() {
                        self.chopping = Some(tree);
                        let at = self.world.terrain.props[tree].pos;
                        if let Some(wk) = self.walker.as_mut() {
                            let d = at - walk::tile_center(wk.tile);
                            wk.facing = d.x.atan2(-d.y);
                        }
                    }
                }
                Some(WalkAct::Mine(rock)) => {
                    if self.mining.is_none() {
                        self.mining = Some(rock);
                        let at = self.world.terrain.props[rock].pos;
                        if let Some(wk) = self.walker.as_mut() {
                            let d = at - walk::tile_center(wk.tile);
                            wk.facing = d.x.atan2(-d.y);
                        }
                    }
                }
                Some(WalkAct::Boulder(id)) => {
                    if self.breaking.is_none() {
                        self.breaking = Some(id);
                        if let (Some(b), Some(wk)) = (self.world.giants.boulder(id), self.walker.as_mut()) {
                            let d = b.pos - walk::tile_center(wk.tile);
                            wk.facing = d.x.atan2(-d.y);
                        }
                    }
                }
                Some(WalkAct::Cyclops) => {
                    let here = walk::tile_center(self.walker.as_ref().unwrap().tile);
                    if let Some(wk) = self.walker.as_mut() {
                        if let Some(c) = &self.world.giants.cyclops {
                            let d = c.pos - here;
                            wk.facing = d.x.atan2(-d.y);
                        }
                    }
                    if let Some(k) = self.world.cyclops_kit(here) {
                        self.sfx(Cue::Swing(sounds::weapon_of(k.thing)));
                    }
                    match self.world.strike_cyclops(here) {
                        Ok(m) => {
                            let good = m.contains("SLAIN") || m.contains("bites") || m.contains("strikes");
                            self.sfx(if good { Cue::Hit } else { Cue::Miss });
                            self.say(m, if good { MsgKind::Good } else { MsgKind::Warn });
                        }
                        Err(e) if !e.is_empty() => self.say(e, MsgKind::Warn),
                        Err(_) => {}
                    }
                    self.drain_events();
                }
                Some(WalkAct::NoPick) => self.say("You need a pick: 2 branches, 2 stones and 3 grass twine [K]", MsgKind::Warn),
                Some(WalkAct::Station) => self.open_craft(),
                Some(WalkAct::Board) => {
                    let stowed = self.stow_pack();
                    self.sfx(Cue::Row);
                    self.walker = None;
                    self.renderer.walk = None;
                    self.world.return_aboard();
                    self.renderer.set_mode(crate::render::CamMode::Deck);
                    self.say(format!("You row back out and climb aboard{}", stowed), MsgKind::Info);
                }
                Some(WalkAct::Hunt(i)) => {
                    let here = walk::tile_center(self.walker.as_ref().unwrap().tile);
                    let kit = self.world.hunt_kit(i, here).map(|k| k.thing);
                    if let Some(t) = kit {
                        self.sfx(Cue::Swing(sounds::weapon_of(t)));
                    }
                    let hunt = self.world.hunt(i, here);
                    if let Ok(h) = &hunt {
                        if kit != Some(Thing::Bolas) {
                            self.sfx(if h.hit { Cue::Hit } else { Cue::Miss });
                        }
                    }
                    match hunt {
                        Ok(h) => self.say(
                            h.text,
                            if h.killed {
                                MsgKind::Good
                            } else if h.hit {
                                MsgKind::Info
                            } else {
                                MsgKind::Warn
                            },
                        ),
                        Err(e) => self.say(e, MsgKind::Warn),
                    }
                    self.drain_events();
                }
                Some(WalkAct::Retrieve(k)) => match self.world.pick_up_dropped(k) {
                    Ok(m) => {
                        self.sfx(Cue::PickUp(Pick::Item));
                        self.say(m, MsgKind::Info)
                    }
                    Err(e) => self.say(e, MsgKind::Warn),
                },
                Some(WalkAct::Fruit(tree)) => match self.world.pick_fruit(tree) {
                    Ok(m) => {
                        self.sfx(Cue::Harvest);
                        self.say(m, MsgKind::Info)
                    }
                    Err(e) => self.say(e, MsgKind::Warn),
                },
                Some(WalkAct::Plot(i)) => self.tend_plot(i),
                Some(WalkAct::Oyster(t)) => match self.world.open_oyster(t) {
                    Ok(m) => {
                        self.sfx(Cue::OysterCrack);
                        self.say(m, MsgKind::Good)
                    }
                    Err(e) => self.say(e, MsgKind::Warn),
                },
                Some(WalkAct::Spear(i)) => match self.world.spear_fish(i) {
                    Ok(c) => {
                        self.sfx(Cue::Swing(Weapon::Spear));
                        if c.hit {
                            self.sfx(Cue::Hit);
                        }
                        self.say(
                            c.text,
                            if c.killed {
                                MsgKind::Good
                            } else if c.hit {
                                MsgKind::Info
                            } else {
                                MsgKind::Warn
                            },
                        )
                    }
                    Err(e) => self.say(e, MsgKind::Warn),
                },
                Some(WalkAct::Swim) => {}
                Some(WalkAct::ClimbAboard) => self.climb_aboard(),
                Some(WalkAct::Wright) => {
                    self.wright_open = true;
                    self.wright_sel = 0;
                }
                Some(WalkAct::NoAxe) => self.say("You need an axe: 2 branches, a stone and 2 grass twine [K]. Or a sword, spear or bow to hunt", MsgKind::Warn),
                Some(WalkAct::Helm) => {
                    self.walker = None;
                    self.renderer.walk = None;
                    self.world.undock();
                    self.renderer.set_mode(crate::render::CamMode::Deck);
                    self.say("You take the wheel and cast off", MsgKind::Info);
                }
                None => self.say("Nothing to do here: the store is at the pier head, the helm aboard", MsgKind::Warn),
            }
        }
    }

    /// Knocked out by the Cyclops: you come to on the beach by your boat.
    pub(super) fn come_to_by_boat(&mut self) {
        self.stop_shore_work();
        let Some(wk) = &self.walker else { return };
        let (Some(l), isl) = (wk.landing, wk.island) else { return };
        if self.world.diver.swimming {
            self.world.swim_leave();
        }
        let nw = Walker::ashore(&self.world, isl, l);
        self.renderer.walk_yaw = nw.facing;
        self.walker = Some(nw);
        self.world.land.walker_at = self.walker.as_ref().map(|w| walk::tile_center(w.tile));
    }

    /// Drop everything you were doing on foot: chopping, mining, breaking a boulder, making
    /// something, and the craft and shipwright menus.
    pub(super) fn stop_shore_work(&mut self) {
        self.chopping = None;
        self.mining = None;
        self.breaking = None;
        self.crafting = None;
        self.craft_more = 0;
        self.craft_open = false;
        self.wright_open = false;
        self.walk_route.clear();
    }

    /// Keep the walk demo's state in step with the world (docked, ejected, new ship...).
    pub(super) fn walk_sync(&mut self) {
        if !self.walk_demo {
            return;
        }
        // where you are on foot, so the animals know to shy away
        self.world.land.walker_at = self.walker.as_ref().map(|w| walk::tile_center(w.tile));
        match self.world.pstate {
            PlayerState::Ashore(isl) => {
                if self.walker.as_ref().map(|w| w.at_hub || w.island != isl).unwrap_or(true) {
                    if let Some((_, at)) = self.pending_landing.take().filter(|(i, _)| *i == isl) {
                        let wk = Walker::ashore(&self.world, isl, at);
                        self.renderer.walk_yaw = wk.facing;
                        self.walker = Some(wk);
                        self.renderer.deck_pitch = 0.18;
                    } else {
                        self.world.return_aboard();
                    }
                }
            }
            PlayerState::Docked(DockSite::Hub(h)) => {
                if self.walker.as_ref().map(|w| !w.at_hub || w.hub != h).unwrap_or(true) {
                    self.go_ashore(h);
                } else if !self.store_open {
                    // a new or swapped ship is warped to the berth
                    self.berth_ship(h);
                }
            }
            // over the side of your ship at sea: the swimmer stays
            PlayerState::Sailing if self.world.voyage.station == crate::voyage::Station::Overboard && self.walker.as_ref().is_some_and(|w| w.open_sea) => {}
            _ => {
                if self.walker.is_some() {
                    // off your feet (sent back out of harbor, rowed off...): whatever you were
                    // doing ashore stops, so it can't finish or pop open on the next landing
                    self.stop_shore_work();
                }
                self.walker = None;
                self.store_open = false;
                if self.deck.is_none() {
                    self.renderer.walk = None;
                }
            }
        }
    }

    /// Space on your feet: jump. You let go of whatever you were working at (the axe, the
    /// pick, the boulder) to do it.
    pub(super) fn jump(&mut self) {
        let Some(wk) = self.walker.as_mut() else { return };
        let sea = self.world.sea.frame_at_tick(self.world.tick, 0.0);
        if wk.jump(&self.world, &sea) {
            self.chopping = None;
            self.mining = None;
            self.breaking = None;
        }
    }

    /// A frame of walking: where WASD points you, or along a planned route from tile center to
    /// tile center.
    pub(super) fn walk_glide(&mut self, dt: f32) {
        let Some(wk) = self.walker.as_mut() else { return };
        let sea = self.world.sea.frame_at_tick(self.world.tick, 0.0);
        let mut want = if self.store_open { None } else { self.walk_dir };
        if want.is_none() && !self.store_open {
            while let Some(&n) = self.walk_route.first() {
                let last = self.walk_route.len() == 1;
                let c = walk::tile_center(n);
                let off = c - wk.pos;
                if wk.tile == n && off.len() < walk::STEP * if last { 0.06 } else { 0.4 } {
                    self.walk_route.remove(0);
                    continue;
                }
                if (n.0 - wk.tile.0).abs() > 1 || (n.1 - wk.tile.1).abs() > 1 {
                    // pushed off the route (or it's blocked): stop and let them choose again
                    self.walk_route.clear();
                    break;
                }
                // full pace between tiles, easing up into the last one
                want = Some(off * (1.0 / (walk::STEP * if last { 0.25 } else { 0.3 })));
                break;
            }
        }
        wk.glide(&self.world, &sea, want, self.walk_run, dt);
    }

    pub(super) fn walk_view(&mut self, alpha: f32, dt: f32) {
        if self.deck_view(alpha, dt) {
            return;
        }
        let Some(wk) = &self.walker else {
            self.renderer.walk = None;
            return;
        };
        let sea = self.renderer.sea_frame(&self.world, alpha);
        let (pos, facing) = wk.pose(&self.world, &sea, alpha);
        let moving = wk.pace();
        // in the air the legs hold their stride rather than running on nothing
        if !wk.hop.airborne() {
            self.walk_phase += dt * stride_rate(moving);
        }
        let next = self.walk_dir.map(|v| walk::tile_of(wk.pos + v * walk::STEP)).filter(|&t| t != wk.tile).or_else(|| self.walk_route.first().copied());
        self.renderer.walk = Some(crate::render::WalkView {
            pos,
            facing,
            phase: self.walk_phase,
            moving,
            tiles: wk.nearby_tiles(&self.world, &sea, 4),
            here: wk.tile,
            next,
            grass: {
                // tufts on the grassy tiles round you, fixed to their tiles
                let mut g = Vec::new();
                let c = wk.tile;
                for dy in -14..=14 {
                    for dx in -14..=14 {
                        let t = (c.0 + dx, c.1 + dy);
                        let h = sg_engine::math::hash01(t.0, t.1, 0x6a55);
                        if dx * dx + dy * dy > 196 || h > 0.4 {
                            continue;
                        }
                        let p = walk::tile_center(t) + sg_engine::math::v2(h - 0.2, sg_engine::math::hash01(t.0, t.1, 0x6a56) - 0.5) * 0.12;
                        let ht = self.world.terrain.mesh_height_at(p);
                        if ht > 0.06 && ht < 0.8 {
                            g.push((sg_engine::math::Vec3::from2(p, ht * crate::render::LAND_Z), h));
                        }
                    }
                }
                g
            },
            chopping: self.chopping.is_some() || self.mining.is_some(),
            landing: wk.landing,
            plank: walk::gangplank(&self.world, wk.hub, &sea),
            ship: walk::moored(&self.world, wk.hub).map(|s| s.id),
            cam_max: {
                // pull the camera in rather than through a wall behind you
                let back = -angle_vec(self.renderer.walk_yaw);
                let mut d = 0.1;
                // ...or into a tree trunk (leaves round the camera aren't drawn)
                let trees: Vec<sg_engine::math::Vec2> = self
                    .world
                    .terrain
                    .props
                    .iter()
                    .enumerate()
                    .filter(|(i, p)| crate::forage::timber(p.kind).is_some() && p.pos.dist(pos.xy()) < 2.6 && !self.world.land.felled(*i))
                    .map(|(_, p)| p.pos)
                    .collect();
                while d < 2.0 && !wk.in_building(pos.xy() + back * d) && !trees.iter().any(|t| t.dist(pos.xy() + back * d) < 0.12) {
                    d += 0.04;
                }
                (d - 0.08).max(0.12)
            },
            swimming: self.world.diver.swimming,
            under: self.world.diver.under,
            headdress: self.world.captain.pack.headdress && self.world.captain.pack.headdress_on,
        });
    }
}

/// How fast the legs swing (radians of stride a second) at a pace (1 a walk, 2 a run).
pub(super) fn stride_rate(pace: f32) -> f32 {
    if pace < 0.05 {
        0.0
    } else if pace <= 1.0 {
        10.5 * pace
    } else {
        10.5 + 5.5 * (pace - 1.0)
    }
}
