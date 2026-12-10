//! Listening to the world change, frame by frame: everything the director hears by watching
//! rather than being told. Your ship (sails, anchor, guns run out, running aground, the hull
//! working in a seaway), the water round you when you swim, your rod, the beasts on the island
//! and the life in the sea, the Crown harbours and the wild islands' birds and insects, more of
//! each monster's moments, and the mood the music should be in.
//!
//! [`Ears`] is what's remembered between frames. Each part starts quiet: the first time it
//! sees something it only notes it, so loading a game, or a test, isn't greeted by a burst.

use super::creatures::{self, Mood as Call};
use super::music::Mood;
use super::*;
use crate::forage::Animal;
use crate::world::DockSite;
use sg_engine::math::angle_vec;

/// What one beast was doing last frame.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct BeastSeen {
    hp: u8,
    dead: bool,
    fury: bool,
    fleeing: bool,
    /// Director clock when it last called (it won't call again for a while).
    called: f32,
}

/// Everything the scene listener remembers between frames.
#[derive(Clone, Debug, Default)]
pub(super) struct Ears {
    started: bool,
    // your ship
    ship: Option<u32>,
    sail: u8,
    anchored: bool,
    reload: [u32; 2],
    ammo: u8,
    aground: bool,
    sails_hp: f32,
    pstate: u8,
    glass: bool,
    // in the water
    swimming: bool,
    under: bool,
    diver_hurt: u32,
    // the rod and the crew's lines
    rod: u8,
    landed: u64,
    hauled: u64,
    // the ship's company, and you
    boardings: usize,
    order: Option<crate::crew::Order>,
    mutiny: bool,
    deaths: u32,
    raids: usize,
    you_hp: f32,
    // life
    island: Option<(usize, usize)>,
    beasts: Vec<BeastSeen>,
    sea: Vec<(u32, f32)>,
    // monsters' finer moments
    kraken_hold: Option<u8>,
    cyclops_act: Option<u8>,
    cyclops_walked: f32,
    cyclops_at: Option<Vec2>,
    ghost_phase: Option<u8>,
    // when (director clock) each kind of thing may next be heard
    next_call: f32,
    next_gull: f32,
    next_chorus: f32,
    next_town: f32,
    next_creak: f32,
    next_song: f32,
    next_dolphin: f32,
    next_beat: f32,
    next_haunt: f32,
    next_strain: f32,
    next_hiss: f32,
}

/// How far (world units) creatures are listened for.
const HEAR_BEASTS: f32 = 22.0;
const HEAR_SEA: f32 = 35.0;

impl SoundDirector {
    /// Everything heard by watching, once a frame (after the beds).
    pub(super) fn scene(&mut self, w: &World) {
        let first = !self.ears.started;
        self.ears.started = true;
        self.ship(w, first);
        self.water(w, first);
        self.people(w, first);
        self.beasts(w, first);
        self.sea_life(w, first);
        self.places(w);
        self.monster_moments(w, first);
    }

    /// Your ship: sails, anchor, the guns, the ground under her keel, and her timbers working.
    fn ship(&mut self, w: &World, first: bool) {
        let Some(s) = w.player_ship() else {
            self.ears.ship = None;
            return;
        };
        let at = Some(s.center());
        let same = self.ears.ship == Some(s.id) && !first;
        let anchored = w.at_anchor(s.id);
        let ammo = s.ammo as u8;
        let aground = s.aground_cd > 0;
        let pstate = match w.pstate {
            PlayerState::Sailing => 0,
            PlayerState::Docked(DockSite::Hub(_)) => 1,
            PlayerState::Docked(_) => 2,
            PlayerState::Ashore(_) => 3,
            _ => 4,
        };
        if same {
            if s.sail != self.ears.sail {
                let snd = sails(s.sail > self.ears.sail, &mut self.rng);
                self.play(snd, at, NEAR_SMALL * 1.5);
            }
            if anchored != self.ears.anchored {
                let snd = anchor(anchored, &mut self.rng);
                self.play(snd, at, NEAR_SMALL * 1.5);
            }
            for side in 0..2 {
                if self.ears.reload[side] > 0 && s.reload[side] == 0 && w.pstate == PlayerState::Sailing {
                    let snd = guns_run_out(&mut self.rng);
                    self.play(snd, at, NEAR_SMALL);
                }
            }
            if ammo != self.ears.ammo {
                self.play(shot_clank(), at, NEAR_SMALL);
            }
            if aground && !self.ears.aground {
                self.play(grounding(), at, NEAR_GUN);
            }
            if s.sails_hp < self.ears.sails_hp - 2.0 {
                let snd = canvas_rip(&mut self.rng);
                self.play(snd, at, NEAR_SMALL * 1.5);
            }
            // coming alongside, casting off
            if pstate != self.ears.pstate {
                match (self.ears.pstate, pstate) {
                    (0, 1) | (0, 2) => {
                        self.play(mooring(), at, NEAR_SMALL * 1.5);
                        if pstate == 1 {
                            let mut b = bell(2);
                            b.delay = 1.2;
                            b.gain *= 0.6;
                            self.play(b, at, NEAR_GUN);
                        }
                    }
                    (1, 0) | (2, 0) | (3, 0) => {
                        let snd = sails(true, &mut self.rng);
                        self.play(snd, at, NEAR_SMALL * 1.5);
                    }
                    _ => {}
                }
            }
        }
        self.ears.ship = Some(s.id);
        self.ears.sail = s.sail;
        self.ears.anchored = anchored;
        self.ears.reload = s.reload;
        self.ears.ammo = ammo;
        self.ears.aground = aground;
        self.ears.sails_hp = s.sails_hp;
        self.ears.pstate = pstate;
        // her timbers working in a seaway: more often and louder the bigger the sea
        let aboard = matches!(w.pstate, PlayerState::Sailing) && !w.diver.swimming;
        if aboard && self.clock >= self.ears.next_creak && self.clock > 0.0 {
            let force = w.sea.force_at(s.center()).clamp(0.0, 12.0);
            let k = self.rng.range_f(0.8, 1.2);
            let mut c = creak(&mut self.rng, k);
            c.gain *= 0.5 + force / 10.0;
            self.play_on(Bus::Ambience, c, at, NEAR_SMALL);
            self.ears.next_creak = self.clock + self.rng.range_f(3.0, 9.0) * (1.0 - force / 20.0);
        }
        // the spyglass
        if w.glass_up != self.ears.glass && !first {
            self.cue(Cue::Spyglass, None);
        }
        self.ears.glass = w.glass_up;
    }

