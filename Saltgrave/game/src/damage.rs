//! Ship damage: one way in for every kind of harm, and the scars it leaves on the hull.
//!
//! Anything that hurts a ship (a cannonball, a serpent's strike, the kraken's grip, two hulls
//! running together, a storm, a rogue wave, a whirlpool) builds a [`Hit`] and hands it to
//! [`World::damage_ship`]. That applies the hit points, remembers who did it, and leaves
//! [`Scar`]s on the ship where it landed: shot holes, stove-in planks, smashed rail, sucker
//! marks, torn canvas. The renderer draws the scars, and how badly she's hurt overall decides
//! the rest: smoke from below, fire, and a hull that settles and lists as she takes water.
//!
//! Scars are bookkeeping for the eye only. They draw no randomness from the world's RNG (they
//! are placed by hashing), so adding them changes no fight's outcome. Repairs clear them in
//! proportion to the timber that goes back in.

use crate::gunnery::HitPart;
use crate::ship::{Ammo, HullKind, Ship};
use crate::world::{Event, MsgKind, World, Zone};
use sg_engine::math::{hash01, v3, Vec3};

/// What did the damage. Other systems add theirs here and get scars that fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DamageSource {
    /// A ball (or canister) striking a part of the ship.
    Cannon(Ammo, HitPart),
    /// A sea serpent's strike over the rail.
    Serpent,
    /// The kraken's arms crushing the hull.
    Kraken,
    /// The Megalodon's jaws: a great bite out of her side, low down.
    Megalodon,
    /// Running into (or being run into by) another hull. `ram` is the ship whose bow struck.
    Collision { ram: bool },
    /// Wind and sea in a storm: sprung planks and torn canvas.
    Storm,
    /// A rogue wave breaking over her: smashed rail and stove planks.
    Wave,
    /// Dragged and wrenched in a whirlpool.
    Whirlpool,
    /// Anything else (scripted events, scuttling...).
    Other,
}

impl DamageSource {
    /// A short word for logs and floating text.
    pub fn name(self) -> &'static str {
        match self {
            DamageSource::Cannon(..) => "shot",
            DamageSource::Serpent => "serpent",
            DamageSource::Kraken => "kraken",
            DamageSource::Megalodon => "megalodon",
            DamageSource::Collision { .. } => "collision",
            DamageSource::Storm => "storm",
            DamageSource::Wave => "wave",
            DamageSource::Whirlpool => "whirlpool",
            DamageSource::Other => "damage",
        }
    }
}

/// One dose of harm to one ship.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub source: DamageSource,
    pub hull: f32,
    pub sails: f32,
    pub crew: f32,
    /// Where it struck, in the ship's own frame (x to the bow, y to starboard, z up from the
    /// waterline), if known. Without it the scar goes somewhere that suits the source.
    pub at: Option<Vec3>,
    /// The ship responsible, if any (credited as `last_hit_by`).
    pub by: Option<u32>,
}

impl Hit {
    pub fn new(source: DamageSource) -> Hit {
        Hit { source, hull: 0.0, sails: 0.0, crew: 0.0, at: None, by: None }
    }
    pub fn hull(mut self, hp: f32) -> Hit {
        self.hull = hp;
        self
    }
    pub fn sails(mut self, hp: f32) -> Hit {
        self.sails = hp;
        self
    }
    pub fn crew(mut self, n: f32) -> Hit {
        self.crew = n;
        self
    }
    pub fn at(mut self, local: Vec3) -> Hit {
        self.at = Some(local);
        self
    }
    pub fn by(mut self, ship: u32) -> Hit {
        if ship != 0 {
            self.by = Some(ship);
        }
        self
    }
}

/// What a scar looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScarKind {
    /// A round shot hole through the planking, ringed with splinters.
    Hole,
    /// A big ragged breach: a serpent's jaws or a wave stoving her in.
    Breach,
    /// Crushed, sprung planks: collisions, the kraken's squeeze, storm strain.
    Stove,
    /// A smashed stretch of bulwark and rail.
    Rail,
    /// A ring of round sucker marks and a crushed welt where an arm gripped.
    Sucker,
    /// A hole or rip in a sail. `mast` is which mast's canvas.
    Sail,
    /// Blackened, scorched wood where something burned.
    Scorch,
}

