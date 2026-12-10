//! Ships drawn into monster fights by coming near them, with no player about: the
//! `engage::ENGAGEMENTS` table is whole, privateers are prey too and fight back, a privateer
//! passing close stands by a friend the kraken has hold of but lets it have an enemy, and
//! merchants keep clear of the Megalodon.

use saltgrave::ai::Role;
use saltgrave::engage::{engagement, Crew, Stake, ENGAGEMENTS};
use saltgrave::items::Item;
use saltgrave::monsters::{MonsterKind, MONSTERS};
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
    for k in MonsterKind::ALL {
        *w.monsters.knobs_mut(k).0 = false;
    }
    w.undock();
    w
}

/// Open deep water in the Reaches with room round it.
fn open_sea(w: &World, skip: usize) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let roomy = |p: Vec2| w.open_deep(p) && (0..8).all(|i| w.open_deep(p + angle_vec(i as f32 / 8.0 * 6.283) * 12.0));
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| roomy(p)).cycle().nth(skip).expect("open deep water")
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
    s.crew = s.spec().crew;
}

/// The player's ship out of it, far off.
fn send_you_away(w: &mut World) {
    let far = open_sea(w, 300);
    let pid = w.player;
    put(w, pid, far, Dir8::N);
}

#[test]
fn every_crew_has_a_row_for_every_monster_captains_answer() {
    for d in MONSTERS.iter().filter(|d| d.ai.is_some()) {
        for c in Crew::ALL {
            let n = ENGAGEMENTS.iter().filter(|e| e.crew == c && e.monster == d.kind).count();
            assert_eq!(n, 1, "{:?} against the {}: one row", c, d.name);
        }
    }
    for e in &ENGAGEMENTS {
        assert!(e.rally_r >= 0.0 && e.aggro_r >= 0.0 && e.shy_r >= 0.0, "{:?} {:?}", e.crew, e.monster);
        assert!(e.aggro_r <= e.rally_r || e.rally_r == 0.0, "{:?} {:?}: comes further for strangers than for her own", e.crew, e.monster);
        assert!(MONSTERS.iter().any(|d| d.kind == e.monster && d.ai.is_some()), "{:?}: no captain answers it", e.monster);
    }
    // the rows pirates and consorts have always fought by (the fleet odds are tuned on them)
    let k = engagement(Crew::Pirate, MonsterKind::Kraken).unwrap();
    assert!(k.prey && k.rally_r == 40.0 && k.aggro_r == 16.0);
    assert!(engagement(Crew::Privateer, MonsterKind::Kraken).unwrap().prey, "the kraken comes for privateers too");
    assert!(engagement(Crew::Privateer, MonsterKind::Serpent).unwrap().prey, "and so does the serpent");
}

#[test]
fn a_privateer_on_a_run_is_taken_by_the_kraken_and_fights_it() {
    let mut w = quiet_world(7);
    send_you_away(&mut w);
    let at = open_sea(&w, 0);
    let cid = w.crown.companies[0].id;
    let id = w.debug_privateer_near(cid, at, true).expect("a company ship at sea");
    put(&mut w, id, at, Dir8::E);
    arm(&mut w, id);
    let me = w.ship(id).unwrap().clone();
    assert_eq!(w.crew_of(&me), Some(Crew::Privateer));
    assert!(w.monster_prey(MonsterKind::Kraken, &me));
    assert!(w.raise_kraken(id), "it rises under her");
    let mut fired = false;
    for _ in 0..80 {
        w.step();
        fired |= w.ship(id).map(|s| s.reload.iter().any(|&r| r > 0)).unwrap_or(false);
        if w.kraken.is_none() {
            break;
        }
    }
    assert!(fired, "held fast, she fires into it");
}