    /// In the water: in and out, under and up, short of breath, a bite.
    fn water(&mut self, w: &World, first: bool) {
        let d = &w.diver;
        let at = Some(d.pos);
        if !first {
            if d.swimming && !self.ears.swimming {
                let s = splash(&mut self.rng, 0.8);
                self.play(s, at, NEAR_SMALL);
            }
            if d.under && !self.ears.under {
                self.cue(Cue::Dive, None);
            }
            if !d.under && self.ears.under && d.swimming {
                self.cue(Cue::Gasp, None);
            }
            if d.hurt > self.ears.diver_hurt {
                let b = creatures::blow(crate::wildlife::Blow::Jaws, &mut self.rng);
                self.play(b, at, NEAR_SMALL);
                self.cue(Cue::Hurt, None);
            }
        }
        // short of breath: the heart pounding in your ears
        if d.under && d.breath <= crate::diving::BREATH_WARN && self.clock >= self.ears.next_beat && self.clock > 0.0 {
            self.cue(Cue::Heartbeat, None);
            self.ears.next_beat = self.clock + 0.4 + 0.06 * d.breath as f32;
        }
        // bubbles now and then while you're down there
        if d.under && self.clock > 0.0 && self.rng.chance(0.004) {
            let mut s = Sound::new(cues::bubbles(&mut self.rng, 4, 0.0));
            s.gain = 0.3;
            self.play(s, None, 1.0);
        }
        self.ears.swimming = d.swimming;
        self.ears.under = d.under;
        self.ears.diver_hurt = d.hurt;
        // the rod, and the crew's lines coming in
        use crate::fishing::Rod;
        let rod = match w.fishery.rod {
            Rod::Stowed => 0u8,
            Rod::Cast(_) => 1,
            Rod::Bite(_) => 2,
        };
        let ship_at = w.player_ship().map(|s| s.center());
        let hauled = w.fishery.hauled.iter().copied().max().unwrap_or(0);
        if !first {
            match (self.ears.rod, rod) {
                (0, 1) => self.play(cast_line(), ship_at, NEAR_SMALL),
                (1, 2) => self.play(float_bobs(), ship_at, NEAR_SMALL),
                _ => {}
            }
            if w.fishery.landed > self.ears.landed {
                let snd = reel_in(&mut self.rng);
                self.play(snd, ship_at, NEAR_SMALL);
            }
            if hauled > self.ears.hauled {
                let snd = fish_flop(&mut self.rng);
                self.play(snd, ship_at, NEAR_SMALL);
            }
        }
        self.ears.rod = rod;
        self.ears.landed = w.fishery.landed;
        self.ears.hauled = hauled;
    }

