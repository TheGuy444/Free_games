//! Freak weather: whirlpools drag ships round and in, white squalls spike the wind, rogue
//! waves knock a ship flat beam-on (and may capsize her) but only slam her bow-on. And how
//! they get on with the rest: anchors, swimmers, grapples, AI captains, ashore and docked.

use saltgrave::ai::Role;
use saltgrave::freak::{capsize_chance, ROGUE_W};
use saltgrave::ship::{tile_of, Faction, HullKind, Ship};
use saltgrave::voyage::Station;
use saltgrave::world::{PlayerState, World};
use sg_engine::math::{angle_vec, v2, Dir8, Vec2};

fn quiet_world(seed: u64) -> World {
    let mut w = World::new(seed);
    let npc: Vec<u32> = w.ais.iter().filter(|a| matches!(a.role, Role::Pirate | Role::Merchant)).map(|a| a.ship).collect();
    for id in npc {
        w.ship_mut(id).unwrap().alive = false;
    }
    w.ais.retain(|a| !matches!(a.role, Role::Pirate | Role::Merchant));
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.pirate_cfg.max_bands = 1;
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    // nothing turns up on its own unless a test asks for it
    w.sea.freaks.on = false;
    w.clear_storm();
    w.sea.set_weather(4.0, Dir8::E);
    w
}

/// Open deep water out in the Reaches.
fn open_sea(w: &World, skip: usize) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| w.open_deep(p)).nth(skip).expect("open deep water")
}

/// Keep a ship where she is without touching her heading or way (so she can still turn).
fn hold(w: &mut World, id: u32, p: Vec2) {
    let s = w.ship_mut(id).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
}

fn put(w: &mut World, id: u32, p: Vec2, facing: Dir8, sail: u8) {
    let s = w.ship_mut(id).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.facing = facing;
    s.prev_facing = facing;
    s.sail = sail;
}

fn at_sea(seed: u64) -> (World, u32, Vec2) {
    let mut w = quiet_world(seed);
    w.undock();
    let pid = w.player;
    let p = open_sea(&w, 3);
    put(&mut w, pid, p, Dir8::N, 0);
    (w, pid, p)
}

#[test]
fn a_whirlpool_drags_a_ship_round_and_in() {
    let (mut w, pid, p) = at_sea(5);
    let centre = p + Vec2 { x: 6.0, y: 0.0 };
    w.open_whirlpool(centre, 8.0);
    // let it spin up
    for _ in 0..70 {
        w.step();
        put(&mut w, pid, p, Dir8::N, 0);
    }
    let d0 = w.player_ship().unwrap().center().dist(centre);
    let f0 = w.player_ship().unwrap().facing;
    let mut turned = false;
    for _ in 0..40 {
        w.step();
        turned |= w.player_ship().unwrap().facing != f0;
    }
    let d1 = w.player_ship().unwrap().center().dist(centre);
    assert!(d1 < d0 - 0.8, "pulled in toward the eye: {d0} -> {d1}");
    assert!(turned, "spun about");
}

#[test]
fn the_whirlpools_throat_wrenches_the_hull() {
    let (mut w, pid, p) = at_sea(6);
    w.open_whirlpool(p, 8.0);
    for _ in 0..70 {
        w.step();
    }
    let hp0 = w.player_ship().unwrap().hull_hp;
    for _ in 0..30 {
        put(&mut w, pid, p, Dir8::N, 0);
        w.step();
    }
    let hp1 = w.player_ship().unwrap().hull_hp;
    assert!(hp1 < hp0 - 1.0, "hull wrenched in the throat: {hp0} -> {hp1}");
}

#[test]
fn whirlpools_never_open_in_crown_waters() {
    let mut w = quiet_world(7);
    w.undock();
    let c = w.player_ship().unwrap().center();
    assert!(w.terrain.sd_at(c) < 0.0, "starting in Crown waters");
    assert!(!w.spawn_whirlpool_near(c, 0.0, 4.0));
    assert!(w.sea.freaks.whirlpools.is_empty());
}

#[test]
fn the_whirlpool_shows_in_the_water() {
    let (mut w, _, p) = at_sea(8);
    w.open_whirlpool(p, 8.0);
    for _ in 0..70 {
        w.step();
    }
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let eye = sea.height(p);
    let rim = sea.height(p + Vec2 { x: 9.0, y: 0.0 });
    assert!(eye < rim - 0.5, "a funnel in the sea: eye {eye}, rim {rim}");
}

