//! The debug panel's world-side tools: move your ship anywhere, god mode, hand out goods and
//! gear, and put a pirate band to sea round you. The client's panel (`game/debug.rs`) calls
//! these; nothing here runs unless it's asked for (god mode's `god_tick` does nothing while
//! it's off).

use crate::forage::Thing;
use crate::items::Item;
use crate::ship::{tile_center, tile_of};
use crate::voyage::Station;
use crate::world::{MsgKind, PlayerState, World};
use sg_engine::math::{angle_vec, Dir8, Vec2};

/// Gear the panel can drop into the captain's pack, in the order it cycles through them.
pub const PACK_GEAR: &[Thing] =
    &[Thing::Sword, Thing::Spear, Thing::Bow, Thing::IronAxe, Thing::IronPick, Thing::Wheelbarrow, Thing::SaltedMeat, Thing::Hide, Thing::Fur];

impl World {
    /// God mode: the captain and their ship are topped back up every tick (and `begin_sinking`
    /// and `hits_you` won't touch them at all).
    pub(crate) fn god_tick(&mut self) {
        if !self.god_mode {
            return;
        }
        if let Some(i) = self.ships.iter().position(|s| s.id == self.player && s.alive) {
            let s = &mut self.ships[i];
            let sp = s.spec();
            let hurt = s.hull_hp < sp.hull || s.sails_hp < sp.sails;
            s.hull_hp = sp.hull;
            s.sails_hp = sp.sails;
            s.crew = s.crew.max(sp.crew);
            s.sinking = None;
            s.damage.fire = 0.0;
            if hurt {
                self.heal_scars(i);
            }
        }
        self.giants.you_hp = crate::monsters::cyclops::YOU_HP;
        self.diver.breath = self.breath_max();
        if let Some(m) = self.crew.mutiny.as_mut() {
            m.you_hp = crate::crew::YOU_HP;
        }
    }

    /// Put the player's ship (and their consorts round her) at the nearest open water to `to`,
    /// wherever that is on the map. Ashore, docked or over the side, the captain is brought
    /// aboard first. The course, the anchor and any work in hand are dropped.
    pub fn debug_teleport(&mut self, to: Vec2) -> Result<String, String> {
        if self.player == 0 {
            return Err("You've no ship to move".into());
        }
        match self.pstate {
            PlayerState::Captive { .. } | PlayerState::Captor { .. } => return Err("Not while there's a captive to deal with".into()),
            PlayerState::Ashore(_) => self.return_aboard(),
            PlayerState::Docked(_) => self.undock(),
            PlayerState::Sailing => {}
        }
        if self.voyage.station == Station::Overboard {
            self.climb_aboard();
        }
        let Some(me) = self.player_ship() else { return Err("You've no ship to move".into()) };
        let (kind, facing) = (me.kind, me.facing);
        let m = crate::terrain::MAP as f32;
        let to = sg_engine::math::v2(to.x.clamp(4.0, m - 4.0), to.y.clamp(4.0, m - 4.0));
        let Some(spot) = self.find_spot_ignoring(tile_of(to), kind, facing, self.player) else {
            return Err("There's no open water near there for her".into());
        };
        let pid = self.player;
        self.place_ship(pid, spot, facing);
        self.voyage.course = None;
        self.voyage.anchor = None;
        self.work = None;
        self.escort_wait = None;
        self.flare_wait = None;
        self.boardings.retain(|b| b.a != pid && b.b != pid);
        // the fleet keeps station: each consort a little astern of her
        let fleet = self.estate.fleet.clone();
        for (k, id) in fleet.into_iter().enumerate() {
            let Some(c) = self.ship(id) else { continue };
            let ck = c.kind;
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            let near = tile_center(spot) - facing.vec() * (6.0 + 3.0 * k as f32) + facing.rot(2).vec() * (3.0 * side);
            if let Some(p) = self.find_spot_ignoring(tile_of(near), ck, facing, id) {
                self.place_ship(id, p, facing);
            }
        }
        let at = tile_center(spot);
        Ok(format!("Your ship is now at {}", self.coords(at)))
    }

    /// Set a ship down somewhere new, stopped, with nothing carried over from where she was.
    fn place_ship(&mut self, id: u32, pos: (i32, i32), facing: Dir8) {
        let Some(s) = self.ship_mut(id) else { return };
        s.pos = pos;
        s.prev_pos = pos;
        s.set_facing(facing);
        s.prev_facing = facing;
        s.sail = 0;
        s.sub = Vec2::ZERO;
        s.rudder = 0.0;
        s.settle();
        s.way = 0.0;
        s.boarding = None;
    }