    /// The ship's company and you: boarding, mutiny, your hurts, your death, your cove raided.
    fn people(&mut self, w: &World, first: bool) {
        let me = w.land.walker_at.or_else(|| w.player_ship().map(|s| s.center()));
        let pid = w.player;
        let boardings = w.boardings.iter().filter(|b| b.a == pid || b.b == pid).count();
        let mutiny = w.crew.mutiny.is_some();
        let deaths = w.afterlife.log.deaths;
        let raids = w.estate.raids.len();
        let you_hp = w.giants.you_hp;
        let order = w.crew.order;
        if !first && self.ears.order.is_some_and(|o| o != order) {
            self.cue(Cue::Pipe, None);
        }
        self.ears.order = Some(order);
        if !first {
            if boardings > self.ears.boardings {
                let snd = grapples(&mut self.rng);
                self.play(snd, me, NEAR_SMALL * 2.0);
            }
            if mutiny && !self.ears.mutiny {
                let snd = crowd(1.0, &mut self.rng);
                self.play(snd, me, NEAR_SMALL * 2.0);
                self.play(alarm_bell(), me, NEAR_GUN);
            }
            if deaths > self.ears.deaths {
                self.play(knell(), None, 1.0);
            }
            if raids > self.ears.raids {
                self.play(alarm_bell(), None, 1.0);
            }
            if you_hp < self.ears.you_hp - 0.5 {
                // what bit you, if it was a beast
                let now = w.tick;
                let biter = me.and_then(|p| {
                    w.land
                        .animals
                        .iter()
                        .filter(|a| a.fighting(now) && a.pos.dist(p) < 1.5)
                        .min_by(|a, b| a.pos.dist(p).total_cmp(&b.pos.dist(p)))
                        .map(|a| a.kind)
                });
                if let Some(b) = biter {
                    let s = creatures::bite(b, &mut self.rng);
                    self.play(s, me, NEAR_SMALL);
                }
                self.cue(Cue::Hurt, None);
            }
        }
        self.ears.boardings = boardings;
        self.ears.mutiny = mutiny;
        self.ears.deaths = deaths;
        self.ears.raids = raids;
        self.ears.you_hp = you_hp;
    }

    /// The beasts of the island you're on: they call, take fright, turn on you, cry out when
    /// struck and when they fall.
    fn beasts(&mut self, w: &World, first: bool) {
        let animals = &w.land.animals;
        let key = (animals.first().map(|a| a.island).unwrap_or(usize::MAX), animals.len());
        if self.ears.island != Some(key) || first {
            self.ears.island = Some(key);
            self.ears.beasts = animals.iter().map(|a| seen(a, w.tick, self.clock)).collect();
            return;
        }
        let now = w.tick;
        let ear = self.listener.pos;
        let mut idle: Vec<usize> = Vec::new();
        for (i, a) in animals.iter().enumerate() {
            let was = self.ears.beasts[i];
            let mut now_seen = seen(a, now, was.called);
            let near = a.pos.dist(ear) < HEAR_BEASTS;
            if near {
                let mood = if now_seen.dead && !was.dead {
                    Some(Call::Dies)
                } else if !now_seen.dead && now_seen.hp < was.hp {
                    Some(Call::Hurt)
                } else if now_seen.fury && !was.fury {
                    Some(Call::Angry)
                } else if now_seen.fleeing && !was.fleeing && self.clock - was.called > 5.0 {
                    Some(Call::Alarm)
                } else if now_seen.fury && self.clock - was.called > 3.5 && self.rng.chance(0.02) {
                    // growling as it comes on
                    Some(Call::Angry)
                } else {
                    None
                };
                if let Some(m) = mood {
                    let s = creatures::call(a.kind, m, &mut self.rng);
                    self.play(s, Some(a.pos), NEAR_SMALL * 1.5);
                    now_seen.called = self.clock;
                } else if !now_seen.dead && !now_seen.fury && !now_seen.fleeing {
                    idle.push(i);
                }
            }
            self.ears.beasts[i] = now_seen;
        }
        // now and then, one of them just calls
        if !idle.is_empty() && self.clock >= self.ears.next_call && self.clock > 0.0 {
            let i = *self.rng.pick(&idle);
            let a = &animals[i];
            let s = creatures::call(a.kind, Call::Idle, &mut self.rng);
            self.play_on(Bus::Ambience, s, Some(a.pos), NEAR_SMALL * 1.5);
            self.ears.beasts[i].called = self.clock;
            self.ears.next_call = self.clock + self.rng.range_f(4.0, 11.0);
        }
    }

