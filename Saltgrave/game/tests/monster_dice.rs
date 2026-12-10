//! Monsters roll only their own dice. The shared dice (`World::rng`: AI, combat, pirates,
//! markets) and the wild dice (`World::wild_rng`: ground cover, sea life) must come through a
//! monster's whole life untouched: waking, hunting, killing and dying. So whether a monster is
//! switched on, how often it comes, and what it rolls in a fight never shift anyone else's luck.
//!
//! Also checked here: the monster table's own promises (every monster has its own dice, and the
//! AI's answers to monsters have a declared, strict order).

use saltgrave::items::Item;
use saltgrave::monsters::{MonsterKind, MONSTERS};
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::terrain::IslandKind;
use saltgrave::world::{PlayerState, World};
use sg_engine::math::{angle_vec, v2, Dir8, Vec2};

/// The shared and the wild dice, as they stand.
fn dice(w: &World) -> (u64, u64) {
    (w.rng.state(), w.wild_rng.state())
}

/// Open deep water out in the Reaches, where the kraken lives.
fn open_sea(w: &World) -> Vec2 {
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).find(|&p| w.open_deep(p)).expect("open deep water")
}

/// Your ship out in the open deep, armed and manned, with a pirate band round her: everyone a
/// monster might go for, fight or be fought by.
fn at_sea(seed: u64) -> World {
    let mut w = World::new(seed);
    w.undock();
    let pid = w.player;
    let sea = open_sea(&w);
    {
        let s = w.ship_mut(pid).unwrap();
        s.kind = HullKind::Brigantine;
        s.hull_hp = s.spec().hull;
        s.crew = s.spec().crew;
        s.hold.add(Item::RoundShot, 200);
        s.hold.add(Item::Powder, 200);
        s.pos = tile_of(sea);
        s.prev_pos = s.pos;
    }
    let _ = w.debug_pirates_near_you();
    w
}

/// The captain ashore on a wooded isle, with firm ground round them (where the Cyclops wakes).
fn ashore(seed: u64) -> World {
    let mut w = World::new(seed);
    for (isl, i) in w.terrain.islands.iter().enumerate() {
        if i.kind != IslandKind::Isle {
            continue;
        }
        for k in 0..400 {
            let p = i.center + angle_vec(k as f32 * 0.37) * (i.radius * 0.15 + (k % 20) as f32 * i.radius * 0.02);
            if (0..16).all(|j| w.giant_ground(isl, p + angle_vec(j as f32 * 0.39) * 3.0)) && w.terrain.height_at(p) > 0.15 {
                w.pstate = PlayerState::Ashore(isl);
                w.land.walker_at = Some(p);
                return w;
            }
        }
    }
    panic!("no isle with open ground");
}

/// Set the world up so this monster comes on its own, as often as it can.
fn its_weather(w: &mut World, kind: MonsterKind) {
    let (on, rarity) = w.monsters.knobs_mut(kind);
    *on = true;
    *rarity = 40.0;
    let me = w.player_ship().map(|s| s.center()).unwrap_or_default();
    match kind {
        MonsterKind::Kraken => {
            // a howling storm right over her
            w.storm.pos = me;
            w.storm.r = 25.0;
            w.storm.vel = v2(0.0, 0.0);
            w.sea.storm = (me, 25.0);
            w.sea.set_weather(10.0, Dir8::W);
        }
        MonsterKind::Serpent => {
            w.skip_to_hour(23.5);
            w.storm.pos = v2(-500.0, -500.0);
            w.sea.storm = (w.storm.pos, w.storm.r);
            w.sea.set_weather(1.0, Dir8::W);
        }
        MonsterKind::GhostShip => w.skip_to_hour(2.0),
        MonsterKind::Cyclops | MonsterKind::Megalodon => {}
    }
}

/// Kill it outright, so its death (salvage, blood) runs on the next tick.
fn kill(w: &mut World, kind: MonsterKind) -> bool {
    match kind {
        MonsterKind::Kraken => w.kraken.as_mut().map(|k| k.hp = 0.0).is_some(),
        MonsterKind::Serpent => w.serpent.as_mut().map(|s| s.hp = 0.0).is_some(),
        MonsterKind::Megalodon => w.megs.beast.as_mut().map(|m| m.hp = 0.0).is_some(),
        MonsterKind::Cyclops => w.giants.cyclops.as_mut().map(|c| c.hp = 0.0).is_some(),
        // she can't be sunk: she fires her volleys and fades
        MonsterKind::GhostShip => false,
    }
}

/// Tick one monster on its own and fail on the first tick that touches the shared dice.
fn run_alone(w: &mut World, kind: MonsterKind, ticks: u32, what: &str) {
    let before = dice(w);
    for t in 0..ticks {
        w.tick += 1;
        w.monster_tick(kind);
        assert_eq!(dice(w), before, "the {:?} rolled the shared or the wild dice on tick {t} ({what})", kind);
    }
}

