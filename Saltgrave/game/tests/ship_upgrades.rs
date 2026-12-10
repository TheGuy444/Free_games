//! Ship upgrades: bronze, iron and steel guns and plate, fitted at a shipwright, and what they
//! do to a broadside; the metals they take come out of the ground; NPC yards fit them too.

use saltgrave::crafting::{craft_index, Make, Station, CRAFTS};
use saltgrave::forage::Thing;
use saltgrave::items::{Inv, Item};
use saltgrave::mining::{Ore, ORES};
use saltgrave::ship::{Ammo, Faction, HullKind};
use saltgrave::skills::{xp_for_level, Skill};
use saltgrave::upgrades::{upgrade_cost, Upgrade, GUNS, PLATES, TIERS};
use saltgrave::world::{DockSite, Event, World};
use sg_engine::math::{v2, Dir8};

fn docked(seed: u64) -> (World, usize) {
    let mut w = World::new(seed);
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold = Inv::new();
    (w, hub)
}

fn founding(w: &mut World, level: u32) {
    w.captain.skills.xp[Skill::Founding as usize] = xp_for_level(level);
}

#[test]
fn the_metals_come_out_of_the_ground_and_the_forge() {
    // copper, tin and iron lie in every world's rock...
    for seed in [1, 7, 42] {
        let w = World::new(seed);
        for ore in [Ore::IronVein, Ore::CopperVein, Ore::TinSeam] {
            assert!(w.land.veins.values().any(|&v| v == ore), "seed {}: no {}", seed, ore.name());
        }
    }
    assert!(ORES.iter().any(|o| o.item == Item::CopperOre) && ORES.iter().any(|o| o.item == Item::TinOre) && ORES.iter().any(|o| o.item == Item::IronOre));
    // ...and every metal an upgrade takes is made at the Forge
    let forged = |item: Item| CRAFTS.iter().any(|c| c.at == Station::Forge && matches!(c.make, Make::Thing(Thing::Goods(i), _) if i == item));
    for item in GUNS.iter().flat_map(|g| g.per_gun.iter()).chain(PLATES.iter().flat_map(|p| p.cost.iter())).map(|&(i, _)| i) {
        if matches!(item, Item::Bronze | Item::Iron | Item::Steel | Item::Charcoal | Item::Copper | Item::Tin) {
            assert!(forged(item), "nothing at the Forge makes {}", item.name());
        }
    }
    for name in ["Smelt copper", "Smelt tin", "Make bronze", "Smelt iron", "Make steel"] {
        assert!(craft_index(name).is_some(), "{}", name);
    }
}

#[test]
fn tiers_are_fitted_in_order_and_paid_for() {
    let (mut w, hub) = docked(5);
    let pid = w.player;
    w.ship_mut(pid).unwrap().kind = HullKind::Sloop;
    let (tier, cost) = upgrade_cost(w.player_ship().unwrap(), Upgrade::Guns).unwrap();
    assert_eq!(tier, 1, "bronze comes first");
    founding(&mut w, 1);
    assert!(w.fit_upgrade(Upgrade::Guns).unwrap_err().contains("Founding"), "it takes a founder to prove the guns");
    founding(&mut w, 20);
    assert!(w.fit_upgrade(Upgrade::Guns).unwrap_err().starts_with("Need"), "and the metal");
    w.captain.storage[hub] =
        Inv::with(&[(Item::Bronze, 500), (Item::Iron, 500), (Item::Steel, 500), (Item::Charcoal, 100), (Item::Hardwood, 100), (Item::Tar, 100)]);
    let before = w.captain.storage[hub].get(Item::Bronze);
    w.fit_upgrade(Upgrade::Guns).expect("bronze guns");
    assert_eq!(before - w.captain.storage[hub].get(Item::Bronze), cost.iter().find(|c| c.0 == Item::Bronze).unwrap().1);
    w.fit_upgrade(Upgrade::Guns).expect("iron guns");
    w.fit_upgrade(Upgrade::Guns).expect("steel guns");
    assert_eq!(w.player_ship().unwrap().guns, 3);
    assert!(w.fit_upgrade(Upgrade::Guns).is_err(), "nothing past steel");
    for _ in 1..TIERS {
        w.fit_upgrade(Upgrade::Plate).expect("plate");
    }
    let s = w.player_ship().unwrap();
    assert_eq!((s.guns, s.plate), (3, 3));
    assert!(s.gun_range() > Ammo::Round.range() * 1.2, "steel guns reach further");
    // at your own cove the warehouse pays, and a bigger hull takes more plate
    let small = upgrade_cost(&saltgrave::ship::Ship::new(0, HullKind::Cutter, Faction::Player, "", "", (0, 0), Dir8::N), Upgrade::Plate).unwrap().1;
    let big = upgrade_cost(&saltgrave::ship::Ship::new(0, HullKind::Galleon, Faction::Player, "", "", (0, 0), Dir8::N), Upgrade::Plate).unwrap().1;
    assert!(big[0].1 > small[0].1 * 3);
}