#[test]
fn a_squall_spikes_the_wind_then_passes() {
    let (mut w, pid, _) = at_sea(9);
    let c = w.player_ship().unwrap().center();
    let base = w.sea.force_at(c);
    w.spawn_squall_toward(c);
    let mut peak: f32 = 0.0;
    let life = w.sea.freaks.squalls[0].life;
    for _ in 0..life + 5 {
        w.step();
        put(&mut w, pid, c, Dir8::N, 0);
        peak = peak.max(w.sea.force_at(c));
    }
    assert!(peak > base + 2.8, "wind spiked: {base} -> {peak}");
    assert!(w.sea.freaks.squalls.is_empty(), "and blew on past");
    assert!(w.sea.force_at(c) < base + 1.0);
}

/// Hull lost to a rogue wave taken with the ship facing `facing`.
fn rogue_damage(facing: Dir8) -> (f32, f32) {
    let (mut w, pid, p) = at_sea(10);
    w.sea.set_weather(6.0, Dir8::E);
    // this one's about the damage: capsizing has its own tests
    w.sea.freaks.capsize = 0.0;
    put(&mut w, pid, p, facing, 1);
    let hp0 = w.player_ship().unwrap().hull_hp;
    let crew0 = w.player_ship().unwrap().crew;
    w.spawn_rogue_toward(p);
    let life = w.sea.freaks.rogues[0].life;
    for _ in 0..life {
        put(&mut w, pid, p, facing, 1);
        w.step();
    }
    let s = w.player_ship().unwrap();
    (hp0 - s.hull_hp, crew0 - s.crew)
}

#[test]
fn a_rogue_wave_beam_on_is_far_worse_than_bow_on() {
    // the wind blows east, so the wave rolls in from the west
    let (bow, _) = rogue_damage(Dir8::W);
    let (beam, _) = rogue_damage(Dir8::N);
    assert!(bow > 0.0, "even bow-on she takes some: {bow}");
    assert!(beam > bow * 2.5, "beam-on {beam} vs bow-on {bow}");
}

#[test]
fn a_rogue_wave_stands_out_of_the_sea() {
    let (mut w, _, p) = at_sea(11);
    w.spawn_rogue_toward(p);
    for _ in 0..25 {
        w.step();
    }
    let r = w.sea.freaks.rogues[0].clone();
    let crest = r.crest(w.tick as f32);
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    let (sw, _) = w.sea.heights_at(crest);
    let top = sea.height(crest);
    let hole = sea.height(crest + r.dir * (2.1 * ROGUE_W));
    assert!(top > sw * 1.2 && top > 0.5, "a wall of water: crest {top} over a {sw} sea");
    assert!(top - hole > 0.8, "with a hole in front: {top} vs {hole}");
}

#[test]
fn freak_weather_comes_on_its_own_only_when_its_on() {
    let (mut w, pid, p) = at_sea(12);
    for _ in 0..3000 {
        put(&mut w, pid, p, Dir8::N, 0);
        w.step();
    }
    assert!(!w.sea.freaks.any(), "off: nothing comes");
    w.sea.freaks.on = true;
    w.sea.freaks.rarity = 40.0;
    // (kept afloat: a capsize would take her down)
    w.sea.freaks.capsize = 0.0;
    let mut seen = [false; 3];
    for _ in 0..3000 {
        put(&mut w, pid, p, Dir8::N, 0);
        if let Some(s) = w.ship_mut(pid) {
            s.hull_hp = s.spec().hull;
        }
        w.step();
        seen[0] |= !w.sea.freaks.whirlpools.is_empty();
        seen[1] |= !w.sea.freaks.squalls.is_empty();
        seen[2] |= !w.sea.freaks.rogues.is_empty();
    }
    assert_eq!(seen, [true; 3], "whirlpool, squall, rogue wave");
}

// ------------------------------------------------------------------ capsizing