    /// Open water a little way off the player's ship for something to put to sea at: ahead of
    /// her if there's water there, swinging out to either side. With where she is.
    fn debug_spot_ahead(&self) -> Result<(Vec2, Vec2), String> {
        let Some(me) = self.player_ship() else { return Err("You need to be at sea for that".into()) };
        let (c, fwd) = (me.center(), me.facing.vec());
        // (headings: 0 is north, as `angle_vec` reads them)
        let a0 = fwd.x.atan2(-fwd.y);
        (0..13)
            .flat_map(|k| {
                let off = ((k + 1) / 2) as f32 * 0.5 * if k % 2 == 0 { 1.0 } else { -1.0 };
                [30.0, 22.0, 40.0].map(move |d| (off, d))
            })
            .map(|(off, d)| c + angle_vec(a0 + off) * d)
            .find(|&p| self.terrain.height_at(p) < -0.4)
            .map(|p| (p, c))
            .ok_or_else(|| "There's no open water round you for them".to_string())
    }

    /// Put a pirate band to sea a little way off the player's ship, coming for her: a flagship
    /// and a consort of the hulls pirates sail, fully manned. Returns what to tell the player.
    pub fn debug_pirates_near_you(&mut self) -> Result<String, String> {
        let (at, c) = self.debug_spot_ahead()?;
        let facing = Dir8::from_vec(c - at);
        let kinds = [self.pirate_cfg.hulls[1], self.pirate_cfg.hulls[0]];
        let Some(id) = self.debug_band_fleet(&kinds, at, facing) else {
            return Err("No room for a band to put to sea here".into());
        };
        let name = self.bands.iter().find(|b| b.id == id).map(|b| b.name.clone()).unwrap_or_default();
        Ok(format!("Sails on the horizon: {} are bearing down on you.", name))
    }

    /// Put a privateer to sea a little way off the player's ship: a warship of the company
    /// whose hub is nearest (or the next with a ship laid up). With `hunt`, that company goes
    /// to war with you first, so she comes for you; without, she's at peace and sails home.
    pub fn debug_privateer_near_you(&mut self, hunt: bool) -> Result<String, String> {
        let (at, c) = self.debug_spot_ahead()?;
        let hub = self.terrain.nearest_hub(c);
        let n = self.crown.companies.len();
        if n == 0 {
            return Err("There are no privateer companies".into());
        }
        let first = self.crown.companies.iter().position(|co| self.crown.company_at(hub).is_some_and(|h| h.id == co.id)).unwrap_or(0);
        for k in 0..n {
            let ci = (first + k) % n;
            let id = self.crown.companies[ci].id;
            let was = self.crown.companies[ci].at_war_with_you;
            if hunt {
                self.crown.companies[ci].at_war_with_you = true;
            }
            if let Some(sid) = self.debug_privateer_near(id, at, true) {
                let co = &self.crown.companies[ci];
                let ship = self.ship(sid).map(|s| s.name.clone()).unwrap_or_default();
                return Ok(if hunt {
                    format!("{} are at war with you: their {} is coming for you.", co.name, ship)
                } else {
                    format!("{}'s {} puts to sea nearby.", co.name, ship)
                });
            }
            self.crown.companies[ci].at_war_with_you = was;
        }
        Err("Every privateer company's ships are out or still on the slip".into())
    }

    /// Goods straight into the hold (over the ship's capacity if need be).
    pub fn debug_give(&mut self, item: Item, n: u32) -> Result<String, String> {
        let pid = self.player;
        let Some(s) = self.ship_mut(pid) else { return Err("You need a ship to stow goods in".into()) };
        s.hold.add(item, n);
        Ok(format!("{} x{} stowed in the hold.", item.name(), n))
    }

    /// A thing into the captain's pack (if there's a slot for it).
    pub fn debug_give_pack(&mut self, t: Thing) -> Result<String, String> {
        if self.captain.pack.add(t) {
            Ok(format!("A {} is in your pack.", t.name().to_lowercase()))
        } else {
            Err("Your pack is full".into())
        }
    }

    /// Hull, sails and crew back to full, and a good load of shot, powder and rations.
    pub fn debug_resupply(&mut self) -> Result<String, String> {
        let pid = self.player;
        let Some(i) = self.ships.iter().position(|s| s.id == pid && s.alive) else { return Err("You've no ship to refit".into()) };
        let s = &mut self.ships[i];
        let sp = s.spec();
        s.hull_hp = sp.hull;
        s.sails_hp = sp.sails;
        s.crew = s.crew.max(sp.crew);
        s.sinking = None;
        s.damage.fire = 0.0;
        let g = sp.guns.max(2);
        for (item, n) in [(Item::Powder, g * 20), (Item::RoundShot, g * 16), (Item::ChainShot, g * 4), (Item::Grape, g * 4), (Item::Rations, 40)] {
            s.hold.add(item, n);
        }
        self.heal_scars(i);
        self.msg("The shipwright's fairies have been: she's whole, fully manned and stocked.", MsgKind::Good);
        Ok(String::new())
    }
}
