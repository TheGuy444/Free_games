//! Your consorts and the sea monsters: when the kraken, the serpent or the Megalodon comes for
//! you, the ships sailing in company with you come about and fight it, as a pirate band does
//! for one of its own; they don't lie off and watch you go under.

use saltgrave::ai::{Ai, Role};
use saltgrave::items::Item;
use saltgrave::monsters::serpent::SERPENT_HP;
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::world::World;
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
    w.estate.raid_cd = u32::MAX;
    w.pirate_cfg.max_bands = 1;
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    w.monsters.ghost_ship = false;
    w.monsters.megalodon_rarity = 0.0;
    w.fishery.enabled = false;
    w.undock();
    w
}

/// Open deep water in the Reaches with room round it for a fleet.
fn open_sea(w: &World, skip: usize) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let roomy = |p: Vec2| w.open_deep(p) && (0..8).all(|i| w.open_deep(p + angle_vec(i as f32 / 8.0 * 6.283) * 9.0));
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| roomy(p)).nth(skip).expect("open deep water")
}

fn put(w: &mut World, id: u32, p: Vec2, facing: Dir8) {
    let s = w.ship_mut(id).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.facing = facing;
    s.prev_facing = facing;
    s.sail = 0;
}

fn arm(w: &mut World, id: u32) {
    let s = w.ship_mut(id).unwrap();
    s.hold.add(Item::RoundShot, 300);
    s.hold.add(Item::Powder, 300);
    s.hold.add(Item::Rations, 60);
    s.crew = s.spec().crew;
    s.hull_hp = s.spec().hull;
}

fn afloat(w: &World, id: u32) -> bool {
    w.ship(id).map(|s| s.alive && s.sinking.is_none()).unwrap_or(false)
}

/// The player out at sea with two Brigantine consorts on her quarters, `off` astern: returns
/// their ids.
fn sailing_in_company(w: &mut World, sea: Vec2, off: f32) -> (u32, [u32; 2]) {
    let pid = w.player;
    put(w, pid, sea, Dir8::E);
    arm(w, pid);
    let mut consorts = [0; 2];
    for (k, off) in [v2(-off, off * 0.5), v2(-off, -off * 0.5)].into_iter().enumerate() {
        let at = tile_of(sea + off);
        let spot = w.find_spot(at, HullKind::Brigantine, Dir8::E).expect("room for a consort");
        let id = w.spawn_ship(HullKind::Brigantine, Faction::Player, "Consort", "a mate", spot, Dir8::E);
        arm(w, id);
        w.ais.push(Ai::new(id, Role::Consort));
        w.estate.fleet.push(id);
        consorts[k] = id;
    }
    w.step();
    (pid, consorts)
}

#[test]
fn consorts_fight_the_kraken_that_has_hold_of_you() {
    let mut w = quiet_world(7);
    let sea = open_sea(&w, 3);
    let (pid, consorts) = sailing_in_company(&mut w, sea, 12.0);
    assert!(w.raise_kraken(pid), "it rises under you in open deep water");
    let mut fired = [false; 2];
    let mut closest = [f32::MAX; 2];
    let mut killed = false;
    for k in 0..400 {
        // you fire back too, as each battery loads
        w.intent.fire = [k % 2 == 0, k % 2 == 1];
        w.step();
        if let Some(b) = w.kraken_body().filter(|_| w.kraken.as_ref().is_some_and(|k| k.active())) {
            for (k, &id) in consorts.iter().enumerate() {
                if let Some(s) = w.ship(id) {
                    closest[k] = closest[k].min(s.center().dist(b));
                    fired[k] |= s.reload.iter().any(|&r| r > 0);
                }
            }
        }
        killed |= w.kraken.as_ref().is_some_and(|k| k.dead());
        if w.kraken.is_none() {
            break;
        }
    }
    for k in 0..2 {
        assert!(fired[k] && closest[k] < 7.0, "consort {k} came about and fought it (fired {}, closest {:.1})", fired[k], closest[k]);
    }
    assert!(killed, "between you, you killed it (hp left {:?})", w.kraken.as_ref().map(|k| k.hp));
    assert!(afloat(&w, pid), "and you weren't pulled under");
}

#[test]
fn consorts_box_you_in_and_fire_on_the_serpent() {
    let mut w = quiet_world(9);
    let sea = open_sea(&w, 0);
    let (pid, consorts) = sailing_in_company(&mut w, sea, 6.0);
    w.clear_storm();
    w.sea.set_weather(1.5, Dir8::W);
    w.skip_to_hour(23.0);
    assert!(w.raise_serpent(pid), "a calm night out at sea");
    let mut fired = [false; 2];
    let mut closest = [f32::MAX; 2];
    let mut low = SERPENT_HP;
    for _ in 0..600 {
        w.sea.set_weather(1.5, Dir8::W);
        w.step();
        let Some(sp) = w.serpent.as_ref() else { break };
        low = low.min(sp.hp);
        if !sp.active() {
            continue;
        }
        let pc = w.player_ship().unwrap().center();
        for (k, &id) in consorts.iter().enumerate() {
            if let Some(s) = w.ship(id) {
                closest[k] = closest[k].min(s.center().dist(pc));
                fired[k] |= s.reload.iter().any(|&r| r > 0);
            }
        }
    }
    for k in 0..2 {
        assert!(closest[k] < 8.0, "consort {k} came up and took station on you (closest {:.1})", closest[k]);
    }
    assert!(fired.iter().any(|&f| f), "they fired into it");
    assert!(low < SERPENT_HP, "and hurt it");
}

#[test]
fn consorts_fight_the_megalodon_hunting_you() {
    let mut w = quiet_world(11);
    let sea = open_sea(&w, 5);
    let (pid, consorts) = sailing_in_company(&mut w, sea, 12.0);
    // keep you on the spot so it's you it hunts, and they who must come to you
    assert!(w.raise_megalodon_at(sea + v2(9.0, 0.0)), "it comes up in deep water");
    let mut fired = [false; 2];
    let mut hunted_you = false;
    for _ in 0..1500 {
        w.step();
        let Some(m) = w.megs.beast.as_ref() else { break };
        if m.dead() {
            break;
        }
        hunted_you |= m.target() == Some(pid) && m.hunting();
        if m.hunting() && m.target().is_some_and(|t| t == pid || consorts.contains(&t)) {
            for (k, &id) in consorts.iter().enumerate() {
                fired[k] |= w.ship(id).is_some_and(|s| s.reload.iter().any(|&r| r > 0));
            }
        }
    }
    assert!(hunted_you || fired.iter().any(|&f| f), "it went for the fleet");
    assert!(fired.iter().all(|&f| f), "both consorts fought it ({fired:?})");
}