#[test]
fn a_capsize_is_far_likelier_beam_on_than_bow_on() {
    let sloop = Ship::new(1, HullKind::Sloop, Faction::Player, "s", "c", (0, 0), Dir8::N);
    let bow = capsize_chance(&sloop, 0.0, 1.0);
    let quarter = capsize_chance(&sloop, 0.3, 1.0);
    let beam = capsize_chance(&sloop, 1.0, 1.0);
    assert!(bow > 0.0 && bow < 0.03, "bow-on almost never: {bow}");
    assert!(beam > 0.2 && beam < 0.6, "beam-on a real chance: {beam}");
    assert!(beam > bow * 10.0 && quarter > bow && quarter < beam, "{bow} < {quarter} < {beam}");
    // a big stiff hull rides it better than a small tender one; a longboat worst of all
    let galleon = Ship::new(2, HullKind::Galleon, Faction::Player, "g", "c", (0, 0), Dir8::N);
    let longboat = Ship::new(3, HullKind::Longboat, Faction::Player, "l", "c", (0, 0), Dir8::N);
    assert!(capsize_chance(&galleon, 1.0, 1.0) < beam * 0.7);
    assert!(capsize_chance(&longboat, 1.0, 1.0) > beam);
    // canvas aloft levers her over; water in a holed hull makes her loll; a bigger wave, worse
    let mut pressed = sloop.clone();
    pressed.sail = 2;
    assert!(capsize_chance(&pressed, 1.0, 1.0) > beam);
    let mut holed = sloop.clone();
    holed.hull_hp *= 0.3;
    assert!(capsize_chance(&holed, 1.0, 1.0) > beam);
    assert!(capsize_chance(&sloop, 1.0, 1.4) > beam);
}

/// A rogue wave rolled at the player's ship lying `facing`, with the capsize odds scaled by
/// `odds`. Returns the world after it's passed, and the old ship's id.
fn rogue_at(seed: u64, facing: Dir8, odds: f32) -> (World, u32) {
    let (mut w, pid, p) = at_sea(seed);
    w.sea.set_weather(6.0, Dir8::E);
    w.sea.freaks.capsize = odds;
    put(&mut w, pid, p, facing, 1);
    w.spawn_rogue_toward(p);
    let life = w.sea.freaks.rogues[0].life;
    for _ in 0..life {
        if w.player == pid {
            put(&mut w, pid, p, facing, 1);
        }
        w.step();
        if w.ship(pid).map(|s| s.sinking.is_some()).unwrap_or(true) {
            break;
        }
    }
    (w, pid)
}

#[test]
fn a_ship_capsized_by_a_rogue_wave_founders_and_her_captain_takes_to_the_longboat() {
    // odds turned right up: beam-on, over she goes
    let (mut w, pid) = rogue_at(20, Dir8::N, 1000.0);
    let s = w.ship(pid).expect("still afloat, going down");
    assert!(s.sinking.is_some(), "capsized and foundering");
    assert!(s.heel.abs() > 0.9, "on her beam ends: heel {}", s.heel);
    // she goes down like any other ship: you get away in the longboat
    let lost0 = w.captain.ships_lost;
    for _ in 0..200 {
        w.step();
        if w.ship(pid).is_none() {
            break;
        }
    }
    assert!(w.ship(pid).is_none(), "she went to the bottom");
    assert!(w.player_ship().map(|s| s.is_longboat()).unwrap_or(false), "you're in the longboat");
    assert_eq!(w.captain.ships_lost, lost0 + 1);
}

#[test]
fn bow_on_a_rogue_wave_seldom_capsizes_her() {
    // with the odds as designed, bow-on a sloop rides it out (a 1-2% chance)
    for seed in [21, 22, 23] {
        let (w, pid) = rogue_at(seed, Dir8::W, 1.0);
        let s = w.ship(pid).expect("afloat");
        assert!(s.sinking.is_none(), "seed {seed}: bow-on she rides it out");
    }
}

#[test]
fn no_capsize_when_its_turned_off() {
    let (w, pid) = rogue_at(20, Dir8::N, 0.0);
    assert!(w.ship(pid).unwrap().sinking.is_none());
}

#[test]
fn a_rogue_wave_capsizes_a_pirate_too() {
    let (mut w, pid, p) = at_sea(24);
    w.sea.set_weather(6.0, Dir8::E);
    w.sea.freaks.capsize = 1000.0;
    // her: a pirate lying beam-on, close by to the north
    let at = p + v2(0.0, -4.0);
    let id = w.spawn_ship(HullKind::Sloop, Faction::Pirate, "Black Gull", "Rook", tile_of(at), Dir8::N);
    w.ship_mut(id).unwrap().crew = 0.0; // nobody to brace her
    w.ais.retain(|a| a.ship != id);
    w.spawn_rogue_toward(p);
    let life = w.sea.freaks.rogues[0].life;
    let mut went = false;
    for _ in 0..life {
        // (you're ashore, so your own ship is spared)
        w.pstate = PlayerState::Ashore(0);
        put(&mut w, pid, p, Dir8::W, 0);
        w.step();
        went |= w.ship(id).map(|s| s.sinking.is_some()).unwrap_or(true);
    }
    assert!(went, "the pirate's capsized");
}

