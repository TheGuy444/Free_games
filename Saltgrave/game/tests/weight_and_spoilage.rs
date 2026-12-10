//! Weight and spoilage: goods weigh something, a ship hauls only so much, you carry only so
//! much on foot (logs need a wheelbarrow), food goes off unless it's salted, and salt comes only
//! from the Crown stores.

use saltgrave::crafting::{Make, Station, CRAFTS};
use saltgrave::crew::{self, MATES_FROM_DOCK};
use saltgrave::economy::{Poster, SALT_MERCHANT};
use saltgrave::forage::{Pack, Thing, BARROW_CARRY, CARRY};
use saltgrave::items::{Inv, Item, ALL_ITEMS, SALT_KEEPS};
use saltgrave::larder::SPOIL_EVERY;
use saltgrave::ship::{Faction, HullKind};
use saltgrave::world::{DockSite, World};

fn quiet(w: &mut World) {
    for s in w.ships.iter_mut() {
        if s.faction != Faction::Player {
            s.alive = false;
        }
    }
    w.ships.retain(|s| s.alive);
    w.band_cd = u32::MAX;
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
}

#[test]
fn timber_and_iron_weigh_more_than_cloth_and_food() {
    assert!(Item::Pine.weight() > Item::Hemp.weight());
    assert!(Item::Hardwood.weight() > Item::Pine.weight());
    assert!(Item::Iron.weight() > Item::Fish.weight());
    assert!(Item::Cannon.weight() >= 10);
    let inv = Inv::with(&[(Item::Pine, 10), (Item::Fish, 5)]);
    assert_eq!(inv.load(), 10 * Item::Pine.weight() + 5 * Item::Fish.weight());
}

#[test]
fn a_hold_hauls_only_so_much_weight_and_bigger_hulls_haul_more() {
    let mut w = World::new(7);
    let pid = w.player;
    let s = w.ship_mut(pid).unwrap();
    assert_eq!(s.kind, HullKind::Cutter);
    s.hold = Inv::new();
    let cap = s.spec().hold;
    let logs = s.stow(Item::Pine, 1000);
    assert_eq!(logs, cap / Item::Pine.weight(), "she takes as many logs as she can haul");
    assert!(s.hold.load() <= cap);
    // a full hold of timber leaves no room for the catch
    let room = s.hold_free();
    assert_eq!(s.stow(Item::Fish, 1000), room / Item::Fish.weight());
    assert_eq!(s.stow(Item::Fish, 1), 0, "full");
    // haul goes up the tiers
    let tiers = [HullKind::Cutter, HullKind::Sloop, HullKind::Brigantine, HullKind::Frigate, HullKind::Galleon];
    for k in tiers.windows(2) {
        assert!(k[1].spec().hold > k[0].spec().hold, "{} hauls more than {}", k[1].spec().name, k[0].spec().name);
    }
    assert!(HullKind::Lugger.spec().hold > HullKind::Sloop.spec().hold, "the lugger is a carrier");
}

#[test]
fn on_foot_you_carry_so_much_and_logs_need_a_wheelbarrow() {
    let mut p = Pack::default();
    // stones and branches up to the carry limit, not to the slot limit
    let mut n = 0;
    while p.add(Thing::Stone) {
        n += 1;
    }
    assert_eq!(n as u32, CARRY / Thing::Stone.weight());
    assert!(p.refuse(Thing::Stone).unwrap().contains("carry"));
    // a log can't be shouldered at all
    let mut p = Pack::default();
    assert!(!p.add(Thing::Goods(Item::Pine)));
    assert!(p.refuse(Thing::Goods(Item::Pine)).unwrap().contains("wheelbarrow"));
    // light ship's goods can
    assert!(p.add(Thing::Goods(Item::RoundShot)));
    // make a barrow by hand, and then you can move logs, and more weight in all
    let r = CRAFTS.iter().find(|r| r.at == Station::Hand && r.make == Make::Thing(Thing::Wheelbarrow, 1)).expect("a wheelbarrow recipe");
    assert!(r.cost.iter().all(|(t, _)| matches!(t, Thing::Branch | Thing::Stone | Thing::Grass)), "made from what lies about");
    assert!(p.add(Thing::Wheelbarrow));
    assert_eq!(p.capacity(), BARROW_CARRY);
    let mut logs = 0;
    while p.add(Thing::Goods(Item::Pine)) {
        logs += 1;
    }
    assert_eq!(p.load(), Item::RoundShot.weight() + logs * Item::Pine.weight());
    assert!(logs >= 10 && logs * Item::Pine.weight() <= BARROW_CARRY, "{} logs", logs);
    assert!(p.refuse(Thing::Goods(Item::Pine)).unwrap().contains("barrow"));
}

