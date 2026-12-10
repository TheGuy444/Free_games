//! The Megalodon: only ever in deep water; a damage sponge that sinks a whole pirate band of
//! five; drawn to fishing, to people in the water near fishing, to blood, and above all called up
//! by a dead kraken; it roams the Deep on its own and gives up on a ship that makes the shallows.

use saltgrave::ai::Role;
use saltgrave::fishing::Shoal;
use saltgrave::items::Item;
use saltgrave::monsters::megalodon::{Phase, Prey, MEG_HP};
use saltgrave::ship::{tile_of, HullKind};
use saltgrave::world::World;
use sg_engine::math::{angle_vec, v2, Dir8, Vec2};

const LINEUP: [HullKind; 5] = [HullKind::Brigantine, HullKind::Cutter, HullKind::Brigantine, HullKind::Cutter, HullKind::Brigantine];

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
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    w.monsters.ghost_ship = false;
    // it only comes when a test calls it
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
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).filter(|&p| roomy(p)).cycle().nth(skip).expect("open deep water")
}

fn put(w: &mut World, id: u32, p: Vec2) {
    let s = w.ship_mut(id).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    s.sail = 0;
    s.move_acc = 0.0;
}

fn afloat(w: &World, id: u32) -> bool {
    w.ship(id).map(|s| s.alive && s.sinking.is_none()).unwrap_or(false)
}

fn arm(w: &mut World, id: u32) {
    let s = w.ship_mut(id).unwrap();
    s.hold.add(Item::RoundShot, 300);
    s.hold.add(Item::Powder, 300);
    s.crew = s.spec().crew;
    s.hull_hp = s.spec().hull;
    // the balance below is against a band on stock guns and bare planking (`upgrades`)
    s.guns = 0;
    s.plate = 0;
}

/// A band of five out at sea with the Megalodon up beside them, the player far off. Fought out:
/// returns (ships of the band sunk, whether it died, the lowest its hp got, gun-ticks spent reloading).
fn fleet_fight(seed: u64) -> (usize, bool, f32, u32) {
    let mut w = quiet_world(seed);
    let skip = (seed as usize * 37) % 40;
    let sea = open_sea(&w, skip);
    let far = open_sea(&w, (skip + 300) % 600);
    let pid = w.player;
    put(&mut w, pid, far);
    let band = w.debug_band_fleet(&LINEUP, sea, Dir8((seed % 8) as u8)).expect("a fleet");
    let ids: Vec<u32> = w.band(band).unwrap().members.iter().map(|m| m.ship).collect();
    assert_eq!(ids.len(), 5);
    for &id in &ids {
        arm(&mut w, id);
    }
    w.step();
    assert!(w.raise_megalodon_at(sea + v2(9.0, 0.0)), "it comes up in deep water");
    let mut fired = 0;
    let mut low = MEG_HP;
    for _ in 0..6000 {
        w.step();
        low = low.min(w.megs.beast.as_ref().map(|m| m.hp).unwrap_or(MEG_HP));
        fired += w.ships.iter().filter(|s| ids.contains(&s.id)).map(|s| s.reload.iter().filter(|&&r| r > 0).count() as u32).sum::<u32>();
        let dead = w.megs.beast.as_ref().map(|m| m.dead()).unwrap_or(true);
        if dead || ids.iter().all(|&id| !afloat(&w, id)) {
            break;
        }
    }
    let sunk = ids.iter().filter(|&&id| !afloat(&w, id)).count();
    (sunk, w.megs.slain > 0, low, fired)
}