// ------------------------------------------------------------------ how they get on with the rest

#[test]
fn your_ship_is_spared_while_youre_ashore() {
    let (mut w, pid, p) = at_sea(25);
    w.sea.set_weather(6.0, Dir8::E);
    w.sea.freaks.capsize = 1000.0;
    put(&mut w, pid, p, Dir8::N, 0);
    let hp0 = w.player_ship().unwrap().hull_hp;
    // (riding to her anchor offshore, as she would)
    w.voyage.anchor = Some(pid);
    w.pstate = PlayerState::Ashore(0);
    w.spawn_rogue_toward(p);
    w.open_whirlpool(p + v2(3.0, 0.0), 8.0);
    let life = w.sea.freaks.rogues[0].life;
    for _ in 0..life {
        w.pstate = PlayerState::Ashore(0);
        w.step();
    }
    let s = w.ship(pid).expect("still there");
    assert!(s.sinking.is_none() && s.hull_hp >= hp0, "untouched while you're ashore");
    assert_eq!(s.center(), saltgrave::ship::tile_center(tile_of(p)), "not dragged");
}

#[test]
fn no_freak_weather_comes_while_youre_ashore() {
    let (mut w, pid, p) = at_sea(26);
    put(&mut w, pid, p, Dir8::N, 0);
    w.sea.freaks.on = true;
    w.sea.freaks.rarity = 200.0;
    for _ in 0..1500 {
        w.pstate = PlayerState::Ashore(0);
        w.step();
    }
    assert!(!w.sea.freaks.any());
}

/// How far a whirlpool drags the player's ship in 40 ticks, at anchor or not.
fn whirlpool_drag(anchored: bool) -> f32 {
    let (mut w, pid, p) = at_sea(5);
    let centre = p + Vec2 { x: 6.0, y: 0.0 };
    w.open_whirlpool(centre, 8.0);
    if anchored {
        w.leave_helm().unwrap();
        w.toggle_anchor().unwrap();
    }
    for _ in 0..70 {
        w.step();
        put(&mut w, pid, p, Dir8::N, 0);
    }
    for _ in 0..8 {
        w.step();
    }
    w.player_ship().unwrap().center().dist(p)
}

#[test]
fn at_anchor_a_whirlpool_only_drags_her_slowly() {
    let free = whirlpool_drag(false);
    let held = whirlpool_drag(true);
    assert!(held > 0.0, "the anchor drags: {held}");
    assert!(held < free * 0.6, "anchored {held} vs free {free}");
}

fn swimming(seed: u64) -> (World, u32, Vec2) {
    let (mut w, pid, p) = at_sea(seed);
    w.leave_helm().unwrap();
    w.toggle_anchor().unwrap();
    w.go_overboard(p + v2(0.6, 0.0)).unwrap();
    w.step();
    (w, pid, p)
}

#[test]
fn a_whirlpool_drags_a_swimmer_and_pulls_them_under_in_its_throat() {
    let (mut w, _, p) = swimming(27);
    let you = w.diver.pos;
    // the eye a little way off: out on its arms it drags you
    w.open_whirlpool(you + v2(3.0, 0.0), 8.0);
    for _ in 0..70 {
        w.diver.drift = Vec2::default();
        w.step();
    }
    let d = w.diver.drift;
    assert!(d.len() > 0.02, "carried: {d:?}");
    assert!(!w.diver.under, "not pulled under out on its arms");
    // in the throat: down you go
    w.clear_freaks();
    w.open_whirlpool(you + v2(0.4, 0.0), 8.0);
    for _ in 0..70 {
        w.step();
    }
    assert!(w.diver.under, "sucked under");
    let _ = p;
}

#[test]
fn a_rogue_wave_tumbles_a_swimmer_unless_they_dive_under_it() {
    let hit = |dive: bool| {
        let (mut w, _, _) = swimming(28);
        w.sea.set_weather(6.0, Dir8::E);
        w.sea.freaks.capsize = 0.0;
        let you = w.diver.pos;
        w.spawn_rogue_toward(you);
        let b0 = w.diver.breath;
        let life = w.sea.freaks.rogues[0].life;
        let mut low = b0;
        for _ in 0..life {
            if dive {
                w.diver.under = true;
                w.diver.breath = b0;
            }
            w.step();
            if !dive {
                low = low.min(w.diver.breath);
            }
        }
        (b0 - low, w.diver.drift.len())
    };
    let (breath, carried) = hit(false);
    assert!(breath >= 10, "knocked the wind out of you: {breath}");
    assert!(carried > 0.4, "carried off: {carried}");
    let (_, carried_under) = hit(true);
    assert!(carried_under < carried * 0.3, "it rolls over a diver: {carried_under} vs {carried}");
}