    /// Whales blowing and singing, dolphins chattering and leaping.
    fn sea_life(&mut self, w: &World, first: bool) {
        use crate::sealife::Kind;
        let ear = self.listener.pos;
        let mut seen: Vec<(u32, f32)> = Vec::with_capacity(w.sealife.len());
        let mut whale: Option<Vec2> = None;
        let mut dolphin: Option<Vec2> = None;
        for c in &w.sealife {
            seen.push((c.seed, c.phase));
            if c.pos.dist(ear) > HEAR_SEA {
                continue;
            }
            let was = self.ears.sea.iter().find(|(s, _)| *s == c.seed).map(|p| p.1);
            // its cycle came round: a whale's back breaking the surface, a dolphin's leap
            let wrapped = !first && was.is_some_and(|p| c.phase + 0.3 < p);
            match c.kind {
                Kind::Whale => {
                    whale = Some(c.pos);
                    if wrapped {
                        self.play_on(Bus::Ambience, creatures::whale_blow(), Some(c.pos), NEAR_GUN);
                    }
                }
                Kind::Dolphin => {
                    dolphin = Some(c.pos);
                    if wrapped && self.rng.chance(0.35) {
                        let s = creatures::dolphin_leap(&mut self.rng);
                        self.play_on(Bus::Ambience, s, Some(c.pos), NEAR_SMALL);
                    }
                }
                Kind::Shark => {}
            }
        }
        self.ears.sea = seen;
        if self.clock <= 0.0 {
            return;
        }
        if let Some(p) = whale {
            if self.clock >= self.ears.next_song {
                if self.ears.next_song > 0.0 {
                    let mut s = creatures::whale_song(&mut self.rng);
                    // heard best through the water
                    if self.under {
                        s.gain *= 2.0;
                    }
                    self.play_on(Bus::Ambience, s, Some(p), NEAR_HORN);
                }
                self.ears.next_song = self.clock + self.rng.range_f(20.0, 50.0);
            }
        }
        if let Some(p) = dolphin {
            if self.clock >= self.ears.next_dolphin {
                if self.ears.next_dolphin > 0.0 {
                    let s = creatures::dolphin(&mut self.rng);
                    self.play_on(Bus::Ambience, s, Some(p), NEAR_SMALL * 1.5);
                }
                self.ears.next_dolphin = self.clock + self.rng.range_f(5.0, 14.0);
            }
        }
    }

