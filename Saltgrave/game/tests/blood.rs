//! Blood in the water: hands lost, a badly holed ship, a bitten swimmer, a ship going down and
//! a monster killed all leave slicks that fade with time, and sharks smell them and come.

use saltgrave::damage::{DamageSource, Hit};
use saltgrave::sealife::Kind;
use saltgrave::ship::{tile_of, Ammo};
use saltgrave::world::World;
use sg_engine::math::{angle_vec, v2, Dir8, Vec2};

fn quiet(seed: u64) -> World {
    let mut w = World::new(seed);
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    w.monsters.ghost_ship = false;
    w.monsters.megalodon = false;
    w.fishery.enabled = false;
    w.undock();
    w
}

fn open_sea(w: &World) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).find(|&p| w.open_deep(p)).expect("open deep water")
}

fn put(w: &mut World, p: Vec2) {
    let pid = w.player;
    let s = w.ship_mut(pid).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.facing = Dir8::N;
    s.sail = 0;
    s.move_acc = 0.0;
}

#[test]
fn hands_cut_down_bleed_into_the_sea() {
    let mut w = quiet(3);
    let sea = open_sea(&w);
    put(&mut w, sea);
    let c = w.player_ship().unwrap().center();
    assert_eq!(w.blood_near(c, 3.0), 0.0);
    // round shot through the hull: no one hurt, no blood
    w.damage_ship(0, Hit::new(DamageSource::Cannon(Ammo::Round, saltgrave::gunnery::HitPart::Hull)).hull(2.0));
    assert_eq!(w.blood_near(c, 3.0), 0.0, "timber doesn't bleed");
    // canister across the deck: two hands down
    w.damage_ship(0, Hit::new(DamageSource::Cannon(Ammo::Grape, saltgrave::gunnery::HitPart::Deck)).crew(2.0));
    assert!(w.blood_near(c, 3.0) >= 3.9, "two hands' worth of blood");
}

#[test]
fn a_badly_holed_ship_trails_blood_and_a_sound_one_does_not() {
    let mut w = quiet(3);
    let sea = open_sea(&w);
    put(&mut w, sea);
    let pid = w.player;
    let c = w.player_ship().unwrap().center();
    for _ in 0..20 {
        w.step();
    }
    assert!(!w.ship_bleeding(pid));
    assert_eq!(w.blood_near(c, 3.0), 0.0, "a sound ship leaves none");
    {
        let s = w.ship_mut(pid).unwrap();
        s.hull_hp = s.spec().hull * 0.2;
        s.crew = s.spec().crew;
    }
    assert!(w.ship_bleeding(pid));
    for _ in 0..20 {
        w.step();
    }
    assert!(w.blood_near(c, 3.0) > 1.0, "her wounded bleed out through her");
}

#[test]
fn slicks_fade_away() {
    let mut w = quiet(3);
    let sea = open_sea(&w);
    put(&mut w, sea);
    let at = sea + v2(10.0, 0.0);
    w.spill_blood(at, 10.0);
    assert_eq!(w.blood.slicks.len(), 1);
    for _ in 0..170 {
        w.step();
    }
    let left = w.blood_near(at, 2.0);
    assert!(left > 4.0 && left < 6.0, "half gone in about 100 s ({left:.1})");
    for _ in 0..1500 {
        w.step();
    }
    assert!(w.blood.slicks.is_empty(), "and then gone");
    // and none on land
    let isl = &w.terrain.islands[0];
    let (c, _) = (isl.center, isl.radius);
    if w.terrain.height_at(c) > 0.0 {
        w.spill_blood(c, 10.0);
        assert!(w.blood.slicks.is_empty(), "blood on land soaks away");
    }
}

#[test]
fn sharks_smell_blood_and_come_to_it() {
    let mut w = quiet(4);
    let sea = open_sea(&w);
    put(&mut w, sea);
    let c = w.player_ship().unwrap().center();
    let slick = c + v2(8.0, 0.0);
    w.add_life(Kind::Shark, c + v2(-6.0, 6.0), 0.0, 0.0);
    w.spill_blood(slick, 20.0);
    let mut came = false;
    for _ in 0..300 {
        w.spill_blood(slick, 0.2);
        w.step();
        if w.sealife.iter().any(|s| s.kind == Kind::Shark && s.pos.dist(slick) < 2.0) {
            came = true;
            break;
        }
    }
    assert!(came, "the shark leaves off cruising and comes to the blood");
}

#[test]
fn blood_in_the_water_brings_more_sharks_up() {
    let count = |blood: bool| {
        let mut w = quiet(5);
        let sea = open_sea(&w);
        put(&mut w, sea);
        let c = w.player_ship().unwrap().center();
        let mut most = 0;
        for _ in 0..1500 {
            if blood {
                w.spill_blood(c + v2(5.0, 0.0), 0.3);
            }
            w.step();
            most = most.max(w.sealife.iter().filter(|s| s.kind == Kind::Shark).count());
        }
        most
    };
    let (clean, bloody) = (count(false), count(true));
    assert!(bloody > clean && bloody >= 4, "a frenzy of sharks round the blood ({bloody} vs {clean})");
}

#[test]
fn a_swimmer_a_shark_bites_bleeds() {
    let mut w = quiet(6);
    let sea = open_sea(&w);
    put(&mut w, sea);
    w.toggle_anchor().unwrap();
    w.step();
    w.leave_helm().unwrap();
    let c = w.player_ship().unwrap().center();
    let at = c + v2(1.0, 0.0);
    w.go_overboard(at).expect("over the side");
    w.add_life(Kind::Shark, at + v2(1.5, 0.0), 0.0, 0.0);
    let mut bitten = false;
    for _ in 0..200 {
        w.diver.pos = at;
        w.step();
        if w.blood.swimmer_bleed > 0 {
            bitten = true;
            break;
        }
    }
    assert!(bitten, "the shark bites and the swimmer bleeds");
    for _ in 0..10 {
        w.diver.pos = at;
        w.step();
    }
    assert!(w.blood_near(at, 2.0) > 3.0, "blood in the water round them");
}