/// Jesse's target, over 180 fights against a band of five that stands and fights: it wipes the
/// band out about 6 times in 10 (sinks them all, or all but one that runs for the shoals); the
/// other 4 it still takes one to three of them down, and the band mostly kills it. (It was 90
/// fights, but that's too few to hold the rate to a narrow window: moving the weather onto its
/// own dice, which left the rate as it was (229 and 234 of 360 fights before and after, about
/// 64%), was enough to push the first 90 over. The window is about two and a half standard
/// deviations either side of that 64%.)
#[test]
fn it_wipes_out_a_pirate_band_of_five_six_times_in_ten() {
    let (mut wiped, mut took_some, mut other, mut slain_after) = (0, 0, 0, 0);
    for seed in 300..480 {
        let (sunk, slain, low, _) = fleet_fight(seed);
        eprintln!("seed {seed}: {sunk}/5 sunk, slain {slain}, hp down to {low:.0}");
        if !slain && sunk >= 4 {
            wiped += 1;
        } else if (1..=3).contains(&sunk) {
            took_some += 1;
            slain_after += slain as u32;
        } else {
            other += 1;
        }
    }
    eprintln!("SUMMARY wiped {wiped}/180, took 1-3 ships {took_some}/180 (slain in {slain_after} of those), other {other}/180");
    assert!((96..=130).contains(&wiped), "wipes the band about 6 in 10 ({wiped}/180)");
    assert!((48..=80).contains(&took_some), "otherwise it takes 1 to 3 ships down ({took_some}/180)");
    assert!(other <= 12, "hardly ever anything else ({other}/180)");
}

#[test]
fn it_soaks_up_many_times_what_kills_the_kraken() {
    use saltgrave::kraken::KRAKEN_HP;
    use saltgrave::monsters::megalodon::HIDE;
    assert!(MEG_HP / HIDE > KRAKEN_HP * 2.5, "nearly three krakens' worth of broadsides, even square on as it breaches");
    assert!(MEG_HP / HIDE / 0.35 > KRAKEN_HP * 7.5, "and over seven while it cruises with only its back awash");
}

#[test]
fn it_only_ever_comes_up_and_swims_in_deep_water() {
    let mut w = quiet_world(11);
    // not in the harbor
    let pid = w.player;
    let home = w.player_ship().unwrap().center();
    assert!(!w.raise_megalodon_at(home), "not in Crown waters");
    // not off a beach
    let isl = w.terrain.islands.iter().position(|i| i.kind == saltgrave::terrain::IslandKind::Islet).unwrap();
    let (c, r) = (w.terrain.islands[isl].center, w.terrain.islands[isl].radius);
    let shore = (0..400)
        .map(|k| c + angle_vec(k as f32 * 0.37) * (r * 0.5 + k as f32 * 0.05))
        .find(|&p| (-0.5..-0.05).contains(&w.terrain.height_at(p)))
        .expect("shoal water off the islet");
    assert!(!w.raise_megalodon_at(shore), "not in shoal water");
    // left alone, it roams the Deep, and never once comes out of deep water
    let sea = open_sea(&w, 0);
    let far = open_sea(&w, 300);
    put(&mut w, pid, far);
    assert!(w.raise_megalodon_at(sea));
    let start = sea;
    let mut furthest: f32 = 0.0;
    for _ in 0..2500 {
        w.step();
        let Some(m) = w.megs.beast.as_ref() else { break };
        assert!(w.megalodon_water(m.pos), "always in deep water ({:?})", m.pos);
        furthest = furthest.max(m.pos.dist(start));
    }
    assert!(furthest > 60.0, "it swims about the world on its own (got {furthest:.0} from where it rose)");
}

#[test]
fn a_dead_kraken_calls_it_up_through_the_blood() {
    let mut w = quiet_world(9);
    w.monsters.kraken = true;
    let pid = w.player;
    w.ship_mut(pid).unwrap().kind = HullKind::Frigate;
    arm(&mut w, pid);
    {
        let s = w.ship_mut(pid).unwrap();
        s.sails_hp = s.spec().sails;
    }
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    assert!(w.raise_kraken(pid));
    w.monsters.kraken = false;
    let mut slain_at = None;
    for k in 0..400 {
        if w.kraken.as_ref().is_some_and(|k| k.active()) {
            w.intent.fire = [k % 2 == 0, k % 2 == 1];
        }
        w.step();
        if slain_at.is_none() && w.krakens_slain > 0 {
            slain_at = w.kraken_body().or(Some(sea));
            assert!(w.blood_near(slain_at.unwrap(), 6.0) > 100.0, "the sea runs red round it");
        }
        if slain_at.is_some() && w.megs.beast.is_some() {
            break;
        }
    }
    let at = slain_at.expect("the frigate kills the kraken");
    let m = w.megs.beast.as_ref().expect("and the Megalodon comes up");
    assert!(m.pos.dist(at) < 20.0, "right where the kraken died ({:.0} off)", m.pos.dist(at));
    // and it isn't called if it's switched off
    let mut w2 = quiet_world(9);
    w2.monsters.megalodon = false;
    w2.monsters.kraken = true;
    let pid = w2.player;
    w2.ship_mut(pid).unwrap().kind = HullKind::Frigate;
    arm(&mut w2, pid);
    put(&mut w2, pid, sea);
    assert!(w2.raise_kraken(pid));
    w2.monsters.kraken = false;
    for k in 0..400 {
        if w2.kraken.as_ref().is_some_and(|k| k.active()) {
            w2.intent.fire = [k % 2 == 0, k % 2 == 1];
        }
        w2.step();
    }
    assert!(w2.krakens_slain > 0);
    assert!(w2.megs.beast.is_none() && w2.megs.called.is_none(), "switched off, nothing comes");
}