/// One mark on a ship, in her own frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scar {
    pub kind: ScarKind,
    /// Along the keel, as a fraction of the half-length (-1 stern .. 1 bow).
    pub u: f32,
    /// Side: -1 port, 1 starboard (0 for the deck or the rig).
    pub side: f32,
    /// Height as a fraction of the freeboard (0 waterline .. 1 rail). For `Sail`, the spot
    /// down the canvas (0 head .. 1 foot).
    pub z: f32,
    /// Radius in world units.
    pub size: f32,
    /// Which mast, for sail scars.
    pub mast: u8,
    /// A per-scar number for jagged shapes.
    pub seed: u32,
}

/// Below this closing speed (world units a tick; full sail is ~1) two hulls just bump.
pub const RAM_MIN_SPEED: f32 = 0.3;
/// Ticks after a collision before either hull can be hurt by another.
pub const RAM_COOLDOWN: u32 = 6;

/// Most scars a ship carries; the oldest small ones go first.
pub const MAX_SCARS: usize = 28;
/// Hull scars at a wrecked hull (fewer when lightly hurt), so repairs clear them.
const HULL_SCAR_BUDGET: f32 = 22.0;
const SAIL_SCAR_BUDGET: f32 = 10.0;

/// The visible damage a ship carries.
#[derive(Clone, Debug, Default)]
pub struct Damage {
    pub scars: Vec<Scar>,
    /// Seconds of fire still burning on deck (purely visual).
    pub fire: f32,
    /// Which side she takes water on (-1 port .. 1 starboard): the side holed lowest.
    pub list: f32,
    /// Hull and sail harm since the last scar, so steady small damage still marks her.
    pub(crate) acc_hull: f32,
    pub(crate) acc_sail: f32,
    pub(crate) count: u32,
}

impl Damage {
    pub fn hull_scars(&self) -> usize {
        self.scars.iter().filter(|s| s.kind != ScarKind::Sail).count()
    }
    pub fn sail_scars(&self) -> usize {
        self.scars.iter().filter(|s| s.kind == ScarKind::Sail).count()
    }

    fn rnd(&self, ship: u32, k: i32) -> f32 {
        hash01(ship as i32, self.count as i32 * 31 + k, 0x5ca2)
    }

    fn push(&mut self, s: Scar) {
        if self.scars.len() >= MAX_SCARS {
            // drop the smallest of the oldest half
            let half = (self.scars.len() / 2).max(1);
            let i = (0..half).min_by(|&a, &b| self.scars[a].size.partial_cmp(&self.scars[b].size).unwrap()).unwrap_or(0);
            self.scars.remove(i);
        }
        self.scars.push(s);
        self.count = self.count.wrapping_add(1);
    }

