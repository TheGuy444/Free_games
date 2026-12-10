//! Night and the things in the sea: the clock; the sea serpent only hunting calm water at
//! night, hurting a ship that won't fight, and driven off or killed by the right broadside;
//! and whales, dolphins and sharks coming round the player.

use saltgrave::ai::Role;
use saltgrave::clock::{hhmm, night_at, DAY_TICKS};
use saltgrave::items::{Inv, Item};
use saltgrave::monsters::serpent::{Phase, SERPENT_HP};
use saltgrave::sealife::Kind;
use saltgrave::ship::{tile_of, Side};
use saltgrave::world::{World, Wreck};
use sg_engine::math::{angle_vec, Dir8, Vec2};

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
    w.undock();
    w
}

/// Open water out in the Reaches, with room all round.
fn open_sea(w: &World, skip: usize) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| w.open_deep(p)).nth(skip).expect("open deep water")
}

fn put(w: &mut World, id: u32, p: Vec2) {
    let s = w.ship_mut(id).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.sail = 0;
}

fn arm(w: &mut World, id: u32) {
    let s = w.ship_mut(id).unwrap();
    s.hold.add(Item::RoundShot, 300);
    s.hold.add(Item::Powder, 300);
    s.crew = s.spec().crew;
}

/// A flat calm, a clear sky, out at sea, at night.
fn calm_night(w: &mut World) -> u32 {
    let pid = w.player;
    let sea = open_sea(w, 0);
    put(w, pid, sea);
    arm(w, pid);
    w.clear_storm();
    w.sea.set_weather(1.5, Dir8::W);
    w.skip_to_hour(23.0);
    pid
}

fn hold_calm(w: &mut World) {
    w.sea.set_weather(1.5, Dir8::W);
}

#[test]
fn the_clock_turns_day_into_night() {
    let mut w = quiet_world(9);
    assert_eq!(hhmm(w.hour()), "09:00", "a new game starts mid-morning");
    assert!(w.night_k() < 0.01 && !w.is_night());
    assert!(night_at(23.0) > 0.99 && night_at(3.0) > 0.99, "dead of night");
    assert!(night_at(12.0) < 0.01, "noon");
    assert!(night_at(20.0) > 0.2 && night_at(20.0) < 0.8, "dusk is a fade");
    // half a day on, it's dark
    for _ in 0..(DAY_TICKS / 2) {
        w.step();
    }
    assert!((w.hour() - 21.0).abs() < 0.05, "{}", w.hour());
    assert!(w.is_night());
    // skipping only ever winds forward
    let t = w.tick;
    w.skip_to_hour(8.0);
    assert_eq!(w.tick, t);
    assert!((w.hour() - 8.0).abs() < 0.05 && !w.is_night());
}

#[test]
fn it_only_comes_at_night_on_calm_water() {
    let mut w = quiet_world(9);
    let pid = w.player;
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    w.clear_storm();
    w.sea.set_weather(1.5, Dir8::W);
    assert!(!w.raise_serpent(pid), "not by day");
    w.skip_to_hour(23.0);
    w.sea.set_weather(6.0, Dir8::W);
    assert!(!w.raise_serpent(pid), "not in a fresh breeze");
    w.sea.set_weather(1.5, Dir8::W);
    w.bring_storm_to(sea);
    assert!(!w.raise_serpent(pid), "not in a storm");
    w.clear_storm();
    assert!(w.raise_serpent(pid), "a calm night out at sea");
    w.serpent = None;
    // never in Crown waters
    let (hx, hy) = w.terrain.hub_dock(w.captain.home);
    let home = sg_engine::math::v2(hx as f32 + 0.5, hy as f32 + 0.5);
    let crown = (1..40).map(|k| home + angle_vec(0.7) * k as f32).find(|&p| w.terrain.height_at(p) < -0.4 && w.zone_at(p) == saltgrave::world::Zone::Crown);
    if let Some(p) = crown {
        put(&mut w, pid, p);
        assert!(!w.serpent_water(p));
        assert!(!w.raise_serpent(pid), "not in Crown waters");
    }
}

#[test]
fn it_circles_rears_and_strikes_a_ship_that_wont_fight() {
    let mut w = quiet_world(9);
    let pid = calm_night(&mut w);
    let hull0 = w.ship(pid).unwrap().hull_hp;
    let crew0 = w.ship(pid).unwrap().crew;
    assert!(w.raise_serpent(pid));
    let mut reared = false;
    let mut struck = 0;
    for _ in 0..600 {
        hold_calm(&mut w);
        w.step();
        match w.serpent.as_ref().map(|s| s.phase) {
            Some(Phase::Rearing(_)) => {
                reared = true;
                // it rears up close alongside
                let sp = w.serpent.as_ref().unwrap();
                let c = w.ship(pid).unwrap().center();
                assert!(sp.pos.dist(c) < 3.0, "{}", sp.pos.dist(c));
            }
            Some(Phase::Sounding(10)) => struck += 1,
            None => break,
            _ => {}
        }
    }
    assert!(reared, "it reared up");
    assert!(struck >= 3, "it struck again and again ({struck})");
    let s = w.ship(pid);
    let hurt = s.map(|s| s.hull_hp < hull0 * 0.75 || s.crew < crew0).unwrap_or(true);
    assert!(hurt, "the strikes stove her in and took hands");
    assert!(w.serpent.is_none(), "glutted, or she sank, it went back down");
}

