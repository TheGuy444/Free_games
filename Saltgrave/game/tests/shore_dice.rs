//! The shore rolls its own dice (`Land::rng`): the beasts roaming, and everything the captain
//! does to the land on foot (hunting, felling, mining, picking up). None of it touches the
//! shared dice (`World::rng`: the AI, combat, pirates, markets) or the sea life's
//! (`World::wild_rng`), so a new beast, a bigger herd or a day's hunting never changes anyone
//! else's luck. The same rule the monsters keep (`tests/monster_dice.rs`).

use saltgrave::forage::{Thing, SHORE_DICE};
use saltgrave::terrain::PropKind;
use saltgrave::world::World;

fn give(w: &mut World, t: Thing, n: usize) {
    for _ in 0..n {
        w.captain.pack.slots.push(t);
    }
}

/// (shared dice, sea life's dice)
fn others(w: &World) -> (u64, u64) {
    (w.rng.state(), w.wild_rng.state())
}

#[test]
fn the_beasts_roam_on_the_shores_own_dice() {
    let mut w = World::new(7);
    let before = others(&w);
    let shore = w.land.rng.state();
    // walk among them, so they bolt, turn and bite as well as graze
    let at = w.land.animals[0].pos;
    w.land.walker_at = Some(at);
    for now in 1..600 {
        w.land.tick(&w.terrain, now);
    }
    assert_eq!(others(&w), before, "roaming rolled the shared or the sea life's dice");
    assert_ne!(w.land.rng.state(), shore, "the beasts roll the shore's dice");
}

#[test]
fn hunting_felling_mining_and_foraging_roll_only_the_shores_dice() {
    let mut w = World::new(7);
    give(&mut w, Thing::Sword, 1);
    give(&mut w, Thing::Bolas, 3);
    give(&mut w, Thing::StoneAxe, 1);
    give(&mut w, Thing::StonePick, 1);
    give(&mut w, Thing::Wheelbarrow, 1);
    let before = others(&w);
    // hunt
    let i = w.land.animals.iter().position(|a| a.dead_until.is_none()).unwrap();
    let at = w.land.animals[i].pos;
    for _ in 0..30 {
        let _ = w.hunt(i, at);
    }
    // fell
    let tree = w.terrain.props.iter().position(|p| matches!(p.kind, PropKind::Pine | PropKind::Oak) && p.island.is_some()).expect("a tree");
    for _ in 0..30 {
        let _ = w.chop(tree);
    }
    // mine
    let rock = w.terrain.props.iter().position(|p| matches!(p.kind, PropKind::Rock) && p.island.is_some()).expect("a rock");
    for _ in 0..30 {
        let _ = w.mine(rock);
    }
    // pick up
    for f in 0..10.min(w.land.forage.len()) {
        let now = w.tick;
        w.land.pick_up(f, now);
    }
    assert_eq!(others(&w), before, "work ashore rolled the shared or the sea life's dice");
}

#[test]
fn a_days_hunting_changes_nobody_elses_luck() {
    // two worlds from one seed: in one the captain hunts between ticks, in the other not
    let mut a = World::new(11);
    let mut b = World::new(11);
    give(&mut a, Thing::Sword, 1);
    for _ in 0..200 {
        if let Some(i) = a.land.animals.iter().position(|x| x.dead_until.is_none()) {
            let at = a.land.animals[i].pos;
            let _ = a.hunt(i, at);
        }
        a.step();
        b.step();
    }
    assert_eq!(others(&a), others(&b), "hunting shifted the AI's, combat's or the sea life's dice");
}

#[test]
fn the_shores_dice_are_its_own() {
    use saltgrave::monsters::MONSTERS;
    assert!(MONSTERS.iter().all(|m| m.dice != SHORE_DICE), "a monster shares the shore's salt");
}