    /// Where you are: the bustle of a Crown harbour, gulls over shoals and quays, and the birds
    /// and insects of the island you're on, by day and by night.
    fn places(&mut self, w: &World) {
        let ear = self.listener.pos;
        // the nearest harbour: its bustle as a bed, and its sounds placed about it
        let town = w
            .terrain
            .harbors
            .iter()
            .map(|h| (h, h.store.dist(ear)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(h, d)| (h, (1.0 - (d - 6.0) / 22.0).clamp(0.0, 1.0)));
        let k = town.map(|t| t.1).unwrap_or(0.0);
        self.town = k;
        if self.clock <= 0.0 {
            return;
        }
        let night = crate::clock::night_at(w.hour()) > 0.5;
        if let Some((h, k)) = town.filter(|t| t.1 > 0.15) {
            if self.clock >= self.ears.next_town {
                let roll = self.rng.f32();
                let (s, at) = if roll < 0.35 {
                    (creatures::gull(&mut self.rng), h.pier.1 + v2(self.rng.range_f(-4.0, 4.0), self.rng.range_f(-4.0, 4.0)))
                } else if roll < 0.6 && !night {
                    (Cue::Hammer.sound(&mut self.rng), h.slip)
                } else if roll < 0.75 {
                    (creak(&mut self.rng, 0.8), h.berth)
                } else if roll < 0.88 && !night {
                    (crowd(0.35, &mut self.rng), h.store)
                } else {
                    let mut b = bell(2);
                    b.gain *= 0.4;
                    (b, h.pier.0)
                };
                self.play_on(Bus::Ambience, s, Some(at), NEAR_SMALL * 2.0);
                self.ears.next_town = self.clock + self.rng.range_f(2.5, 7.0) / k.max(0.3);
            }
        }
        // gulls over the shoals
        if self.clock >= self.ears.next_gull {
            if let Some(sp) = w.fishery.spots.iter().filter(|s| s.live() && s.pos.dist(ear) < 30.0).min_by(|a, b| a.pos.dist(ear).total_cmp(&b.pos.dist(ear))) {
                let s = creatures::gull(&mut self.rng);
                self.play_on(Bus::Ambience, s, Some(sp.pos), NEAR_SMALL * 2.0);
            }
            self.ears.next_gull = self.clock + self.rng.range_f(3.0, 8.0);
        }
        // ashore on a wild island: its birds by day, its insects and frogs and owls by night
        let isl = match w.pstate {
            PlayerState::Ashore(i) => Some(i),
            _ => None,
        };
        if let Some(i) = isl.filter(|_| !self.under && k < 0.3) {
            if self.clock >= self.ears.next_chorus {
                let biome = w.terrain.islands[i].biome;
                let s = creatures::land_chorus(biome, night, &mut self.rng);
                let a = self.rng.range_f(0.0, std::f32::consts::TAU);
                let at = ear + angle_vec(a) * self.rng.range_f(2.0, 7.0);
                self.play_on(Bus::Ambience, s, Some(at), NEAR_SMALL * 2.0);
                // and under the volcano, the ground grumbles now and then
                if biome == crate::atlas::Biome::Volcanic && self.rng.chance(0.15) {
                    self.play_on(Bus::Ambience, rumble(0.4, 3.0), None, 1.0);
                }
                self.ears.next_chorus = self.clock + self.rng.range_f(1.5, 5.0);
            }
        }
    }

    /// The moments the old monster code didn't hear: the kraken's arms taking hold, the
    /// Cyclops's strides and heaves and throws, the ghost ship's crew, the serpent circling.
    fn monster_moments(&mut self, w: &World, first: bool) {
        use crate::kraken::{Hold, Phase as K};
        use crate::monsters::cyclops::Act;
        use crate::monsters::ghost_ship::Phase as G;
        // the kraken: arms slapping on, the hull groaning in its grip, the dive
        let hold = w.kraken.as_ref().map(|k| match (k.phase, k.hold) {
            (K::Gripping(_), Hold::One(_)) => 1u8,
            (K::Gripping(_), Hold::Reaching(_)) => 2,
            (K::Gripping(_), Hold::Both(_)) => 3,
            (K::Diving(_), _) => 4,
            _ => 0,
        });
        let kat = w.kraken.as_ref().map(|k| k.at);
        if !first && hold != self.ears.kraken_hold {
            match hold {
                Some(1) | Some(2) => {
                    let s = tentacle_slap(&mut self.rng);
                    self.play(s, kat, NEAR_MONSTER);
                }
                Some(3) => self.play(hull_groan(), kat, NEAR_MONSTER),
                Some(4) => {
                    self.play(splash_big(), kat, NEAR_MONSTER);
                    self.play(rumble(0.7, 2.5), kat, NEAR_MONSTER);
                }
                _ => {}
            }
        }
        if matches!(hold, Some(1..=3)) && self.clock >= self.ears.next_strain && self.clock > 0.0 {
            let mut s = creak(&mut self.rng, 0.6);
            s.gain *= 1.4;
            self.play(s, kat, NEAR_MONSTER);
            self.ears.next_strain = self.clock + self.rng.range_f(1.5, 3.5);
        }
        self.ears.kraken_hold = hold;
        // the Cyclops: its tread shakes the ground; it strains and tears and hurls
        let cy = w.giants.cyclops.as_ref();
        let act = cy.map(|c| match c.act {
            Act::Waking(_) => 0u8,
            Act::Seek => 1,
            Act::Lift(_) => 2,
            Act::Uproot { pump, .. } => 10 + pump,
            Act::Windup(_) => 3,
            Act::Recover(_) => 4,
            Act::Stomp(_) => 5,
            Act::Leaving(_) => 6,
            Act::Dying(_) => 7,
        });
        let cpos = cy.map(|c| c.pos);
        if !first && act != self.ears.cyclops_act {
            match act {
                Some(2) => {
                    self.play(roar(0.35), cpos, NEAR_MONSTER);
                    let s = Cue::RockBreaks.sound(&mut self.rng);
                    self.play(s, cpos, NEAR_MONSTER);
                }
                Some(a) if a >= 10 => {
                    self.play(roar(0.3), cpos, NEAR_MONSTER);
                    let snd = roots_tear(&mut self.rng);
                    self.play(snd, cpos, NEAR_MONSTER);
                }
                Some(3) => self.play(roar(0.45), cpos, NEAR_MONSTER),
                Some(4) => self.play(hurl(), cpos, NEAR_MONSTER),
                Some(5) => self.play(thud(1.3, false), cpos, NEAR_MONSTER),
                Some(6) => self.play(groan(60.0, 0.6), cpos, NEAR_MONSTER),
                Some(7) => {
                    let mut t = thud(1.5, false);
                    t.delay = 2.0;
                    self.play(t, cpos, NEAR_MONSTER);
                }
                _ => {}
            }
        }
        // a footfall every stride it takes
        if let (Some(p), Some(p0)) = (cpos, self.ears.cyclops_at) {
            self.ears.cyclops_walked += p.dist(p0);
            if self.ears.cyclops_walked > 0.9 {
                self.ears.cyclops_walked = 0.0;
                let mut s = thud(0.55, false);
                s.layers.push(Layer::noise(0.3, 300.0, 0.6).env(0.01, 0.1, 0.6));
                self.play(s, Some(p), NEAR_MONSTER);
            }
        }
        self.ears.cyclops_at = cpos;
        self.ears.cyclops_act = act;
        // the ghost ship: a wail as she runs her guns out, whispers while she lies there,
        // and a sigh as she fades
        let g = w.ghost.ship.as_ref();
        let ph = g.map(|g| match g.phase {
            G::Horns(_) => 0u8,
            G::Rising(_) => 1,
            G::Firing(_) => 2,
            G::Lingering(_) => 3,
            G::Fading(_) => 4,
        });
        let gpos = g.map(|g| g.pos);
        if !first && ph != self.ears.ghost_phase {
            match ph {
                Some(2) if self.ears.ghost_phase == Some(1) => self.play(ghost_wail(), gpos, NEAR_HORN),
                Some(4) => {
                    let mut s = ghost_rise();
                    for l in &mut s.layers {
                        std::mem::swap(&mut l.freq, &mut l.freq_end);
                    }
                    self.play(s, gpos, NEAR_HORN);
                }
                _ => {}
            }
        }
        if matches!(ph, Some(2) | Some(3)) && self.clock >= self.ears.next_haunt && self.clock > 0.0 {
            let s = whispers(&mut self.rng);
            self.play(s, gpos, NEAR_MONSTER);
            self.ears.next_haunt = self.clock + self.rng.range_f(4.0, 9.0);
        }
        self.ears.ghost_phase = ph;
        // the serpent hissing as it circles you
        use crate::monsters::serpent::Phase as S;
        if let Some(s) = w.serpent.as_ref().filter(|s| matches!(s.phase, S::Stalking(_))) {
            if self.clock >= self.ears.next_hiss && self.clock > 0.0 {
                if self.ears.next_hiss > 0.0 {
                    self.play(hiss(0.45), Some(s.pos), NEAR_MONSTER);
                }
                self.ears.next_hiss = self.clock + self.rng.range_f(5.0, 10.0);
            }
        }
    }

    /// What the music should say now.
    pub(super) fn mood(&self, w: &World) -> Mood {
        if self.title {
            return Mood::Title;
        }
        let pid = w.player;
        let me = w.land.walker_at.or_else(|| w.player_ship().map(|s| s.center())).unwrap_or(self.listener.pos);
        let danger = w.monster_menace(me)
            || w.boardings.iter().any(|b| b.a == pid || b.b == pid)
            || w.crew.mutiny.is_some()
            || w.land.fighting(w.tick).next().is_some()
            || w.player_ship().is_some_and(|s| s.last_hit_tick > 0 && w.tick.saturating_sub(s.last_hit_tick) < 25);
        if danger {
            return Mood::Danger;
        }
        if self.under {
            return Mood::Deep;
        }
        if self.town > 0.4 {
            return Mood::Harbor;
        }
        if crate::clock::night_at(w.hour()) > 0.5 {
            return Mood::Night;
        }
        if matches!(w.pstate, PlayerState::Ashore(_)) {
            return Mood::Island;
        }
        Mood::Sea
    }
}

fn seen(a: &Animal, now: u64, called: f32) -> BeastSeen {
    let moved = a.pos.dist(a.prev);
    BeastSeen {
        hp: a.hp,
        dead: a.dead_until.is_some(),
        fury: a.fighting(now) || a.bristling(),
        fleeing: !a.fighting(now) && moved > a.kind.speed().0 * 2.5,
        called,
    }
}

// ---------------------------------------------------------------------------------------------
// Recipes for what the scene hears.

/// Sails: canvas shaking out (or being clewed up) and the lines running through the blocks.
pub fn sails(up: bool, rng: &mut Rng) -> Sound {
    let mut l: Vec<Layer> = (0..5).map(|i| Layer::noise(0.4, 1400.0, 0.12).env(0.02, 0.02, 0.12).at(i as f32 * rng.range_f(0.09, 0.16))).collect();
    // the rope through the block: a squeaking glide
    let (a, b) = if up { (500.0, 900.0) } else { (900.0, 500.0) };
    l.push(Layer::new(Wave::Saw, a, 0.12, 0.6).env(0.05, 0.3, 0.6).glide(b).lp(1600.0).vib(22.0, 0.03));
    l.push(Layer::noise(0.5, 900.0, 0.5).env(0.05, 0.1, 0.5).at(0.7));
    let mut s = Sound::new(l);
    s.gain = 1.0;
    s
}

/// The anchor: let go with the cable roaring out and a splash, or weighed link by link.
pub fn anchor(down: bool, rng: &mut Rng) -> Sound {
    let mut l = Vec::new();
    if down {
        for i in 0..18 {
            let t = i as f32 * 0.045 * (1.0 + i as f32 * 0.03);
            let f = rng.range_f(1800.0, 2600.0);
            l.push(Layer::new(Wave::Triangle, f, 0.25, 0.05).at(t));
            l.push(Layer::noise(0.2, 3000.0, 0.03).at(t));
        }
        l.push(Layer::noise(0.8, 1600.0, 0.7).env(0.01, 0.1, 0.7).at(0.3));
        l.push(Layer::noise(0.4, 400.0, 0.9).at(0.35));
    } else {
        for i in 0..8 {
            let t = i as f32 * 0.32;
            l.push(Layer::new(Wave::Triangle, rng.range_f(1500.0, 2000.0), 0.3, 0.08).at(t));
            l.push(Layer::new(Wave::Triangle, 140.0, 0.2, 0.1).at(t + 0.12));
        }
    }
    let mut s = Sound::new(l);
    s.gain = 0.55;
    s
}

/// Guns loaded and run out: the trucks rumbling across the deck, the carriage thumping home.
pub fn guns_run_out(rng: &mut Rng) -> Sound {
    let k = rng.range_f(0.9, 1.1);
    let mut s = Sound::new(vec![
        Layer::noise(0.5, 300.0 * k, 0.4).env(0.15, 0.1, 0.4),
        Layer::new(Wave::Sine, 70.0 * k, 0.6, 0.18).glide(45.0).at(0.5),
        Layer::new(Wave::Triangle, 900.0 * k, 0.15, 0.06).at(0.52),
    ]);
    s.gain = 0.45;
    s
}

/// Switching shot: iron balls knocking together.
pub fn shot_clank() -> Sound {
    let mut s =
        Sound::new(vec![Layer::new(Wave::Triangle, 1100.0, 0.4, 0.12), Layer::new(Wave::Triangle, 1350.0, 0.3, 0.1).at(0.09), Layer::noise(0.3, 2500.0, 0.04)]);
    s.gain = 0.4;
    s
}

/// The keel grinding onto sand or rock.
pub fn grounding() -> Sound {
    let mut s = Sound::new(vec![
        Layer::noise(1.0, 380.0, 1.4).env(0.05, 0.6, 1.4),
        Layer::new(Wave::Saw, 55.0, 0.4, 1.4).env(0.05, 0.6, 1.4).lp(300.0).vib(9.0, 0.1),
        Layer::noise(0.4, 1800.0, 0.8).env(0.05, 0.3, 0.8),
    ]);
    s.gain = 0.9;
    s
}

/// Canvas tearing.
pub fn canvas_rip(rng: &mut Rng) -> Sound {
    let mut l: Vec<Layer> = (0..10).map(|i| Layer::noise(0.4, 3200.0, 0.04).at(i as f32 * rng.range_f(0.02, 0.05))).collect();
    l.push(Layer::noise(0.4, 1200.0, 0.4).env(0.05, 0.1, 0.4));
    let mut s = Sound::new(l);
    s.gain = 0.6;
    s
}

/// Coming alongside: fenders squeezing, a line thrown and made fast.
pub fn mooring() -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Saw, 120.0, 0.25, 0.8).env(0.2, 0.3, 0.8).glide(95.0).lp(500.0).vib(7.0, 0.04),
        Layer::noise(0.4, 2000.0, 0.3).env(0.08, 0.0, 0.3).at(0.6),
        Layer::new(Wave::Triangle, 160.0, 0.5, 0.1).at(0.95),
        Layer::noise(0.3, 900.0, 0.3).at(1.0),
    ]);
    s.gain = 0.6;
    s
}