#[test]
fn upgrades_stay_with_the_ship_in_the_hangar_and_the_save() {
    let (mut w, hub) = docked(6);
    let pid = w.player;
    {
        let s = w.ship_mut(pid).unwrap();
        s.guns = 2;
        s.plate = 1;
    }
    let (w2, _) = saltgrave::save::decode(&w.save_bytes()).expect("loads");
    let s = w2.player_ship().unwrap();
    assert_eq!((s.guns, s.plate), (2, 1));
    // laid up and taken out again
    w.captain.hangar.push(saltgrave::world::StoredShip {
        hub,
        kind: HullKind::Sloop,
        name: "Spare".into(),
        hold: Inv::new(),
        hull_hp: 100.0,
        sails_hp: 100.0,
        refits: [0; saltgrave::holdings::REFIT_COUNT],
        guns: 0,
        plate: 0,
    });
    w.hangar_swap(0).expect("swap");
    let stored = w.captain.hangar.iter().find(|s| s.name != "Spare").expect("the old ship laid up");
    assert_eq!((stored.guns, stored.plate), (2, 1));
    w.hangar_swap(w.captain.hangar.len() - 1).expect("swap back");
    let s = w.player_ship().unwrap();
    assert_eq!((s.guns, s.plate), (2, 1));
}

// ------------------------------------------------------------------ gunnery

fn quiet(w: &mut World) {
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.storm.pos = v2(-500.0, -500.0);
    w.sea.storm = (w.storm.pos, 1.0);
    w.fog.clear();
}

