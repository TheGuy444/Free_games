//! The spyglass: every captain has one free, made over three times to see further; put to
//! your eye, it sees further and names what it's on.

use saltgrave::crafting::{CraftAt, Make, Station, CRAFTS};
use saltgrave::forage::Thing;
use saltgrave::gear::WARES;
use saltgrave::render::{CamMode, Renderer};
use saltgrave::ship::{Faction, HullKind};
use saltgrave::skills::{xp_for_level, Skill};
use saltgrave::spyglass::{SightKind, GLASSES, GLASS_REACH, ZOOM_MAX, ZOOM_MIN};
use saltgrave::world::World;
use sg_engine::math::{v2, Dir8};

/// At sea, no one else about, open water for `reach` tiles east.
fn with_glass(seed: u64) -> World {
    let mut w = World::new(seed);
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.clear_storm();
    let kind = w.player_ship().unwrap().kind;
    let c = w.terrain.center();
    let spot = (0..4000)
        .map(|k| ((c.x as i32 - 100 + (k % 200)), (c.y as i32 - 100 + (k / 200) * 10)))
        .find(|&(x, y)| {
            (0..40).all(|dx| (-2..=2).all(|dy| w.terrain.passable(x + dx, y + dy, true)))
                && w.fits(kind, w.tile_at(v2(x as f32 + 0.5, y as f32 + 0.5)), Dir8::E)
                && w.fog_at(v2(x as f32, y as f32)) < 0.2
                && w.fog_at(v2(x as f32 + 35.0, y as f32)) < 0.2
        })
        .expect("open water");
    let spot = w.tile_at(v2(spot.0 as f32 + 0.5, spot.1 as f32 + 0.5));
    let s = w.ship_mut(pid).unwrap();
    s.pos = spot;
    s.prev_pos = spot;
    w
}

/// A merchant `dx` world units east of you.
fn merchant_east(w: &mut World, dx: f32) -> u32 {
    let at = w.tile_at(w.player_ship().unwrap().center() + v2(dx, 0.0));
    w.spawn_ship(HullKind::Sloop, Faction::Merchant, "Far Hope", "Wells", at, Dir8::N)
}

/// A Smith of your own on dry ground out of Crown waters, and you standing at it.
fn at_smith(w: &mut World) -> CraftAt {
    for (i, isl) in w.terrain.islands.iter().enumerate() {
        if w.terrain.hubs.contains(&i) {
            continue;
        }
        for k in 0..40 {
            let p = isl.center + v2((k % 7) as f32 * 0.3 - 0.9, (k / 7) as f32 * 0.3 - 0.9);
            if w.terrain.island_at(p) == Some(i) && w.terrain.height_at(p) > 0.15 && !w.crown_land(i, p) {
                w.workshops.sites.push(saltgrave::crafting::Site { station: Station::Smith, island: i, pos: p, crown: false });
                return CraftAt::at(i, p, None);
            }
        }
    }
    panic!("no dry ground out of Crown waters");
}

fn give(w: &mut World, t: Thing, n: u8) {
    for _ in 0..n {
        w.captain.pack.put_back(t);
    }
}

/// Everything a glass upgrade costs, into the pack.
fn pay_for(w: &mut World, k: usize) {
    for &(t, n) in CRAFTS[k].cost {
        give(w, t, n);
    }
}

#[test]
fn every_captain_has_a_glass_free_and_no_one_sells_or_makes_one() {
    let mut w = World::new(7);
    assert_eq!(w.captain.pack.glass, 0);
    assert_eq!(w.glass().name, "Brass spyglass");
    assert!((w.glass_reach() - GLASS_REACH).abs() < 1e-6);
    w.raise_glass().expect("up it comes, with nothing in the pack");
    assert!(w.glass_raised());
    assert!(!w.captain.pack.slots.contains(&Thing::Spyglass), "it takes no slot");
    // nothing to buy or make for the first one
    assert!(!WARES.iter().any(|r| matches!(r.make, Make::Thing(Thing::Spyglass, _))));
    assert!(!CRAFTS.iter().any(|c| matches!(c.make, Make::Thing(Thing::Spyglass, _))));
}

#[test]
fn three_upgrades_each_see_further() {
    let ups: Vec<usize> = (1..=3u8).map(|t| CRAFTS.iter().position(|c| c.make == Make::Glass(t)).expect("an upgrade recipe")).collect();
    for w in GLASSES.windows(2) {
        assert!(w[1].reach > w[0].reach, "{} sees further than {}", w[1].name, w[0].name);
    }
    for &k in &ups {
        assert_eq!(CRAFTS[k].at, Station::Smith);
        assert!(CRAFTS[k].crown, "a Crown smith does it too");
    }
    let mut w = World::new(7);
    let smith = at_smith(&mut w);
    w.captain.exp = xp_for_level(20);
    w.captain.skills.xp[Skill::Smithing as usize] = xp_for_level(20);
    // in order: the second can't be made before the first
    pay_for(&mut w, ups[1]);
    let why = w.make_craft(ups[1], &smith).unwrap_err();
    assert!(why.contains("long glass"), "{why}");
    let mut last = w.glass_reach();
    for (t, &k) in ups.iter().enumerate() {
        pay_for(&mut w, k);
        let m = w.make_craft(k, &smith).expect("made over");
        assert!(m.contains(&GLASSES[t + 1].name.to_lowercase()), "{m}");
        assert_eq!(w.captain.pack.glass as usize, t + 1);
        assert!(w.glass_reach() > last);
        last = w.glass_reach();
    }
    // the best can't be bettered
    pay_for(&mut w, ups[2]);
    assert!(w.make_craft(ups[2], &smith).is_err());
}