#[test]
fn a_passing_privateer_stands_by_a_friend_but_leaves_an_enemy_to_it() {
    let mut w = quiet_world(7);
    send_you_away(&mut w);
    let at = open_sea(&w, 0);
    let band = w.debug_band_fleet(&[HullKind::Brigantine], at, Dir8::E).unwrap();
    let flag = w.band(band).unwrap().flagship();
    put(&mut w, flag, at, Dir8::E);
    arm(&mut w, flag);
    let cid = w.crown.companies[0].id;
    let pv = w.debug_privateer_near(cid, at + v2(0.0, 10.0), true).expect("a company ship at sea");
    put(&mut w, pv, at + v2(0.0, 10.0), Dir8::E);
    arm(&mut w, pv);
    assert!(w.raise_kraken(flag));
    let body = w.kraken_body().unwrap();
    let d = w.ship(pv).unwrap().center().dist(body);
    assert!(d < 16.0, "close by ({d:.1})");
    // at peace with the band: she comes about to save them
    let me = w.ship(pv).unwrap().clone();
    assert_eq!(w.monster_stake(&me, MonsterKind::Kraken, flag, d), Some(Stake::Bystander));
    // at war: she lets it have them
    w.company_declares_war(cid, band);
    let me = w.ship(pv).unwrap().clone();
    assert_eq!(w.monster_stake(&me, MonsterKind::Kraken, flag, d), None);
    // and from twice as far off, she never noticed
    w.crown.companies[0].wars.clear();
    assert_eq!(w.monster_stake(&me, MonsterKind::Kraken, flag, 32.0), None);

    // played out at peace: she closes on it and her guns go off into it
    let mut w2 = quiet_world(7);
    send_you_away(&mut w2);
    let band = w2.debug_band_fleet(&[HullKind::Brigantine], at, Dir8::E).unwrap();
    let flag = w2.band(band).unwrap().flagship();
    put(&mut w2, flag, at, Dir8::E);
    arm(&mut w2, flag);
    let pv = w2.debug_privateer_near(cid, at + v2(0.0, 10.0), true).unwrap();
    put(&mut w2, pv, at + v2(0.0, 10.0), Dir8::E);
    arm(&mut w2, pv);
    assert!(w2.raise_kraken(flag));
    let mut closest = f32::MAX;
    let mut fired = false;
    for _ in 0..200 {
        w2.step();
        let (Some(b), Some(s)) = (w2.kraken_body(), w2.ship(pv)) else { break };
        if w2.kraken.as_ref().is_some_and(|k| k.active()) {
            closest = closest.min(s.center().dist(b));
            fired |= s.reload.iter().any(|&r| r > 0);
        }
        if w2.kraken.is_none() {
            break;
        }
    }
    assert!(fired && closest < 8.0, "the privateer came about and fought it (closest {closest:.1})");
}

#[test]
fn a_merchant_cracks_on_away_from_the_megalodon() {
    let mut w = quiet_world(11);
    send_you_away(&mut w);
    let at = open_sea(&w, 0);
    let m = w.spawn_ship(HullKind::Sloop, Faction::Merchant, "Fair Wind", "Ames", tile_of(at), Dir8::E);
    w.ais.push(saltgrave::ai::Ai::new(m, Role::Merchant));
    put(&mut w, m, at, Dir8::E);
    assert_eq!(w.crew_of(w.ship(m).unwrap()), Some(Crew::Trader));
    assert!(w.force_megalodon());
    // up just off her quarter, close enough to see the fin, not yet after her
    let fin = at + v2(-18.0, 4.0);
    w.megs.beast.as_mut().unwrap().pos = fin;
    let d0 = w.ship(m).unwrap().center().dist(fin);
    let mut sail = 0;
    for _ in 0..30 {
        w.step();
        sail = sail.max(w.ship(m).unwrap().sail);
    }
    let pos = w.megs.beast.as_ref().map(|b| b.pos).unwrap_or(fin);
    let d1 = w.ship(m).unwrap().center().dist(pos);
    assert_eq!(sail, 2, "she cracks on");
    assert!(d1 > d0 || w.megs.beast.as_ref().and_then(|b| b.target()) == Some(m), "and opens the range ({d0:.1} to {d1:.1}) unless it's already on her");
}
