//! Ship damage: every source goes through one entry point and leaves scars where it struck;
//! two hulls running together both take it (the lighter one worse), slow bumps don't hurt,
//! and repairs clear the scars.

use saltgrave::ai::Role;
use saltgrave::damage::{DamageSource, Hit, ScarKind, RAM_COOLDOWN};
use saltgrave::gunnery::HitPart;
use saltgrave::ship::{tile_of, Ammo, Faction, HullKind};
use saltgrave::world::World;
use sg_engine::math::{angle_vec, v2, v3, Dir8, Vec2};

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

fn open_sea(w: &World, skip: usize) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| w.open_deep(p)).nth(skip).expect("open deep water")
}

fn put(w: &mut World, id: u32, p: Vec2, f: Dir8, sail: u8) {
    let s = w.ship_mut(id).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.facing = f;
    s.prev_facing = f;
    s.sail = sail;
}

/// You at sea in a steady breeze, nobody else about.
fn at_sea(seed: u64) -> (World, u32, Vec2) {
    let mut w = quiet_world(seed);
    w.clear_storm();
    w.sea.set_weather(5.0, Dir8::S);
    let pid = w.player;
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea, Dir8::E, 0);
    (w, pid, sea)
}

#[test]
fn a_shot_leaves_a_hole_where_it_struck() {
    let (mut w, pid, sea) = at_sea(3);
    let t = w.spawn_ship(HullKind::Sloop, Faction::Pirate, "Mark", "Rook", tile_of(sea + v2(3.0, 0.0)), Dir8::N);
    let ti = w.ship_idx(t).unwrap();
    let hp = w.ships[ti].hull_hp;
    let fb = HullKind::Sloop.spec().freeboard;
    w.damage_ship(ti, Hit::new(DamageSource::Cannon(Ammo::Round, HitPart::Hull)).hull(7.0).at(v3(0.6, -0.45, fb * 0.6)).by(pid));
    let s = &w.ships[ti];
    assert_eq!(s.hull_hp, hp - 7.0);
    assert_eq!(s.last_hit_by, Some(pid));
    let sc = s.damage.scars.last().expect("a scar");
    assert_eq!(sc.kind, ScarKind::Hole);
    assert_eq!(sc.side, -1.0, "port side, where it struck");
    assert!(sc.u > 0.0, "forward of amidships");
    assert!((sc.z - 0.6).abs() < 0.05);
    // chain through the rig tears canvas
    w.damage_ship(ti, Hit::new(DamageSource::Cannon(Ammo::Chain, HitPart::Rig)).sails(8.0).by(pid));
    assert!(w.ships[ti].damage.scars.iter().any(|s| s.kind == ScarKind::Sail));
}

#[test]
fn monsters_and_waves_mark_the_hull_and_can_sink_her() {
    let (mut w, pid, _) = at_sea(5);
    let pi = w.ship_idx(pid).unwrap();
    w.damage_ship(pi, Hit::new(DamageSource::Serpent).hull(5.0).at(v3(0.2, 0.4, 0.2)));
    assert!(w.ships[pi].damage.scars.iter().any(|s| s.kind == ScarKind::Breach && s.side == 1.0));
    assert!(w.ships[pi].damage.scars.iter().any(|s| s.kind == ScarKind::Rail));
    // the kraken's steady squeeze still marks her, a little at a time
    let before = w.ships[pi].damage.scars.len();
    for _ in 0..10 {
        w.damage_ship(pi, Hit::new(DamageSource::Kraken).hull(1.0));
    }
    assert!(w.ships[pi].damage.scars.len() > before);
    // a big enough wave finishes her
    let hp = w.ships[pi].hull_hp;
    assert!(w.damage_ship(pi, Hit::new(DamageSource::Wave).hull(hp + 1.0)));
    assert!(w.ships[pi].sinking.is_some());
}

#[test]
fn ramming_hurts_both_hulls_and_the_lighter_one_worse() {
    let (mut w, pid, sea) = at_sea(7);
    // your cutter at full sail, a galleon lying across her bow
    let g = w.spawn_ship(HullKind::Galleon, Faction::Merchant, "Great Ann", "Hobb", tile_of(sea + v2(4.5, 0.0)), Dir8::N);
    put(&mut w, g, sea + v2(4.5, 0.0), Dir8::N, 0);
    put(&mut w, pid, sea, Dir8::E, 2);
    let (p0, g0) = (w.ship(pid).unwrap().hull_hp, w.ship(g).unwrap().hull_hp);
    let mut hit = false;
    for _ in 0..60 {
        w.step();
        if w.ship(g).unwrap().hull_hp < g0 {
            hit = true;
            break;
        }
    }
    assert!(hit, "she ran into the galleon");
    let (p, gs) = (w.ship(pid).unwrap(), w.ship(g).unwrap());
    let (lost_p, lost_g) = ((p0 - p.hull_hp) / p.spec().hull, (g0 - gs.hull_hp) / gs.spec().hull);
    assert!(lost_p > 0.0 && lost_g > 0.0, "both take it: you {lost_p}, galleon {lost_g}");
    assert!(lost_p > lost_g * 2.0, "the light hull suffers more: you {lost_p}, galleon {lost_g}");
    // her bow is stove in, the galleon's side
    assert!(p.damage.scars.iter().any(|s| s.kind == ScarKind::Stove && s.u > 0.8));
    assert!(gs.damage.scars.iter().any(|s| s.kind == ScarKind::Stove));
    // and pressing on doesn't grind her down every tick
    let p1 = w.ship(pid).unwrap().hull_hp;
    for _ in 0..(RAM_COOLDOWN - 1) {
        w.step();
    }
    assert!(w.ship(pid).unwrap().hull_hp >= p1 - 0.01);
}

#[test]
fn slow_bumps_do_no_harm() {
    let (mut w, pid, sea) = at_sea(9);
    let m = w.spawn_ship(HullKind::Sloop, Faction::Merchant, "Ann", "Hobb", tile_of(sea + v2(2.2, 0.0)), Dir8::N);
    put(&mut w, m, sea + v2(2.2, 0.0), Dir8::N, 0);
    w.sea.set_weather(1.0, Dir8::S);
    put(&mut w, pid, sea, Dir8::E, 1);
    let (p0, m0) = (w.ship(pid).unwrap().hull_hp, w.ship(m).unwrap().hull_hp);
    for _ in 0..80 {
        w.step();
    }
    assert_eq!(w.ship(pid).unwrap().hull_hp, p0);
    assert_eq!(w.ship(m).unwrap().hull_hp, m0);
}

#[test]
fn repairs_clear_the_scars() {
    let (mut w, pid, _) = at_sea(11);
    let pi = w.ship_idx(pid).unwrap();
    for k in 0..6 {
        w.damage_ship(pi, Hit::new(DamageSource::Cannon(Ammo::Round, HitPart::Hull)).hull(6.0).at(v3(-0.5 + 0.2 * k as f32, 0.4, 0.15)));
    }
    assert!(w.ships[pi].damage.hull_scars() >= 6);
    assert!(w.ships[pi].wounds().settle > 0.0);
    let s = &mut w.ships[pi];
    s.hull_hp = s.spec().hull;
    w.heal_scars(pi);
    assert_eq!(w.ships[pi].damage.hull_scars(), 0);
    assert_eq!(w.ships[pi].wounds().settle, 0.0);
}