/// Timbers and rigging working: a slow wooden groan.
pub fn creak(rng: &mut Rng, k: f32) -> Sound {
    let f = rng.range_f(140.0, 260.0) * k;
    let len = rng.range_f(0.5, 1.2);
    let mut s = Sound::new(vec![Layer::new(Wave::Saw, f, 0.35, len)
        .env(len * 0.4, len * 0.2, len)
        .glide(f * rng.range_f(0.75, 1.3))
        .lp(f * 4.0)
        .vib(rng.range_f(14.0, 30.0), 0.05)]);
    s.gain = 0.28;
    s
}

/// The crew, or a crowd: a rough swell of many voices.
pub fn crowd(gain: f32, rng: &mut Rng) -> Sound {
    let mut l = vec![Layer::noise(0.6, 900.0, 1.6).env(0.3, 0.6, 1.6)];
    for i in 0..6 {
        let f = rng.range_f(110.0, 260.0);
        l.push(Layer::new(Wave::Saw, f, 0.12, 0.8).env(0.15, 0.3, 0.8).glide(f * rng.range_f(0.85, 1.2)).lp(f * 5.0).vib(6.0, 0.05).at(i as f32 * 0.15));
    }
    let mut s = Sound::new(l);
    s.gain = gain * 0.6;
    s
}