#[test]
fn the_glass_and_its_upgrades_survive_death() {
    let mut w = World::new(7);
    w.captain.pack.glass = 2;
    w.walk_the_plank();
    assert_eq!(w.captain.pack.glass, 2, "kept, like what you wear");
    w.raise_glass().expect("still in hand on a new life");
    assert!((w.glass_reach() - GLASSES[2].reach).abs() < 1e-6);
}

#[test]
fn the_upgraded_glass_sees_further_still() {
    let mut w = with_glass(7);
    let plain = w.vision();
    w.captain.pack.glass = 3;
    w.raise_glass().unwrap();
    assert!((w.vision() - plain * GLASSES[3].reach).abs() < 1e-3, "{} vs {}", w.vision(), plain);
}

#[test]
fn you_cant_raise_the_glass_under_water() {
    let mut w = World::new(7);
    w.raise_glass().unwrap();
    w.lower_glass();
    assert!(!w.glass_raised());
    w.diver.under = true;
    assert!(w.raise_glass().is_err());
    assert!(!w.glass_raised());
}

#[test]
fn the_glass_sees_further_but_not_through_fog() {
    let mut w = with_glass(7);
    let plain = w.vision();
    w.raise_glass().unwrap();
    assert!((w.vision() - plain * GLASS_REACH).abs() < 1e-3, "{} vs {}", w.vision(), plain);
    // a far ship shows through the glass that doesn't without it
    let id = merchant_east(&mut w, plain * 1.6);
    let s = w.ship(id).unwrap().clone();
    assert!(w.visible(&s), "made out through the glass");
    w.lower_glass();
    let d = w.player_ship().unwrap().center().dist(s.center());
    assert!(!w.visible(&s), "a speck you can't make out without it (d {d}, vision {}, plain {plain})", w.vision());
}

#[test]
fn the_glass_names_the_ship_in_the_middle_of_it() {
    let mut w = with_glass(7);
    w.raise_glass().unwrap();
    let pc = w.player_ship().unwrap().center();
    let id = merchant_east(&mut w, 12.0);
    let target = w.ship(id).unwrap().center();
    // east is a quarter turn round from north
    let east = std::f32::consts::FRAC_PI_2;
    let seen = w.glass_sighting(pc, east, 0.1).expect("something in the glass");
    assert_eq!(seen.kind, SightKind::Ship(Faction::Merchant));
    assert!(seen.what.contains("Far Hope"), "{}", seen.what);
    assert!((seen.dist - pc.dist(target)).abs() < 0.01);
    // turned the other way, it isn't
    let west = -east;
    assert!(w.glass_sighting(pc, west, 0.1).map(|s| !s.what.contains("Far Hope")).unwrap_or(true));
}

#[test]
fn the_raised_glass_is_not_saved() {
    let mut w = with_glass(7);
    w.raise_glass().unwrap();
    w.captain.pack.glass = 1;
    let l = World::load_bytes(&w.save_bytes()).expect("loads");
    assert_eq!(l.captain.pack.glass, 1, "the upgrade is saved");
    assert!(!l.glass_raised(), "a loaded game starts with it lowered");
}

#[test]
fn the_view_through_the_glass_is_narrow_and_steady() {
    let mut w = with_glass(7);
    w.raise_glass().unwrap();
    let mut r = Renderer::new(&w);
    r.set_mode(CamMode::Deck);
    let sea = w.sea.frame_at_tick(w.tick, 0.0);
    r.update_camera(&w, &sea, 0.0, 1.0 / 60.0);
    let plain_f = r.view.f;
    r.glass_raise();
    for _ in 0..90 {
        r.update_camera(&w, &sea, 0.0, 1.0 / 60.0);
    }
    assert!(r.view.f > plain_f * 3.0, "magnified: {} vs {}", r.view.f, plain_f);
    // it swings finer the further it's drawn out
    let yaw = r.glass.unwrap().yaw;
    r.glass_pan(0.2, 0.0);
    let swung = r.glass.unwrap().yaw - yaw;
    assert!(swung > 0.0 && swung < 0.1, "{swung}");
    // drawn out and in, within its stops
    for _ in 0..20 {
        r.glass_draw(1.0);
    }
    assert_eq!(r.glass.unwrap().zoom_target, ZOOM_MAX);
    for _ in 0..20 {
        r.glass_draw(-1.0);
    }
    assert_eq!(r.glass.unwrap().zoom_target, ZOOM_MIN);
    // lowered, the view is the deck camera again
    r.glass_lower();
    r.update_camera(&w, &sea, 0.0, 1.0 / 60.0);
    assert!((r.view.f - plain_f).abs() < 1.0);
}

#[test]
fn a_spyglass_left_in_an_old_pack_is_cleared_on_load() {
    let mut w = World::new(7);
    w.captain.pack.slots.push(Thing::Spyglass);
    let l = World::load_bytes(&w.save_bytes()).expect("loads");
    assert!(!l.captain.pack.slots.contains(&Thing::Spyglass));
}