    /// Mark a ship of this hull for a hit.
    /// Returns whether it left a new mark on the hull.
    pub fn record(&mut self, ship: u32, kind: HullKind, hit: &Hit) -> bool {
        let before = self.count;
        let sp = kind.spec();
        let (hull_max, sail_max, masts) = (sp.hull, sp.sails, kind.masts());
        let (half_len, freeboard) = (sp.length * 0.5, sp.freeboard);
        let small = hull_max * 0.035;
        self.acc_hull += hit.hull.max(0.0);
        self.acc_sail += hit.sails.max(0.0);
        let r = |d: &Damage, k: i32| d.rnd(ship, k);
        let at = hit.at;
        // side and place from the strike point, else picked to suit the source
        let side_of = |d: &Damage| match at {
            Some(p) if p.y.abs() > 0.01 => p.y.signum(),
            _ => {
                if r(d, 1) < 0.5 {
                    -1.0
                } else {
                    1.0
                }
            }
        };
        let u_of = |d: &Damage, half_len: f32| match at {
            Some(p) => (p.x / half_len.max(0.1)).clamp(-0.92, 0.92),
            None => r(d, 2) * 1.6 - 0.8,
        };
        let z_of = |d: &Damage, freeboard: f32, lo: f32, hi: f32| match at {
            Some(p) => (p.z / freeboard.max(0.05)).clamp(lo, hi),
            None => lo + (hi - lo) * r(d, 3),
        };
        let hull_scar = |d: &mut Damage, kind: ScarKind, z_lo: f32, z_hi: f32, size: f32| {
            let s = Scar {
                kind,
                u: u_of(d, half_len),
                side: side_of(d),
                z: z_of(d, freeboard, z_lo, z_hi),
                size: size * (0.85 + 0.3 * r(d, 4)),
                mast: 0,
                seed: hash01(ship as i32, d.count as i32, 0x77).to_bits(),
            };
            d.push(s);
            d.acc_hull = 0.0;
        };
        match hit.source {
            DamageSource::Cannon(Ammo::Round, HitPart::Hull) => hull_scar(self, ScarKind::Hole, 0.3, 0.9, 0.045),
            DamageSource::Cannon(Ammo::Round, HitPart::Waterline) => hull_scar(self, ScarKind::Hole, 0.06, 0.3, 0.05),
            DamageSource::Cannon(Ammo::Round, HitPart::Deck) | DamageSource::Cannon(Ammo::Chain, HitPart::Deck) => {
                hull_scar(self, ScarKind::Rail, 1.0, 1.0, 0.07)
            }
            DamageSource::Cannon(_, HitPart::Rig) => {}
            DamageSource::Cannon(_, _) => {
                if self.acc_hull >= small {
                    hull_scar(self, ScarKind::Stove, 0.3, 0.9, 0.035);
                }
            }
            DamageSource::Megalodon => {
                hull_scar(self, ScarKind::Breach, 0.0, 0.35, 0.14);
            }
            DamageSource::Serpent => {
                hull_scar(self, ScarKind::Breach, 0.45, 0.85, 0.11);
                hull_scar(self, ScarKind::Rail, 1.0, 1.0, 0.1);
            }
            DamageSource::Kraken => {
                if self.acc_hull >= small {
                    let k = if r(self, 5) < 0.55 { ScarKind::Sucker } else { ScarKind::Stove };
                    hull_scar(self, k, 0.2, 0.95, 0.06);
                }
            }
            DamageSource::Collision { ram } => {
                if hit.hull >= 1.0 {
                    if ram {
                        // her own bow takes it
                        let s = Scar {
                            kind: ScarKind::Stove,
                            u: 0.9,
                            side: side_of(self),
                            z: 0.35 + 0.4 * r(self, 6),
                            size: 0.06,
                            mast: 0,
                            seed: hash01(ship as i32, self.count as i32, 0x78).to_bits(),
                        };
                        self.push(s);
                        self.acc_hull = 0.0;
                    } else {
                        hull_scar(self, ScarKind::Stove, 0.25, 0.8, 0.08);
                        if hit.hull > small * 2.0 {
                            hull_scar(self, ScarKind::Rail, 1.0, 1.0, 0.09);
                        }
                    }
                }
            }
            DamageSource::Storm | DamageSource::Whirlpool | DamageSource::Other => {
                if self.acc_hull >= small {
                    hull_scar(self, ScarKind::Stove, 0.15, 0.9, 0.04);
                }
            }
            DamageSource::Wave => {
                if hit.hull >= small {
                    hull_scar(self, ScarKind::Rail, 1.0, 1.0, 0.12);
                }
                if self.acc_hull >= small {
                    hull_scar(self, ScarKind::Breach, 0.5, 0.9, 0.08);
                }
            }
        }
        // canvas: chain shot and shot through the rig rip it; storms tear it a little at a time
        let rip = sail_max * 0.06;
        if masts > 0 && (self.acc_sail >= rip || matches!(hit.source, DamageSource::Cannon(_, HitPart::Rig)) && hit.sails > 0.5) {
            let chain = matches!(hit.source, DamageSource::Cannon(Ammo::Chain, _));
            let s = Scar {
                kind: ScarKind::Sail,
                u: r(self, 7) * 2.0 - 1.0,
                side: 0.0,
                z: 0.15 + 0.7 * r(self, 8),
                size: if chain { 0.2 } else { 0.11 } * (0.8 + 0.4 * r(self, 9)),
                mast: ((r(self, 10) * masts as f32) as u8).min(masts - 1),
                seed: hash01(ship as i32, self.count as i32, 0x79).to_bits(),
            };
            self.push(s);
            self.acc_sail = 0.0;
        }
        // heavy shot and monster strikes can start a fire on deck for a while
        let heavy = match hit.source {
            DamageSource::Cannon(Ammo::Round, HitPart::Deck) => true,
            DamageSource::Cannon(Ammo::Round, HitPart::Hull) => r(self, 11) < 0.25,
            _ => false,
        };
        if heavy {
            self.fire = self.fire.max(6.0 + 6.0 * r(self, 12));
            let s = Scar {
                kind: ScarKind::Scorch,
                u: u_of(self, half_len),
                side: 0.0,
                z: 1.0,
                size: 0.07 + 0.05 * r(self, 13),
                mast: 0,
                seed: hash01(ship as i32, self.count as i32, 0x7c).to_bits(),
            };
            self.push(s);
        }
        let hull_marked = self.scars.iter().rev().take((self.count.wrapping_sub(before)) as usize).any(|s| s.kind != ScarKind::Sail);
        self.update_list();
        hull_marked
    }