#[test]
fn the_right_broadside_drives_it_off_or_kills_it() {
    let mut w = quiet_world(9);
    let pid = calm_night(&mut w);
    // a ship with guns to answer it
    assert!(w.raise_serpent(pid));
    let mut fled_or_died = false;
    for _ in 0..600 {
        hold_calm(&mut w);
        // fire the battery on the side it's reared up on
        if let Some(sp) = w.serpent.as_ref() {
            if matches!(sp.phase, Phase::Rearing(_) | Phase::Striking(_)) {
                let side = if sp.side > 0.0 { Side::Starboard } else { Side::Port };
                w.intent.fire[side.idx()] = true;
            }
        }
        w.step();
        match w.serpent.as_ref() {
            Some(sp) if !sp.active() => {
                assert!(sp.hp < SERPENT_HP * 0.31, "it left because it was hurt ({:.0})", sp.hp);
                fled_or_died = true;
                break;
            }
            None => break,
            _ => {}
        }
    }
    assert!(fled_or_died, "broadsides into it drove it off");
    let s = w.ship(pid).expect("she's still afloat");
    assert!(s.alive && s.sinking.is_none());
}

#[test]
fn guns_on_the_wrong_side_do_nothing() {
    let mut w = quiet_world(9);
    let pid = calm_night(&mut w);
    assert!(w.raise_serpent(pid));
    for _ in 0..200 {
        hold_calm(&mut w);
        if let Some(sp) = w.serpent.as_ref() {
            if matches!(sp.phase, Phase::Rearing(_) | Phase::Striking(_)) {
                let side = if sp.side > 0.0 { Side::Port } else { Side::Starboard };
                w.intent.fire[side.idx()] = true;
            }
        }
        w.step();
        if let Some(sp) = w.serpent.as_ref() {
            assert!(sp.hp >= SERPENT_HP - 1e-3, "shots out over the other side missed it");
        } else {
            break;
        }
    }
}

#[test]
fn killed_it_leaves_salvage() {
    let mut w = quiet_world(9);
    let pid = calm_night(&mut w);
    assert!(w.raise_serpent(pid));
    let crates0 = w.crates.len();
    // run it up to rearing, nearly dead
    for _ in 0..200 {
        hold_calm(&mut w);
        w.step();
        if matches!(w.serpent.as_ref().map(|s| s.phase), Some(Phase::Rearing(_))) {
            break;
        }
    }
    let side = {
        let sp = w.serpent.as_mut().unwrap();
        sp.hp = 5.0;
        if sp.side > 0.0 {
            Side::Starboard
        } else {
            Side::Port
        }
    };
    w.intent.fire[side.idx()] = true;
    w.step();
    w.step();
    assert!(w.serpent.as_ref().map(|s| s.dead()).unwrap_or(false), "a square hit finished it");
    assert_eq!(w.serpents_slain, 1);
    assert_eq!(w.crates.len(), crates0 + 1, "it floats up with what it swallowed");
}

#[test]
fn it_gives_up_at_dawn_and_when_the_wind_gets_up() {
    let mut w = quiet_world(9);
    let pid = calm_night(&mut w);
    assert!(w.raise_serpent(pid));
    w.step();
    w.skip_to_hour(6.8);
    w.step();
    assert!(matches!(w.serpent.as_ref().map(|s| s.phase), Some(Phase::Fleeing(_))), "first light");
    w.serpent = None;
    w.skip_to_hour(23.0);
    hold_calm(&mut w);
    assert!(w.raise_serpent(pid));
    w.step();
    w.sea.set_weather(7.0, Dir8::W);
    w.step();
    assert!(matches!(w.serpent.as_ref().map(|s| s.phase), Some(Phase::Fleeing(_))), "the wind got up");
}

#[test]
fn it_comes_on_its_own_on_calm_nights_only() {
    let mut w = quiet_world(9);
    let pid = calm_night(&mut w);
    w.monsters.serpent_rarity = 40.0;
    let mut came = false;
    for _ in 0..200 {
        hold_calm(&mut w);
        w.step();
        if w.serpent.as_ref().map(|s| s.target == pid).unwrap_or(false) {
            came = true;
            break;
        }
    }
    assert!(came, "it came for her");
    // switched off, it never does
    let mut w = quiet_world(9);
    calm_night(&mut w);
    w.monsters.serpent = false;
    w.monsters.serpent_rarity = 40.0;
    for _ in 0..200 {
        hold_calm(&mut w);
        w.step();
        assert!(w.serpent.is_none());
    }
}