#[test]
fn fish_keeps_about_an_hour_rations_most_of_a_watch() {
    let mut inv = Inv::with(&[(Item::Fish, 100), (Item::Rations, 100)]);
    // a quarter of an hour: most of the catch is still good (it used to be half gone)
    for _ in 0..15 {
        inv.spoil(SPOIL_EVERY as u32);
    }
    let f = inv.get(Item::Fish);
    assert!((80..=92).contains(&f), "a quarter of an hour takes a little fish: {}", f);
    // an hour and ten minutes: about half
    for _ in 15..70 {
        inv.spoil(SPOIL_EVERY as u32);
    }
    let (f, r) = (inv.get(Item::Fish), inv.get(Item::Rations));
    assert!((40..=60).contains(&f), "about half the fish is gone in 70 minutes: {}", f);
    assert!(r >= 82, "rations keep: {}", r);
    // a small catch goes off steadily, not by the dice, and keeps a good while
    let mut few = Inv::with(&[(Item::Fish, 3)]);
    let mut lost_at = None;
    for m in 0..120 {
        few.spoil(SPOIL_EVERY as u32);
        if few.get(Item::Fish) < 3 && lost_at.is_none() {
            lost_at = Some(m);
        }
    }
    assert!(lost_at.is_some_and(|m| m > 20), "three fish keep twenty minutes and more: {:?}", lost_at);
    // other goods don't spoil
    let mut dry = Inv::with(&[(Item::Pine, 50), (Item::Hemp, 50)]);
    for _ in 0..120 {
        dry.spoil(SPOIL_EVERY as u32);
    }
    assert_eq!(dry, Inv::with(&[(Item::Pine, 50), (Item::Hemp, 50)]));
}

#[test]
fn salt_keeps_food_and_wears_away_doing_it() {
    let mut raw = Inv::with(&[(Item::Fish, 100)]);
    let mut salted = Inv::with(&[(Item::Fish, 100), (Item::Salt, 100 / SALT_KEEPS)]);
    // an hour
    for _ in 0..60 {
        raw.spoil(SPOIL_EVERY as u32);
        salted.spoil(SPOIL_EVERY as u32);
    }
    assert!(salted.get(Item::Fish) >= 90, "salted fish keeps: {}", salted.get(Item::Fish));
    assert!(salted.get(Item::Fish) > raw.get(Item::Fish) + 30, "{} vs {}", salted.get(Item::Fish), raw.get(Item::Fish));
    // half the salt for the fish: half of it is kept
    let mut half = Inv::with(&[(Item::Fish, 100), (Item::Salt, 100 / SALT_KEEPS / 2)]);
    for _ in 0..60 {
        half.spoil(SPOIL_EVERY as u32);
    }
    let hf = half.get(Item::Fish);
    assert!(hf > raw.get(Item::Fish) && hf < salted.get(Item::Fish), "part-salted in between: {}", hf);
    // two hours: a salted hold keeps most of its catch, an unsalted one loses most of it
    let mut voyage = Inv::with(&[(Item::Fish, 100), (Item::Salt, 100 / SALT_KEEPS)]);
    let mut bare = Inv::with(&[(Item::Fish, 100)]);
    for _ in 0..120 {
        voyage.spoil(SPOIL_EVERY as u32);
        bare.spoil(SPOIL_EVERY as u32);
    }
    assert!(voyage.get(Item::Fish) >= 75, "two hours salted: {}", voyage.get(Item::Fish));
    assert!(bare.get(Item::Fish) <= 35, "two hours unsalted: {}", bare.get(Item::Fish));
    // salt is used up curing: in about four hours it's gone and the fish goes off
    let mut long = Inv::with(&[(Item::Fish, 10), (Item::Salt, 1)]);
    for _ in 0..300 {
        long.spoil(SPOIL_EVERY as u32);
    }
    assert_eq!(long.get(Item::Salt), 0, "the salt wore away");
    // salt with no food to keep doesn't wear
    let mut idle = Inv::with(&[(Item::Salt, 5)]);
    for _ in 0..200 {
        idle.spoil(SPOIL_EVERY as u32);
    }
    assert_eq!(idle.get(Item::Salt), 5);
}