    /// Drop scars to match the damage that's left (after a repair), keeping the newest.
    pub fn heal_to(&mut self, hull_ratio: f32, sail_ratio: f32) {
        let keep_hull = ((1.0 - hull_ratio).max(0.0) * HULL_SCAR_BUDGET).ceil() as usize;
        let keep_sail = ((1.0 - sail_ratio).max(0.0) * SAIL_SCAR_BUDGET).ceil() as usize;
        let mut h = self.hull_scars();
        let mut s = self.sail_scars();
        self.scars.retain(|x| {
            if x.kind == ScarKind::Sail {
                if s > keep_sail {
                    s -= 1;
                    return false;
                }
            } else if h > keep_hull {
                h -= 1;
                return false;
            }
            true
        });
        if hull_ratio >= 0.999 {
            self.fire = 0.0;
            self.acc_hull = 0.0;
        }
        if sail_ratio >= 0.999 {
            self.acc_sail = 0.0;
        }
        self.update_list();
    }

    /// A ship that arrives damaged with no record of how (out of storage, say) gets scars to
    /// match, placed by hashing her id.
    pub fn fill_to(&mut self, ship: u32, hull_ratio: f32, sail_ratio: f32, masts: u8) {
        let want_hull = ((1.0 - hull_ratio).max(0.0) * HULL_SCAR_BUDGET * 0.6) as usize;
        let want_sail = ((1.0 - sail_ratio).max(0.0) * SAIL_SCAR_BUDGET * 0.6) as usize;
        let mut k = 0;
        while self.hull_scars() < want_hull && k < 64 {
            k += 1;
            let kind = [ScarKind::Hole, ScarKind::Stove, ScarKind::Hole, ScarKind::Rail][(self.rnd(ship, 20) * 4.0) as usize % 4];
            let s = Scar {
                kind,
                u: self.rnd(ship, 21) * 1.7 - 0.85,
                side: if self.rnd(ship, 22) < 0.5 { -1.0 } else { 1.0 },
                z: if kind == ScarKind::Rail { 1.0 } else { 0.15 + 0.7 * self.rnd(ship, 23) },
                size: 0.045,
                mast: 0,
                seed: hash01(ship as i32, self.count as i32, 0x7a).to_bits(),
            };
            self.push(s);
        }
        while masts > 0 && self.sail_scars() < want_sail && k < 128 {
            k += 1;
            let s = Scar {
                kind: ScarKind::Sail,
                u: self.rnd(ship, 24) * 2.0 - 1.0,
                side: 0.0,
                z: 0.15 + 0.7 * self.rnd(ship, 25),
                size: 0.08,
                mast: ((self.rnd(ship, 26) * masts as f32) as u8).min(masts - 1),
                seed: hash01(ship as i32, self.count as i32, 0x7b).to_bits(),
            };
            self.push(s);
        }
        self.update_list();
    }

    fn update_list(&mut self) {
        // low holes let the sea in: she lists toward the side holed lowest and most
        let mut l = 0.0;
        for s in &self.scars {
            if s.kind != ScarKind::Sail && s.kind != ScarKind::Rail {
                l += s.side * (1.0 - s.z).max(0.0) * (s.size / 0.05);
            }
        }
        self.list = (l / 4.0).clamp(-1.0, 1.0);
    }