/// Grappling hooks over the rail and the boarders' roar.
pub fn grapples(rng: &mut Rng) -> Sound {
    let mut l = Vec::new();
    for i in 0..3 {
        let t = i as f32 * rng.range_f(0.15, 0.3);
        l.push(Layer::noise(0.4, 2500.0, 0.3).env(0.2, 0.0, 0.3).at(t));
        l.push(Layer::new(Wave::Triangle, 1200.0, 0.3, 0.1).at(t + 0.5));
    }
    let mut c = crowd(1.0, rng);
    for x in &mut c.layers {
        x.delay += 0.9;
    }
    l.extend(c.layers);
    let mut s = Sound::new(l);
    s.gain = 0.75;
    s
}

/// Alarm: a bell rung hard and fast.
pub fn alarm_bell() -> Sound {
    let mut l = Vec::new();
    for i in 0..8 {
        let t = i as f32 * 0.22;
        l.push(Layer::new(Wave::Sine, 1046.0, 0.4, 0.5).at(t));
        l.push(Layer::new(Wave::Sine, 1046.0 * 2.76, 0.12, 0.2).at(t));
    }
    let mut s = Sound::new(l);
    s.gain = 0.4;
    s.echo = 0.2;
    s
}

/// A death knell: a deep bell, tolled slowly.
pub fn knell() -> Sound {
    let mut l = Vec::new();
    for i in 0..3 {
        let t = i as f32 * 2.2;
        l.push(Layer::new(Wave::Sine, 196.0, 0.5, 3.0).at(t));
        l.push(Layer::new(Wave::Sine, 196.0 * 2.76, 0.15, 1.5).at(t));
        l.push(Layer::new(Wave::Sine, 98.0, 0.3, 3.5).at(t));
    }
    let mut s = Sound::new(l);
    s.gain = 0.5;
    s.echo = 0.4;
    s
}