/// Your cutter at anchor over a tuna shoal out in deep water.
fn fishing_in_the_deep(seed: u64) -> World {
    let mut w = quiet_world(seed);
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    let sea = open_sea(&w, 0);
    put(&mut w, pid, sea);
    w.captain.skills.xp[saltgrave::skills::Skill::Fishing as usize] = saltgrave::skills::xp_for_level(Shoal::Tuna.level());
    let c = w.player_ship().unwrap().center();
    w.spawn_fishing_spot(c + v2(0.5, 0.0), Shoal::Tuna);
    w.intent.work = true;
    w.step();
    assert!(w.fishery.anchor.is_some(), "anchored to fish");
    w
}

fn keep_fishing(w: &mut World) {
    for s in &mut w.fishery.spots {
        s.stock = s.stock.max(20);
        s.ttl = s.ttl.max(100);
    }
    let pid = w.player;
    if let Some(s) = w.ship_mut(pid) {
        s.hold = saltgrave::items::Inv::new();
    }
}

#[test]
fn it_comes_a_long_way_to_a_ship_fishing_the_deep() {
    let mut w = fishing_in_the_deep(4);
    let pid = w.player;
    let c = w.player_ship().unwrap().center();
    // it comes up 55 off, out of sight
    let at = (0..64).map(|k| c + angle_vec(k as f32 / 64.0 * 6.283) * 55.0).find(|&p| w.megalodon_water(p)).unwrap();
    assert!(w.raise_megalodon_at(at));
    let mut on_us = false;
    for _ in 0..600 {
        keep_fishing(&mut w);
        w.step();
        if w.megs.beast.as_ref().is_some_and(|m| m.prey == Some(Prey::Ship(pid))) {
            on_us = true;
            break;
        }
    }
    assert!(on_us, "it finds the ship fishing and comes for her");
}

#[test]
fn it_goes_for_someone_in_the_water_by_the_fishing() {
    let mut w = fishing_in_the_deep(4);
    let c = w.player_ship().unwrap().center();
    w.leave_helm().unwrap();
    w.go_overboard(c + v2(0.8, 0.0)).expect("over the side");
    assert!(w.diver.swimming);
    let at = (0..64).map(|k| c + angle_vec(k as f32 / 64.0 * 6.283) * 35.0).find(|&p| w.megalodon_water(p)).unwrap();
    assert!(w.raise_megalodon_at(at));
    let breath = w.diver.breath;
    let mut bitten = false;
    for _ in 0..400 {
        keep_fishing(&mut w);
        w.diver.pos = c + v2(0.8, 0.0);
        w.step();
        if w.diver.breath + 40 < breath || w.diver.blackouts > 0 {
            bitten = true;
            break;
        }
    }
    assert!(bitten, "it takes the swimmer");
    assert!(w.blood.swimmer_bleed > 0 || w.blood_near(c, 5.0) > 1.0, "and they bleed");
}

