//! The Cyclops: it wakes among its boulders, throws them (a great one bursts into two halves,
//! a half smashes to nothing), tears up trees when the rocks run out, hits you hard, and can
//! be fought, starved of rocks with a good pick, and killed for its eye.

use saltgrave::forage::Thing;
use saltgrave::items::Item;
use saltgrave::monsters::cyclops::{Act, Held, Size, CYCLOPS_HP, LAIR_BOULDERS, PUMPS, YOU_HP};
use saltgrave::terrain::{IslandKind, PropKind};
use saltgrave::world::{Event, PlayerState, World};
use sg_engine::math::Vec2;

/// Put the captain ashore on a wooded Isle, standing in the open a little way from the trees.
fn ashore(seed: u64) -> (World, usize, Vec2) {
    let mut w = World::new(seed);
    w.monsters.cyclops = false;
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    for (isl, i) in w.terrain.islands.iter().enumerate() {
        if i.kind != IslandKind::Isle {
            continue;
        }
        let trees = w.terrain.props.iter().filter(|p| p.island == Some(isl) && matches!(p.kind, PropKind::Oak | PropKind::Pine | PropKind::Palm)).count();
        if trees < 12 {
            continue;
        }
        // a spot well up off the beach with firm ground all round
        let c = i.center;
        let r0 = i.radius;
        for k in 0..400 {
            let a = k as f32 * 0.37;
            let p = c + sg_engine::math::angle_vec(a) * (r0 * 0.15 + (k % 20) as f32 * r0 * 0.02);
            if (0..16).all(|j| w.giant_ground(isl, p + sg_engine::math::angle_vec(j as f32 * 0.39) * 3.0)) && w.terrain.height_at(p) > 0.15 {
                w.pstate = PlayerState::Ashore(isl);
                w.land.walker_at = Some(p);
                return (w, isl, p);
            }
        }
    }
    panic!("no wooded isle with open ground");
}

fn step(w: &mut World, n: usize) {
    for _ in 0..n {
        w.step();
    }
}

#[test]
fn it_wakes_among_great_boulders() {
    let (mut w, isl, me) = ashore(7);
    assert!(w.raise_cyclops());
    let c = w.giants.cyclops.as_ref().unwrap();
    assert_eq!(c.island, isl);
    assert!(matches!(c.act, Act::Waking(_)));
    assert!(c.pos.dist(me) > 1.5, "it wakes a way off, not on top of you");
    assert_eq!(w.giants.boulders.len(), LAIR_BOULDERS);
    assert!(w.giants.boulders.iter().all(|b| b.size == Size::Big && b.island == isl));
    assert!(!w.raise_cyclops(), "only one at a time");
}

#[test]
fn it_only_wakes_for_you_ashore() {
    let mut w = World::new(7);
    assert!(!w.raise_cyclops(), "not at a hub or at sea");
}

#[test]
fn a_great_boulder_bursts_in_two_and_a_half_smashes_to_nothing() {
    let (mut w, _, me) = ashore(7);
    assert!(w.raise_cyclops());
    // keep a stone's throw off it (never close enough to be stamped on), and watch it throw
    let dir = (me - w.giants.cyclops.as_ref().unwrap().pos).norm();
    let mut me = me;
    let mut seen_big = false;
    let mut seen_small = false;
    for _ in 0..600 {
        let cp = w.giants.cyclops.as_ref().unwrap().pos;
        let want = cp + dir * 2.4;
        if w.terrain.height_at(want) > 0.05 {
            me = want;
        }
        let before: Vec<_> = w.giants.missiles.iter().map(|m| (m.what, m.t + 1 >= m.dur)).collect();
        let bigs = w.giants.boulders.iter().filter(|b| b.size == Size::Big).count();
        let smalls = w.giants.boulders.iter().filter(|b| b.size == Size::Small).count();
        w.land.walker_at = Some(me);
        w.giants.you_hp = YOU_HP; // never knocked out in this test
        w.step();
        for (what, lands) in before {
            if !lands {
                continue;
            }
            let smalls_now = w.giants.boulders.iter().filter(|b| b.size == Size::Small).count();
            match what {
                Held::Rock(Size::Big) => {
                    assert!(smalls_now >= smalls + 1, "a great boulder bursts into halves ({} -> {})", smalls, smalls_now);
                    seen_big = true;
                }
                Held::Rock(Size::Small) => {
                    // the half it threw is gone for good (it may have picked up another meanwhile)
                    assert!(smalls_now <= smalls, "a half smashes to gravel ({} -> {})", smalls, smalls_now);
                    seen_small = true;
                }
                _ => {}
            }
        }
        let _ = bigs;
        if seen_big && seen_small {
            break;
        }
    }
    assert!(seen_big && seen_small, "it threw a great boulder and a half");
}