#[test]
fn no_monster_rolls_the_shared_or_the_wild_dice() {
    for d in &MONSTERS {
        let kind = d.kind;
        let mut w = if d.summon.ashore { ashore(7) } else { at_sea(7) };
        let pid = w.player;
        // waking: rolling for whether it comes, tick after tick, until it does
        its_weather(&mut w, kind);
        let woke = (0..60).any(|_| {
            run_alone(&mut w, kind, 50, "waking");
            (d.up)(&w)
        });
        assert!(woke, "the {kind:?} comes on its own in its own weather");
        // hunting: gripping, striking, throwing, plucking hands off the deck
        run_alone(&mut w, kind, 60, "hunting");
        // dying: its salvage, the blood in the water, what the blood calls up
        if kill(&mut w, kind) {
            run_alone(&mut w, kind, 80, "dying");
        }
        // called up (the debug panel), then banished: it goes back where it came from
        run_alone(&mut w, kind, 60, "after");
        let before = dice(&w);
        if !(d.up)(&w) {
            assert!((d.summon.call)(&mut w, pid), "the {kind:?} comes when called");
            assert_eq!(dice(&w), before, "calling the {kind:?} rolled the shared or the wild dice");
        }
        (d.summon.banish)(&mut w);
        run_alone(&mut w, kind, 60, "leaving");
        assert_eq!(dice(&w), before);
    }
}

/// A plain sail through a storm in the kraken's water: with the kraken switched off, or on but
/// never rising, everything else (the pirates, the guns, the markets) plays out the same.
#[test]
fn the_kraken_setting_changes_nobody_elses_luck() {
    let run = |kraken: bool| {
        let mut w = at_sea(11);
        its_weather(&mut w, MonsterKind::Kraken);
        // on, rolling every tick for every ship in the storm, but (almost) never coming
        w.monsters.kraken = kraken;
        w.monsters.kraken_rarity = 1e-9;
        for _ in 0..400 {
            w.intent.sail = 1;
            w.step();
            assert!(w.kraken.is_none(), "it isn't meant to rise in this run");
        }
        let ships: Vec<_> = w.ships.iter().map(|s| (s.id, s.pos, s.hull_hp.to_bits(), s.crew.to_bits())).collect();
        (w.rng.state(), w.wild_rng.state(), ships, w.events.len())
    };
    assert!(run(true) == run(false), "the kraken's rolls shifted the rest of the simulation");
}

#[test]
fn every_monster_has_dice_of_its_own() {
    let mut salts: Vec<u64> = MONSTERS.iter().map(|d| d.dice).collect();
    salts.sort();
    salts.dedup();
    assert_eq!(salts.len(), MONSTERS.len(), "two monsters share dice");
    let w = World::new(5);
    let states = [w.rng.state(), w.wild_rng.state(), w.kraken_rng.state(), w.serpent_rng.state()];
    for (i, a) in states.iter().enumerate() {
        for b in &states[i + 1..] {
            assert_ne!(a, b, "two dice start the same");
        }
    }
    // every kind has exactly one row
    for k in MonsterKind::ALL {
        assert_eq!(MONSTERS.iter().filter(|d| d.kind == k).count(), 1, "{k:?}");
    }
}

/// When more than one monster has a claim on a ship, the AI answers the one ranked highest.
/// The order is declared in the table; this pins it, so changing it is a decision, not an
/// accident of which line came last.
#[test]
fn the_ai_answers_monsters_in_a_declared_order() {
    let mut ranked: Vec<(u8, MonsterKind)> = MONSTERS.iter().filter_map(|d| d.ai.map(|a| (a.priority, d.kind))).collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0));
    let mut ps: Vec<u8> = ranked.iter().map(|r| r.0).collect();
    ps.dedup();
    assert_eq!(ps.len(), ranked.len(), "two monsters share a priority: which one wins would be an accident");
    let order: Vec<MonsterKind> = ranked.iter().map(|r| r.1).collect();
    assert_eq!(order, vec![MonsterKind::Megalodon, MonsterKind::Serpent, MonsterKind::Kraken]);
}

/// The kraken holding a pirate and the Megalodon hunting her at once: she answers the
/// Megalodon (it has the helm), but still fires into the arms round her as her guns load.
#[test]
fn a_ship_beset_by_two_monsters_answers_the_higher_one() {
    let mut w = at_sea(7);
    w.monsters.kraken = false;
    w.monsters.megalodon = false;
    let pirate = w.ships.iter().find(|s| s.faction == Faction::Pirate && s.band != 0 && !s.is_longboat()).map(|s| s.id).expect("a band's ship");
    assert!(w.force_kraken(pirate));
    for _ in 0..12 {
        w.step();
    }
    let held = w.kraken.as_ref().is_some_and(|k| k.target == pirate && k.active());
    assert!(held, "the kraken has her");
    // alone with the kraken she lies hove to in its arms
    assert!(w.ship(pirate).is_some_and(|s| s.sail == 0), "held fast, she lies to");
    // now the Megalodon comes for her too
    assert!(w.force_megalodon());
    let p = w.ship(pirate).unwrap().center();
    let m = w.megs.beast.as_mut().unwrap();
    m.pos = p + v2(6.0, 0.0);
    let mut ran = false;
    for _ in 0..40 {
        w.step();
        if w.megs.beast.as_ref().is_some_and(|m| m.target() == Some(pirate) && m.hunting()) && w.kraken.as_ref().is_some_and(|k| k.active()) {
            ran |= w.ship(pirate).is_some_and(|s| s.sail > 0);
        }
    }
    assert!(ran, "with the Megalodon after her too, she makes sail (its answer has the helm)");
}