#[test]
fn blood_draws_it_from_far_off() {
    let mut w = quiet_world(6);
    let pid = w.player;
    let sea = open_sea(&w, 0);
    let far = open_sea(&w, 300);
    put(&mut w, pid, far);
    assert!(w.raise_megalodon_at(sea));
    // a big slick 80 off
    let slick = (0..64).map(|k| sea + angle_vec(k as f32 / 64.0 * 6.283) * 80.0).find(|&p| w.megalodon_water(p)).unwrap();
    w.spill_blood(slick, 60.0);
    let mut fed = false;
    for _ in 0..800 {
        w.step();
        if w.megs.beast.as_ref().is_some_and(|m| matches!(m.phase, Phase::Feeding(_)) && m.pos.dist(slick) < 6.0) {
            fed = true;
            break;
        }
    }
    assert!(fed, "it smells the blood and comes to feed");
}

#[test]
fn a_ship_that_makes_shoal_water_gets_away() {
    let mut w = quiet_world(13);
    let pid = w.player;
    // a cutter just off an islet's shoals, the Megalodon out in the deep beyond her
    let isl = w.terrain.islands.iter().position(|i| i.kind == saltgrave::terrain::IslandKind::Islet).unwrap();
    let (c, r) = (w.terrain.islands[isl].center, w.terrain.islands[isl].radius);
    let mut spot = None;
    'find: for k in 0..64 {
        let dir = angle_vec(k as f32 / 64.0 * 6.283);
        for d in 0..60 {
            let p = c + dir * (r + d as f32 * 0.5);
            if !w.megalodon_water(p) && w.fits_at(HullKind::Cutter, p, Dir8::N) && w.megalodon_water(p + dir * 12.0) {
                spot = Some((p, dir));
                break 'find;
            }
        }
    }
    let (p, dir) = spot.expect("shoal water by deep water");
    put(&mut w, pid, p);
    assert!(w.raise_megalodon_at(p + dir * 12.0));
    w.megs.beast.as_mut().unwrap().prey = Some(Prey::Ship(pid));
    w.megs.beast.as_mut().unwrap().phase = Phase::Stalking(10);
    let hull = w.player_ship().unwrap().hull_hp;
    let mut gave_up = false;
    for _ in 0..200 {
        w.step();
        if w.megs.beast.as_ref().is_some_and(|m| m.prey.is_none()) {
            gave_up = true;
            break;
        }
    }
    assert!(gave_up, "it can't follow her in, and gives up");
    assert_eq!(w.player_ship().unwrap().hull_hp, hull, "not a scratch on her");
}

#[test]
fn it_comes_up_on_its_own_more_often_while_you_fish_the_deep() {
    // with the dice turned right up, it comes while you fish; switched off, never
    let mut w = fishing_in_the_deep(8);
    w.monsters.megalodon_rarity = 40.0;
    let mut came = false;
    for _ in 0..3000 {
        keep_fishing(&mut w);
        w.step();
        if w.megs.beast.is_some() {
            came = true;
            break;
        }
    }
    assert!(came, "it comes up round a ship fishing the deep");
    let mut w = fishing_in_the_deep(8);
    w.monsters.megalodon_rarity = 40.0;
    w.monsters.megalodon = false;
    for _ in 0..3000 {
        keep_fishing(&mut w);
        w.step();
    }
    assert!(w.megs.beast.is_none(), "switched off, it never comes");
}

#[test]
fn killed_it_leaves_its_teeth() {
    let mut w = quiet_world(6);
    let pid = w.player;
    let sea = open_sea(&w, 0);
    // a frigate lying right beside it as it breaches
    w.ship_mut(pid).unwrap().kind = HullKind::Frigate;
    arm(&mut w, pid);
    put(&mut w, pid, sea + v2(0.0, 4.0));
    assert!(w.raise_megalodon_at(sea));
    w.megs.beast.as_mut().unwrap().hp = 1.0;
    let crates = w.crates.len();
    for _ in 0..4 {
        if let Some(m) = w.megs.beast.as_mut().filter(|m| !m.dead()) {
            m.phase = Phase::Striking(5);
            m.pos = sea;
        }
        w.intent.fire = [true, true];
        w.step();
    }
    assert_eq!(w.megs.slain, 1, "slain");
    let got: u32 = w.crates[crates..].iter().map(|c| c.items.get(Item::MegalodonTooth)).sum();
    assert!(got >= 3, "its teeth come up with the salvage");
}