/// Casting a line: the rod's whip and the float landing.
pub fn cast_line() -> Sound {
    let mut s = Sound::new(vec![
        Layer::noise(0.4, 4000.0, 0.2).env(0.1, 0.0, 0.2),
        Layer::new(Wave::Sine, 600.0, 0.2, 0.08).glide(300.0).at(0.7),
        Layer::noise(0.3, 1500.0, 0.1).at(0.7),
    ]);
    s.gain = 0.4;
    s
}

/// The float bobbing under: plop plop.
pub fn float_bobs() -> Sound {
    let plop = |t: f32| [Layer::new(Wave::Sine, 500.0, 0.3, 0.07).glide(250.0).at(t), Layer::noise(0.2, 1500.0, 0.06).at(t)];
    let mut l = Vec::new();
    l.extend(plop(0.0));
    l.extend(plop(0.25));
    let mut s = Sound::new(l);
    s.gain = 0.5;
    s
}

/// Reeling in: the reel's ratchet, then the fish flapping on deck.
pub fn reel_in(rng: &mut Rng) -> Sound {
    let mut l: Vec<Layer> = (0..14).map(|i| Layer::new(Wave::Square, 2400.0, 0.3, 0.012).lp(5000.0).at(i as f32 * 0.035)).collect();
    l.extend(fish_flop(rng).layers.into_iter().map(|x| x.at(x.delay + 0.6)));
    let mut s = Sound::new(l);
    s.gain = 0.45;
    s
}

/// A fish slapping on the deck.
pub fn fish_flop(rng: &mut Rng) -> Sound {
    let l: Vec<Layer> = (0..4).map(|i| Layer::noise(0.4, 1400.0, 0.05).at(i as f32 * rng.range_f(0.1, 0.18))).collect();
    let mut s = Sound::new(l);
    s.gain = 0.4;
    s
}

/// A great wet arm slapping onto the hull.
pub fn tentacle_slap(rng: &mut Rng) -> Sound {
    let mut s = Sound::new(vec![
        Layer::noise(0.9, 1100.0, 0.3).env(0.005, 0.05, 0.3),
        Layer::new(Wave::Sine, 70.0, 0.7, 0.3).glide(45.0),
        Layer::noise(0.6, 2400.0, 0.9).env(0.1, 0.2, 0.9).at(0.2),
    ]);
    s.layers.extend(timber(rng, 0.5).layers.into_iter().map(|l| l.at(l.delay + 0.05)));
    s
}

/// A hull straining in the kraken's grip.
pub fn hull_groan() -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Saw, 85.0, 0.4, 2.2).env(0.5, 0.8, 2.2).glide(60.0).lp(380.0).vib(4.0, 0.05),
        Layer::new(Wave::Saw, 130.0, 0.25, 1.8).env(0.6, 0.5, 1.8).glide(170.0).lp(500.0).vib(19.0, 0.04),
        Layer::noise(0.3, 2500.0, 0.2).at(1.6),
    ]);
    s.gain = 1.0;
    s
}

/// Roots tearing out of the ground.
pub fn roots_tear(rng: &mut Rng) -> Sound {
    let mut l: Vec<Layer> = (0..9).map(|i| Layer::noise(0.4, 2000.0, 0.06).at(0.1 + i as f32 * rng.range_f(0.05, 0.12))).collect();
    l.push(Layer::noise(0.6, 450.0, 1.0).env(0.2, 0.3, 1.0));
    let mut s = Sound::new(l);
    s.gain = 0.7;
    s
}

/// Something huge thrown: the rush of it going.
pub fn hurl() -> Sound {
    let mut s = Sound::new(vec![Layer::noise(0.8, 700.0, 0.6).env(0.1, 0.1, 0.6), Layer::new(Wave::Sine, 150.0, 0.4, 0.6).glide(70.0)]);
    s.gain = 0.8;
    s
}

/// The ghost ship's crew wailing as she runs out her guns.
pub fn ghost_wail() -> Sound {
    let mut s = Sound::new(vec![
        Layer::new(Wave::Sine, 520.0, 0.3, 2.0).env(0.6, 0.6, 2.0).glide(390.0).vib(5.0, 0.03),
        Layer::new(Wave::Sine, 780.0, 0.2, 1.8).env(0.8, 0.4, 1.8).glide(620.0).vib(5.6, 0.03),
        Layer::noise(0.4, 1200.0, 2.5).env(1.0, 0.5, 2.5),
    ]);
    s.gain = 0.7;
    s.echo = 0.7;
    s
}

/// Whispering in the mist.
pub fn whispers(rng: &mut Rng) -> Sound {
    let l: Vec<Layer> = (0..rng.range_i(3, 6))
        .map(|i| {
            let f = rng.range_f(1800.0, 3200.0);
            Layer::noise(0.4, f, 0.3).env(0.08, 0.05, 0.3).at(i as f32 * rng.range_f(0.15, 0.35))
        })
        .collect();
    let mut s = Sound::new(l);
    s.gain = 0.4;
    s.echo = 0.6;
    s
}