#[test]
fn with_the_rocks_gone_it_tears_up_a_tree_in_heaves_and_throws_it() {
    let (mut w, _, me) = ashore(7);
    assert!(w.raise_cyclops());
    w.giants.boulders.clear();
    let mut pumps_seen = 0;
    let mut torn = None;
    let mut thrown = false;
    for _ in 0..600 {
        w.land.walker_at = Some(me);
        w.giants.you_hp = YOU_HP;
        w.step();
        let c = w.giants.cyclops.as_ref().expect("still up");
        if let Act::Uproot { pump, prop, .. } = c.act {
            pumps_seen = pumps_seen.max(pump);
            assert!(!w.land.felled(prop), "the tree stands while it heaves");
        }
        if let Some(Held::Tree(p)) = c.held {
            torn = Some(p);
            assert!(w.land.felled(p) && w.giants.uprooted.contains(&p), "out of the ground, roots and all");
        }
        if w.giants.missiles.iter().any(|m| matches!(m.what, Held::Tree(_))) {
            thrown = true;
            break;
        }
    }
    assert_eq!(pumps_seen, PUMPS, "it heaves {} times", PUMPS);
    assert!(torn.is_some(), "it tore a tree up");
    assert!(thrown, "and threw it");
}

#[test]
fn standing_still_under_a_throw_hurts_and_enough_knocks_you_out() {
    let (mut w, _, me) = ashore(7);
    w.captain.pack.slots.push(Thing::Berries);
    assert!(w.raise_cyclops());
    let mut hit = false;
    let mut out = false;
    for _ in 0..800 {
        w.land.walker_at = Some(me);
        w.step();
        if w.giants.you_hp < YOU_HP {
            hit = true;
        }
        if w.events.iter().any(|e| matches!(e, Event::KnockedOut)) {
            out = true;
            break;
        }
        w.events.clear();
    }
    assert!(hit, "something it threw landed on you");
    assert!(out, "and enough of it knocks you senseless");
    assert_eq!(w.giants.knockouts, 1);
    assert!(!w.captain.pack.slots.contains(&Thing::Berries), "something slipped from your pack");
    w.step();
    assert!(matches!(w.giants.cyclops.as_ref().unwrap().act, Act::Leaving(_)), "it's done with you");
}

#[test]
fn running_from_the_throw_dodges_it() {
    let (mut w, _, me) = ashore(7);
    // dodging about, you'd stray onto some beast's ground: this is only about the boulders
    w.land.animals.clear();
    assert!(w.raise_cyclops());
    let mut p = me;
    let mut dodged = 0;
    for _ in 0..600 {
        // run off sideways the moment it lets fly
        if let Some(m) = w.giants.missiles.first() {
            if m.t == 0 {
                let d = (m.to - m.from).norm();
                let side = sg_engine::math::v2(-d.y, d.x);
                for k in 0..6 {
                    let q = p + side * 0.3;
                    let _ = k;
                    if w.terrain.height_at(q) > 0.05 {
                        p = q;
                    }
                    w.land.walker_at = Some(p);
                    w.step();
                }
                dodged += 1;
                if dodged >= 2 {
                    break;
                }
                continue;
            }
        }
        w.land.walker_at = Some(p);
        w.step();
    }
    assert!(dodged >= 2);
    assert_eq!(w.giants.you_hp, YOU_HP, "running clear, nothing landed on you");
}

#[test]
fn a_great_boulder_takes_an_iron_pick_and_a_half_a_stone_one() {
    let (mut w, isl, me) = ashore(7);
    let big = w.giants.lay(me, Size::Big, isl);
    let half = w.giants.lay(me + sg_engine::math::v2(0.6, 0.0), Size::Small, isl);
    w.captain.pack.slots.push(Thing::Wheelbarrow);
    w.captain.pack.slots.push(Thing::StonePick);
    assert!(w.mine_boulder(big).unwrap_err().contains("iron pick"));
    assert!(w.mine_boulder(half).is_ok());
    w.captain.pack.slots.push(Thing::IronPick);
    let mut swings = 0;
    while w.giants.boulder(big).is_some() {
        w.mine_boulder(big).unwrap();
        swings += 1;
        assert!(swings < 400);
    }
    assert!(w.captain.pack.count(Thing::Stone) + w.captain.pack.count(Thing::Goods(Item::IronOre)) >= 6, "a great boulder gives six pieces");
}