    /// Let fires burn down (seconds).
    pub fn tick(&mut self, dt: f32) {
        self.fire = (self.fire - dt).max(0.0);
    }
}

/// Visual state derived from how badly she's hurt, for the renderer.
pub struct Wounds {
    /// How far she has settled, in world units below her normal waterline.
    pub settle: f32,
    /// Extra heel, radians (+ = starboard down), from water in her.
    pub list: f32,
    /// 0..1: smoke from below decks.
    pub smoke: f32,
    /// 0..1: flames on deck.
    pub fire: f32,
}

impl Ship {
    /// How her damage shows, from her hit points and scars.
    pub fn wounds(&self) -> Wounds {
        let h = 1.0 - self.hull_ratio();
        let settle = h.powf(1.6) * self.spec().freeboard * 0.3;
        let list = self.damage.list * h.powf(1.3) * 9f32.to_radians();
        let smoke = ((h - 0.6) / 0.3).clamp(0.0, 1.0);
        let burning = (self.damage.fire / 4.0).min(1.0);
        let fire = burning.max(((h - 0.78) / 0.2).clamp(0.0, 1.0));
        Wounds { settle, list, smoke: smoke.max(burning * 0.7), fire }
    }
}

impl World {
    /// Apply a hit to ship `ti` and mark her for it, without sinking her even if her hull is
    /// gone (callers that resolve a whole volley at once sink her afterwards). Returns whether
    /// her hull is now spent.
    pub fn apply_damage(&mut self, ti: usize, hit: Hit) -> bool {
        let now = self.tick;
        let s = &mut self.ships[ti];
        // plate over her hull takes some of it (`upgrades::PLATES`)
        let mut hit = hit;
        hit.hull *= crate::upgrades::plate_factor(s, hit.source);
        s.hull_hp -= hit.hull;
        s.sails_hp = (s.sails_hp - hit.sails).max(0.0);
        s.crew = (s.crew - hit.crew).max(0.0);
        if let Some(by) = hit.by {
            s.last_hit_by = Some(by);
        }
        if hit.by.is_some() || matches!(hit.source, DamageSource::Cannon(..)) {
            s.last_hit_tick = now;
        }
        let (id, kind) = (s.id, s.kind);
        let marked = s.damage.record(id, kind, &hit);
        // hands cut down, crushed or carried over the side bleed into the sea
        if hit.crew > 0.0 {
            let c = self.ships[ti].center();
            self.spill_blood(c, hit.crew * crate::blood::PER_HAND);
        }
        // shot makes its own burst where it lands; a new wound from anything else throws timber
        if marked && !matches!(hit.source, DamageSource::Cannon(..) | DamageSource::Storm) {
            let s = &self.ships[ti];
            let (c, a) = s.pose(1.0);
            let fwd = sg_engine::math::angle_vec(a);
            let sc = *s.damage.scars.last().unwrap();
            let local = hit.at.unwrap_or(v3(sc.u * s.spec().length * 0.5, sc.side * s.spec().beam * 0.5, sc.z * s.spec().freeboard));
            let p = c + fwd * local.x + fwd.perp() * local.y;
            self.events.push(Event::Wreckage { pos: Vec3::from2(p, local.z.max(0.05)), size: (hit.hull / 6.0).clamp(0.6, 3.0) });
        }
        self.ships[ti].hull_hp <= 0.0
    }

    /// Apply a hit to ship `ti`, show it, and start her sinking if that finished her.
    /// This is the one entry point for damage from anything but massed gunfire.
    pub fn damage_ship(&mut self, ti: usize, hit: Hit) -> bool {
        if ti >= self.ships.len() || !self.ships[ti].alive {
            return false;
        }
        let spent = self.apply_damage(ti, hit);
        if spent && self.ships[ti].sinking.is_none() {
            self.begin_sinking(ti);
        }
        spent
    }