fn deep_spot(w: &World) -> (i32, i32) {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.3;
    let c = w.terrain.center();
    for k in 0..256 {
        for j in 0..6 {
            let ang = k as f32 / 256.0 * std::f32::consts::TAU;
            let p = c + sg_engine::math::angle_vec(ang) * (r + j as f32 * 9.0);
            let (x, y) = (p.x as i32, p.y as i32);
            let ok = (-12..=12).all(|dy| (-12..=12).all(|dx| w.terrain.passable(x + dx, y + dy, true) && w.terrain.current_at(x + dx, y + dy).is_none()));
            if ok && w.terrain.sd_at(v2(x as f32, y as f32)) > 14.0 {
                return w.tile_at(v2(x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    }
    panic!("no deep spot");
}

fn tiles(world_units: f32) -> i32 {
    (world_units / saltgrave::ship::TILE).round() as i32
}

/// Your Sloop (`guns`) fires `volleys` broadsides at a Brigantine (`plate`) `range` off to
/// starboard in a light breeze. Returns the hull she lost.
fn trial(guns: u8, plate: u8, range: f32, volleys: usize) -> f32 {
    let mut w = World::new(31);
    quiet(&mut w);
    w.sea.set_weather(2.0, Dir8::E);
    let p = deep_spot(&w);
    let t = w.spawn_ship(HullKind::Brigantine, Faction::Pirate, "Target", "T", (p.0 + tiles(range), p.1), Dir8::N);
    let mut lost = 0.0;
    for _ in 0..volleys {
        {
            let s = w.ship_mut(t).unwrap();
            s.pos = (p.0 + tiles(range), p.1);
            s.prev_pos = s.pos;
            s.facing = Dir8::N;
            s.prev_facing = Dir8::N;
            s.sail = 0;
            s.speed_now = 0.0;
            s.hull_hp = 5000.0;
            s.plate = plate;
        }
        let pid = w.player;
        {
            let s = w.ship_mut(pid).unwrap();
            s.kind = HullKind::Sloop;
            s.pos = p;
            s.prev_pos = p;
            s.facing = Dir8::N;
            s.prev_facing = Dir8::N;
            s.sail = 0;
            s.crew = 12.0;
            s.ammo = Ammo::Round;
            s.guns = guns;
            s.hold = Inv::with(&[(Item::RoundShot, 500), (Item::Powder, 500)]);
            s.reload = [0, 0];
        }
        w.intent.fire = [false, true];
        for _ in 0..12 {
            w.step();
            w.events.retain(|e| !matches!(e, Event::Impact { .. }));
            if w.balls.iter().all(|b| b.dead.is_some()) && w.tick > 0 {
                break;
            }
        }
        lost += 5000.0 - w.ship(t).unwrap().hull_hp;
    }
    lost
}

#[test]
fn better_guns_hit_harder_and_plate_soaks_it() {
    let stock = trial(0, 0, 4.0, 10);
    let steel = trial(3, 0, 4.0, 10);
    let plated = trial(0, 3, 4.0, 10);
    assert!(stock > 0.0, "stock guns hit at all");
    assert!(steel > stock * 1.25, "steel guns hit harder: {:.0} vs {:.0}", steel, stock);
    assert!(plated < stock * 0.8, "steel plate soaks round shot: {:.0} vs {:.0}", plated, stock);
    // each tier of guns does more than the last; each tier of plate lets less through
    let by_gun: Vec<f32> = (0..TIERS as u8).map(|g| trial(g, 0, 4.0, 6)).collect();
    assert!(by_gun.windows(2).all(|p| p[1] > p[0]), "{:?}", by_gun);
}

#[test]
fn steel_guns_reach_what_stock_guns_cannot() {
    let mut w = World::new(32);
    quiet(&mut w);
    w.sea.set_weather(2.0, Dir8::E);
    let p = deep_spot(&w);
    // just past a stock gun's round shot
    let range = Ammo::Round.range() * 1.12;
    w.spawn_ship(HullKind::Brigantine, Faction::Pirate, "Target", "T", (p.0 + tiles(range), p.1), Dir8::N);
    let pid = w.player;
    {
        let s = w.ship_mut(pid).unwrap();
        s.pos = p;
        s.facing = Dir8::N;
        s.ammo = Ammo::Round;
    }
    let pi = w.ship_idx(pid).unwrap();
    assert!(w.best_side(pi, None).is_none(), "stock guns: out of reach");
    w.ship_mut(pid).unwrap().guns = 3;
    assert!(w.best_side(pi, None).is_some(), "steel guns: in reach");
}

#[test]
fn npc_yards_fit_their_ships() {
    let mut w = World::new(9);
    for _ in 0..3000 {
        w.step();
    }
    let npcs: Vec<_> = w.ships.iter().filter(|s| s.faction != Faction::Player && s.faction != Faction::Crown).collect();
    assert!(npcs.len() >= 8, "a sea with ships on it ({})", npcs.len());
    assert!(npcs.iter().any(|s| s.guns > 0), "some NPCs carry better guns");
    assert!(npcs.iter().any(|s| s.guns == 0), "and some don't");
    assert!(npcs.iter().any(|s| s.plate > 0), "some NPCs are plated");
    // your own ship comes out of the yard bare
    let s = w.player_ship().unwrap();
    assert_eq!((s.guns, s.plate), (0, 0));
    // the same seed fits the same ships
    let mut w2 = World::new(9);
    for _ in 0..3000 {
        w2.step();
    }
    let fit = |w: &World| w.ships.iter().map(|s| (s.id, s.guns, s.plate)).collect::<Vec<_>>();
    assert_eq!(fit(&w), fit(&w2));
}

// ------------------------------------------------------------------ how captains fight with them

use saltgrave::ai::Doctrine;
use saltgrave::ship::Ship;

fn ship(guns: u8, plate: u8) -> Ship {
    let mut s = Ship::new(1, HullKind::Brigantine, Faction::Hunter, "", "", (0, 0), Dir8::N);
    s.guns = guns;
    s.plate = plate;
    s
}

#[test]
fn stock_ships_fight_by_their_roles_doctrine_unchanged() {
    for d in [Doctrine::LINE, Doctrine::SINK] {
        assert_eq!(d.fitted(1.0, 1.0), d);
        assert_eq!(d.against(&ship(0, 0), &ship(0, 0)), d, "stock against stock is the doctrine as written");
    }
}

#[test]
fn long_guns_stand_off_short_guns_close_and_plate_calls_for_chain() {
    let line = Doctrine::LINE;
    // her steel guns outreach the target's stock: she holds off past the target's reach
    let kite = line.against(&ship(3, 0), &ship(0, 0));
    let theirs = Ammo::Round.range();
    assert!(kite.stand_off.0 > theirs, "stands off outside their reach ({:?})", kite.stand_off);
    assert!(kite.stand_off.1 <= ship(3, 0).gun_range() && kite.stand_off.1 > kite.stand_off.0, "and inside her own");
    // outreached, she closes in
    let close = line.against(&ship(0, 0), &ship(3, 0));
    assert!(close.close_in < line.close_in && close.stand_off.1 < line.stand_off.1);
    // a steel-plated target: chain her rig longer and board on shorter odds
    let plated = line.against(&ship(0, 0), &ship(0, 3));
    assert!(plated.chain_above < line.chain_above && plated.board_odds < line.board_odds);
    // her own plate keeps her in the fight longer; her own reach fights from further off
    let fit = line.fitted(GUNS[3].range, PLATES[3].nerve);
    assert!(fit.flee_below < line.flee_below && fit.close_in > line.close_in);
}

#[test]
fn a_privateer_with_long_guns_keeps_out_of_a_pirates_reach() {
    use saltgrave::ai::{Ai, Role};
    let mut w = World::new(33);
    quiet(&mut w);
    w.sea.set_weather(3.0, Dir8::E);
    let p = deep_spot(&w);
    let pid = w.player;
    w.ship_mut(pid).unwrap().pos = (p.0 - 60, p.1 - 60);
    let pirate = w.spawn_ship(HullKind::Brigantine, Faction::Pirate, "Rover", "R", p, Dir8::N);
    let hunter = w.spawn_ship(HullKind::Brigantine, Faction::Hunter, "Hunter", "H", (p.0 + tiles(14.0), p.1), Dir8::N);
    for id in [pirate, hunter] {
        let s = w.ship_mut(id).unwrap();
        s.hold = Inv::with(&[(Item::RoundShot, 400), (Item::ChainShot, 100), (Item::Powder, 500), (Item::Rations, 50)]);
        s.hull_hp = 4000.0;
    }
    w.ship_mut(hunter).unwrap().guns = 3;
    // a big crew aboard the pirate, so the hunter never thinks to board her: this is gunnery
    w.ship_mut(pirate).unwrap().crew = 80.0;
    // the pirate lies hove to; the hunter comes for her (by the line, as a rover would)
    let mut ai = Ai::new(hunter, Role::Pirate);
    ai.target = Some(pirate);
    w.ais.push(ai);
    let reach = Ammo::Round.range();
    let (mut inside, mut ticks, mut fired) = (0, 0, 0);
    for t in 0..400 {
        w.step();
        w.ais.iter_mut().filter(|a| a.ship == hunter).for_each(|a| a.target = Some(pirate));
        let (a, b) = (w.ship(hunter).unwrap(), w.ship(pirate).unwrap());
        fired += a.reload.iter().filter(|&&r| r > 0).count();
        if t > 120 {
            ticks += 1;
            inside += (a.center().dist(b.center()) < reach) as u32;
        }
    }
    assert!(fired > 0, "she fires on her");
    assert!(inside * 3 < ticks, "she keeps out of the pirate's reach most of the time ({} of {} ticks inside)", inside, ticks);
}