#[test]
fn strike_it_down_for_its_eye() {
    let (mut w, _, me) = ashore(7);
    assert!(w.raise_cyclops());
    step(&mut w, 10);
    w.captain.pack.slots.push(Thing::Sword);
    let mut blows = 0;
    loop {
        let c = w.giants.cyclops.as_ref().unwrap();
        if c.dead() {
            break;
        }
        // stand at its legs
        let at = c.pos + (me - c.pos).norm() * 0.3;
        w.land.walker_at = Some(at);
        w.giants.you_hp = YOU_HP;
        let _ = w.strike_cyclops(at);
        assert!(w.strike_cyclops(at).is_err(), "one blow a tick");
        w.step();
        blows += 1;
        assert!(blows < 600, "it goes down in the end");
    }
    assert!(blows as f32 >= CYCLOPS_HP / 2.0, "it takes a fair few blows ({})", blows);
    assert_eq!(w.giants.slain, 1);
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::CyclopsEye)), 1);
    step(&mut w, 30);
    assert!(w.giants.cyclops.is_none(), "the body is gone in a while");
}

#[test]
fn it_wakes_on_its_own_when_set_to() {
    let (mut w, _, me) = ashore(7);
    w.monsters.cyclops = true;
    w.monsters.cyclops_rarity = 40.0;
    for _ in 0..2000 {
        w.land.walker_at = Some(me);
        w.step();
        if w.giants.cyclops.is_some() {
            return;
        }
    }
    panic!("it never woke");
}

#[test]
fn its_eye_makes_a_headdress_that_sends_every_beast_running() {
    use saltgrave::crafting::{craft_index, CraftAt, Site, Station};
    use saltgrave::monsters::cyclops::DREAD_R;
    use saltgrave::skills::{xp_for_level, Skill};
    let (mut w, isl, me) = ashore(7);
    // a tannery of your own where you stand, and the makings
    w.workshops.sites.push(Site { station: Station::Tannery, island: isl, pos: me, crown: false });
    let at = CraftAt::at(isl, me, None);
    let k = craft_index("Cyclops-eye headdress").expect("a recipe");
    w.captain.exp = xp_for_level(10);
    w.captain.skills.xp[Skill::Tanning as usize] = xp_for_level(6);
    w.captain.pack.slots.push(Thing::Wheelbarrow);
    for t in [Thing::Leather, Thing::Leather, Thing::Hide, Thing::Grass, Thing::Grass, Thing::Grass, Thing::Grass] {
        w.captain.pack.slots.push(t);
    }
    assert!(w.make_craft(k, &at).unwrap_err().contains("cyclops eye"), "the eye is the one thing it can't be made without");
    w.captain.pack.slots.push(Thing::Goods(Item::CyclopsEye));
    w.make_craft(k, &at).expect("made");
    assert!(w.captain.pack.headdress && w.captain.pack.headdress_on, "it goes straight on your head");
    assert_eq!(w.captain.pack.count(Thing::Goods(Item::CyclopsEye)), 0);
    assert!(w.make_craft(k, &at).is_err(), "one is enough");

    // a beast that would graze right beside you bolts from it
    // stand on low meadow, where the grazers are
    let c = w.terrain.islands[isl].center;
    let me = (0..2000)
        .map(|k| c + sg_engine::math::angle_vec(k as f32 * 0.61) * (k as f32 * 0.01))
        .find(|&p| {
            let q = p + sg_engine::math::v2(DREAD_R * 0.6, 0.0);
            [p, q, q + sg_engine::math::v2(1.5, 0.0)].iter().all(|&x| (0.2..0.7).contains(&w.terrain.height_at(x)))
        })
        .expect("low meadow");
    let calm = me + sg_engine::math::v2(DREAD_R * 0.6, 0.0);
    let h = w.terrain.height_at(calm);
    let i = w.land.animals.iter().position(|a| a.kind.habitable(h) && a.kind.habitable(w.terrain.height_at(me))).expect("a beast that lives on this ground");
    w.land.animals[i].pos = calm;
    w.land.animals[i].home = calm;
    w.land.walker_at = Some(me);
    assert_eq!(w.dread_r(), DREAD_R);
    for _ in 0..12 {
        w.land.walker_at = Some(me);
        w.step();
    }
    assert!(w.land.animals[i].pos.dist(me) > DREAD_R * 0.6 + 0.3, "it ran off ({:.2})", w.land.animals[i].pos.dist(me));
    // take it off and they settle
    w.toggle_headdress().unwrap();
    assert_eq!(w.dread_r(), 0.0);
    w.toggle_headdress().unwrap();
    assert_eq!(w.dread_r(), DREAD_R);
    // nothing to put on if you haven't one
    let mut w2 = World::new(7);
    assert!(w2.toggle_headdress().is_err());
}