    /// Ship `ri`'s bow, making `v` world units a tick, has run into ship `ti`. Both hulls
    /// take it, in proportion to the speed they met at and how heavy the other one is: a
    /// galleon shrugs off a sloop, the sloop does not shrug off a galleon. Slow bumps
    /// (coming alongside, jostling in harbor) do no harm, nor does friendly AI traffic
    /// nudging itself in the lanes.
    pub(crate) fn collide(&mut self, ri: usize, ti: usize, v: f32) {
        let (r, t) = (&self.ships[ri], &self.ships[ti]);
        if r.ram_cd > 0 || t.ram_cd > 0 || r.cover > 0 || t.cover > 0 || !t.alive || t.sinking.is_some() {
            return;
        }
        if self.zone_at(t.center()) == Zone::Harbor {
            return;
        }
        // friendly traffic in the lanes jostles and gives way; only you, and ships at war
        // with each other, come together hard enough to hurt
        if r.id != self.player && t.id != self.player && !self.hostile(r, t) {
            return;
        }
        // nor do your consorts and you, keeping station in company (see `holdings.rs`)
        if r.faction == t.faction && (self.estate.fleet.contains(&r.id) || self.estate.fleet.contains(&t.id)) {
            return;
        }
        // closing speed: hers, plus whatever of the other's way carries her onto the bow
        let head_on = (-t.facing.vec().dot(r.facing.vec())).max(0.0);
        let closing = v + head_on * t.speed_now.min(1.5);
        if closing < RAM_MIN_SPEED {
            return;
        }
        let (mr, mt) = (r.spec().hull, t.spec().hull);
        let e = closing * closing * 12.0;
        let to_t = (3.0 + e * (mr / mt).sqrt()).min(mt * 0.4);
        // a bow is built to take a knock better than a side
        let to_r = (e * (mt / mr).sqrt() * 0.45).min(mr * 0.4);
        let (rid, tid) = (r.id, t.id);
        // where her stem struck the other's side, in the other's frame
        let bow = r.center() + r.facing.vec() * (r.spec().length * 0.5);
        let d = bow - t.center();
        let tf = t.facing.vec();
        let at_t = v3(d.dot(tf), d.dot(tf.perp()).clamp(-t.spec().beam * 0.5, t.spec().beam * 0.5), t.spec().freeboard * 0.5);
        let side_r = if (t.center() - r.center()).dot(r.facing.vec().perp()) >= 0.0 { 0.02 } else { -0.02 };
        let at_r = v3(r.spec().length * 0.48, side_r, r.spec().freeboard * 0.5);
        let (rname, tname) = (r.name.clone(), t.name.clone());
        self.ships[ri].ram_cd = RAM_COOLDOWN;
        self.ships[ti].ram_cd = RAM_COOLDOWN;
        self.events.push(Event::Clash { pos: bow });
        let sunk_t = self.damage_ship(ti, Hit::new(DamageSource::Collision { ram: false }).hull(to_t).at(at_t).by(rid));
        let sunk_r = self.damage_ship(ri, Hit::new(DamageSource::Collision { ram: true }).hull(to_r).at(at_r).by(tid));
        for (id, dmg) in [(tid, to_t), (rid, to_r)] {
            if dmg >= 1.0 {
                if let Some(s) = self.ship(id) {
                    let pos = s.center();
                    self.events.push(Event::Float { pos, text: format!("-{:.0}", dmg), color: 0xff6a4a });
                }
            }
        }
        if rid == self.player {
            self.msg(format!("You ram the {}! Timbers crack along her side.", tname), if sunk_t { MsgKind::Good } else { MsgKind::Warn });
            if let Some(a) = self.ais.iter_mut().find(|a| a.ship == tid) {
                a.provoke(rid);
            }
        } else if tid == self.player {
            self.msg(format!("The {} runs into us! Her bow stoves in our planking.", rname), MsgKind::Bad);
        }
        let _ = sunk_r;
    }

    /// After hit points come back (repairs, a refit), clear the scars to match.
    pub fn heal_scars(&mut self, ti: usize) {
        let s = &mut self.ships[ti];
        let (h, sr) = (s.hull_ratio(), s.sail_ratio());
        s.damage.heal_to(h, sr);
        let (id, masts) = (s.id, s.kind.masts());
        s.damage.fill_to(id, h, sr, masts);
    }
}