#[test]
fn a_captain_brings_her_bow_round_into_a_rogue_wave() {
    let (mut w, pid, p) = at_sea(29);
    w.sea.set_weather(6.0, Dir8::E);
    w.sea.freaks.capsize = 0.0;
    put(&mut w, pid, p, Dir8::W, 0);
    // a pirate under way, beam-on to a wave rolling in from the west
    let at = p + v2(0.0, -5.0);
    let id = w.spawn_ship(HullKind::Cutter, Faction::Pirate, "Black Gull", "Rook", tile_of(at), Dir8::N);
    w.ais.retain(|a| a.ship != id);
    {
        let s = w.ship_mut(id).unwrap();
        s.sail = 1;
        s.way = 0.5;
    }
    w.spawn_rogue_toward(p);
    let life = w.sea.freaks.rogues[0].life;
    let mut facing_when_struck = None;
    for _ in 0..life {
        put(&mut w, pid, p, Dir8::W, 0);
        hold(&mut w, id, at);
        w.step();
        let r = &w.sea.freaks.rogues.first().cloned();
        if let (Some(r), Some(s)) = (r, w.ship(id)) {
            if r.struck.contains(&id) && facing_when_struck.is_none() {
                facing_when_struck = Some(s.facing);
            }
        }
    }
    let f = facing_when_struck.expect("the wave reached her");
    let r_dir = Dir8::E.vec();
    assert!(f.vec().dot(r_dir).abs() > 0.9, "she met it end-on, not on her beam: {f:?}");
}

/// Whether the player's ship, lying beam-on with the captain at the wheel or walking the
/// deck, has come off her heading before the rogue wave reaches her.
fn turned_before_the_wave(on_deck: bool) -> bool {
    let (mut w, pid, p) = at_sea(30);
    w.sea.set_weather(6.0, Dir8::E);
    w.sea.freaks.capsize = 0.0;
    put(&mut w, pid, p, Dir8::N, 1);
    w.ship_mut(pid).unwrap().way = 0.5;
    if on_deck {
        w.leave_helm().unwrap();
        assert_eq!(w.voyage.station, Station::Deck);
    }
    w.spawn_rogue_toward(p);
    let life = w.sea.freaks.rogues[0].life;
    for _ in 0..life {
        hold(&mut w, pid, p);
        w.step();
        if w.sea.freaks.rogues.first().map(|r| r.struck.contains(&pid)).unwrap_or(true) {
            return false;
        }
        if w.player_ship().unwrap().facing != Dir8::N {
            return true;
        }
    }
    false
}

#[test]
fn the_mate_braces_her_but_not_while_youve_the_wheel() {
    assert!(!turned_before_the_wave(false), "at the wheel she's yours to steer");
    assert!(turned_before_the_wave(true), "walking the deck, the mate brings her round");
}

#[test]
fn the_sea_tears_grappled_ships_apart() {
    let (mut w, pid, p) = at_sea(31);
    w.sea.set_weather(6.0, Dir8::E);
    w.sea.freaks.capsize = 0.0;
    put(&mut w, pid, p, Dir8::N, 0);
    // a pirate grappled alongside, upwind of you (the wave pushes you off her)
    let id = w.spawn_ship(HullKind::Sloop, Faction::Pirate, "Black Gull", "Rook", tile_of(p - v2(1.0, 0.0)), Dir8::N);
    w.ais.retain(|a| a.ship != id);
    w.start_boarding(id, pid);
    assert!(w.player_ship().unwrap().boarding.is_some());
    w.spawn_rogue_toward(p);
    let life = w.sea.freaks.rogues[0].life;
    for _ in 0..life {
        w.step();
        if w.player_ship().unwrap().boarding.is_none() {
            break;
        }
    }
    let s = w.player_ship().unwrap();
    assert!(s.boarding.is_none(), "grapples parted");
    assert!(!w.boardings.iter().any(|b| b.a == pid || b.b == pid));
    assert!(w.ship(id).unwrap().boarding.is_none());
}