#[test]
fn whales_dolphins_and_sharks_come_round_you() {
    let mut w = quiet_world(9);
    let pid = w.player;
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    w.clear_storm();
    let mut whales = false;
    // (a pod turns up on the dice, which the land's beasts share: give it time)
    for _ in 0..8000 {
        w.sea.set_weather(3.5, Dir8::W);
        w.step();
        if w.sealife.iter().any(|c| c.kind == Kind::Whale) {
            whales = true;
            break;
        }
    }
    assert!(whales, "whales out in the open deep");
    // by day, a pod of dolphins comes and plays round her
    w.skip_to_hour(8.0);
    put(&mut w, pid, sea);
    // (a pod may already have come and gone while we watched for whales)
    w.dolphin_lull = 0;
    let mut dolphins = 0;
    for _ in 0..1200 {
        w.sea.set_weather(3.5, Dir8::W);
        w.step();
        let c = w.ship(pid).unwrap().center();
        dolphins = w.sealife.iter().filter(|x| x.kind == Kind::Dolphin && x.pos.dist(c) < 3.0).count();
        if dolphins >= 3 {
            break;
        }
    }
    assert!(dolphins >= 3, "a pod of dolphins round her ({dolphins})");
    let c = w.ship(pid).unwrap().center();
    // and keep to the daylight
    w.skip_to_hour(23.0);
    w.step();
    assert!(!w.sealife.iter().any(|x| x.kind == Kind::Dolphin), "gone by night");
    // sharks gather round a wreck
    let wr = c + angle_vec(1.0) * 2.0;
    w.wrecks.push(Wreck { pos: wr, stash: Inv::new(), ttl: 2000, name: "Gull".into() });
    for _ in 0..21 {
        w.step();
    }
    assert!(w.sharks_near(wr, 0.5) >= 2, "sharks circling the wreck");
    for c in w.sealife.iter().filter(|c| c.kind == Kind::Shark && c.around.is_some()) {
        assert!(c.pos.dist(wr) < 2.2, "circling close");
    }
}

#[test]
fn turtles_and_deer_live_on_the_islands() {
    use saltgrave::forage::Beast;
    let w = World::new(9);
    let has = |b: Beast| w.land.animals.iter().any(|a| a.kind == b);
    assert!(has(Beast::Turtle), "sea turtles on the beaches");
    assert!(has(Beast::Deer), "deer in the woods");
}

#[test]
fn dolphins_ride_the_bow_a_while_then_go() {
    use saltgrave::sealife::{DOLPHIN_LULL, DOLPHIN_VISIT};
    let mut w = quiet_world(9);
    let pid = w.player;
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    w.clear_storm();
    w.skip_to_hour(8.0);
    put(&mut w, pid, sea);
    let mut came = None;
    for t in 0..1500 {
        w.sea.set_weather(3.5, Dir8::W);
        w.step();
        if came.is_none() && w.sealife.iter().any(|c| c.kind == Kind::Dolphin) {
            came = Some(t);
        }
        if came.is_some() && !w.sealife.iter().any(|c| c.kind == Kind::Dolphin) {
            let stayed = t - came.unwrap();
            assert!(stayed >= DOLPHIN_VISIT.0 as usize, "they stay a while ({stayed} ticks)");
            assert!(w.dolphin_lull > 0, "and don't come straight back");
            // the quiet holds
            for _ in 0..(DOLPHIN_LULL.0 as usize / 2) {
                w.sea.set_weather(3.5, Dir8::W);
                w.step();
                assert!(!w.sealife.iter().any(|c| c.kind == Kind::Dolphin), "no new pod in the lull");
            }
            return;
        }
    }
    panic!("the pod never came and went (came at {came:?})");
}

#[test]
fn sharks_cruise_the_deep_and_circle_a_ship_lying_still() {
    let mut w = quiet_world(9);
    let pid = w.player;
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    w.clear_storm();
    let mut circling = 0;
    for _ in 0..4000 {
        w.sea.set_weather(1.0, Dir8::W);
        w.step();
        let c = w.ship(pid).unwrap().center();
        circling = w.sealife.iter().filter(|x| x.kind == Kind::Shark && x.around.is_none() && x.ring > 0.0 && (x.pos.dist(c) - x.ring).abs() < 0.35).count();
        if circling > 0 {
            break;
        }
    }
    assert!(circling > 0, "a shark found her lying still and circles her");
    let c = w.ship(pid).unwrap().center();
    assert!(w.sharks_about(c, 5.0) >= 1);
    // it keeps going round, a little off the hull
    let before = w.sealife.iter().find(|x| x.kind == Kind::Shark && x.ring > 0.0).unwrap().phase;
    for _ in 0..10 {
        w.sea.set_weather(1.0, Dir8::W);
        w.step();
    }
    let s = w.sealife.iter().find(|x| x.kind == Kind::Shark && x.ring > 0.0).expect("still circling");
    assert!(s.phase != before, "going round");
    let half = w.ship(pid).unwrap().spec().length * 0.5;
    assert!(s.pos.dist(c) > half, "off the hull, not in it");
}