#[test]
fn food_spoils_in_the_hold_storage_and_pack_as_time_passes() {
    let mut w = World::new(7);
    quiet(&mut w);
    let pid = w.player;
    let hub = w.captain.home;
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Fish, 60)]);
    w.captain.storage[hub] = Inv::with(&[(Item::Fish, 60), (Item::Salt, 6)]);
    for _ in 0..8 {
        w.captain.pack.add(Thing::Meat);
    }
    w.events.clear();
    for _ in 0..(SPOIL_EVERY * 40) {
        w.step();
    }
    let hold = w.player_ship().unwrap().hold.get(Item::Fish);
    assert!(hold < 50, "unsalted fish in the hold spoils: {}", hold);
    assert!(w.captain.storage[hub].get(Item::Fish) > hold + 5, "salted fish in storage keeps better");
    assert!(w.captain.pack.count(Thing::Meat) < 8, "meat in the pack goes off");
    assert!(w.captain.pack.count(Thing::Meat) > 0);
}

#[test]
fn salt_is_sold_only_at_the_crown_stores() {
    let mut w = World::new(7);
    // nobody starts with it, and no island yields it
    assert!(w.captain.storage.iter().all(|s| s.get(Item::Salt) == 0));
    assert_eq!(w.player_ship().unwrap().hold.get(Item::Salt), 0);
    for isl in &w.terrain.atlas.islands {
        assert!(isl.deposits.iter().all(|d| d.item != Item::Salt), "{} yields salt", isl.name);
    }
    // every Crown store's board has the salt merchant, taking fish
    assert_eq!(w.boards.len(), 4);
    for b in &w.boards {
        let o = b.offers.iter().find(|o| o.is_salt_merchant() && o.want == Item::Fish).expect("salt for fish");
        assert_eq!(o.give, Item::Salt);
        // and other traders never offer salt
        assert!(b.offers.iter().filter(|o| o.give == Item::Salt).all(|o| o.is_salt_merchant()));
    }
    // buy him out with fish; he's back with more on the next board tick
    let h = w.captain.home;
    let id = w.boards[h].offers.iter().find(|o| o.is_salt_merchant() && o.want == Item::Fish).unwrap().id;
    w.captain.storage[h].add(Item::Fish, 1000);
    let now = w.tick;
    let r = w.boards[h].fill(id, 1000, &mut w.captain.storage[h], &mut w.rng, now).unwrap();
    assert_eq!(r.received_item, Item::Salt);
    assert!(w.captain.storage[h].get(Item::Salt) > 0);
    assert!(w.boards[h].offers.iter().all(|o| o.id != id), "sold out");
    let mut st = Inv::new();
    w.boards[h].tick(&mut w.rng, now + 1, &mut st);
    assert!(w.boards[h].offers.iter().any(|o| matches!(&o.poster, Poster::Npc(n) if n == SALT_MERCHANT) && o.want == Item::Fish));
    // the random traders never post salt over a long while
    for t in 0..5000 {
        w.boards[h].tick(&mut w.rng, now + 2 + t, &mut st);
    }
    assert!(w.boards[h].offers.iter().filter(|o| o.give == Item::Salt || o.want == Item::Salt).all(|o| o.is_salt_merchant()));
    assert!(ALL_ITEMS.contains(&Item::Salt));
}

#[test]
fn the_crew_eat_the_fish_before_it_spoils_and_keep_the_rations() {
    let mut w = World::new(7);
    w.crew.earned = true;
    let hub = w.captain.home;
    w.dock(DockSite::Hub(hub));
    w.undock();
    quiet(&mut w);
    assert_eq!(w.crew.mates.len(), MATES_FROM_DOCK);
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Fish, 4), (Item::Rations, 4)]);
    for m in &mut w.crew.mates {
        m.satiety = 30.0;
    }
    w.step();
    let hold = &w.player_ship().unwrap().hold;
    assert_eq!(hold.get(Item::Fish), 2, "fish first");
    assert_eq!(hold.get(Item::Rations), 4);
    assert_eq!(crew::FOODS[0].0, Item::Fish);
    // what rots is gone before they can eat it: two crews on the same catch, one salted
    let run = |salt: u32| {
        let mut w = World::new(7);
        w.crew.earned = true;
        let hub = w.captain.home;
        w.dock(DockSite::Hub(hub));
        w.undock();
        quiet(&mut w);
        let pid = w.player;
        w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Fish, 60), (Item::Salt, salt)]);
        for _ in 0..(SPOIL_EVERY * 60) {
            w.step();
        }
        assert!(w.crew.mates.iter().all(|m| !m.hungry()), "fed on fish");
        w.player_ship().unwrap().hold.get(Item::Fish)
    };
    let (raw, salted) = (run(0), run(6));
    assert!(salted > raw + 15, "salt saves the catch: {} vs {}", salted, raw);
}
