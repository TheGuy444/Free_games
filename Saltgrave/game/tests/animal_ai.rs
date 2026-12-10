//! The animal AI ashore: each beast's temper. Fierce beasts come for you on sight, wary ones
//! run and only fight when hurt, snared or cornered, timid ones only ever run; packs fight
//! together, and the Cyclops-eye headdress cows them all. And most beasts hold their ground:
//! walk into their territory and they threaten you, then charge, and see you off it.

use saltgrave::forage::Thing;
use saltgrave::monsters::cyclops::YOU_HP;
use saltgrave::wildlife::{Beast, Temper, ALL_BEASTS, BITE_REACH, BRISTLE_TICKS, PACK_R, SEEN_OFF};
use saltgrave::world::World;
use sg_engine::math::{angle_vec, Vec2};

/// The first live beast of this kind.
fn find(w: &World, kind: Beast) -> usize {
    w.land.animals.iter().position(|a| a.kind == kind && a.dead_until.is_none()).unwrap_or_else(|| panic!("no {}", kind.name()))
}

/// Stand `d` off beast `i`, somewhere it can walk up to.
fn stand_by(w: &mut World, i: usize, d: f32) -> Vec2 {
    let a = &w.land.animals[i];
    let p = (0..16)
        .map(|k| a.pos + angle_vec(k as f32 / 16.0 * std::f32::consts::TAU) * d)
        .find(|&p| a.kind.habitable(w.terrain.height_at(p)))
        .expect("ground beside it");
    w.land.walker_at = Some(p);
    p
}

/// Ticks with you standing still at `at`; health lost.
fn wait(w: &mut World, at: Vec2, ticks: usize) -> f32 {
    let before = w.giants.you_hp;
    for _ in 0..ticks {
        w.land.walker_at = Some(at);
        w.step();
    }
    before - w.giants.you_hp
}

#[test]
fn every_beast_has_a_temper() {
    for b in ALL_BEASTS {
        let d = b.def();
        match d.temper {
            Temper::Fierce => assert!(d.sight > d.wary && d.bite > 0.0, "{} comes for you from further than it shies", d.name),
            Temper::Wary => assert!(d.bite > 0.0 && d.sight == 0.0, "{}", d.name),
            Temper::Timid => assert!(!b.fights(), "{}", d.name),
        }
    }
    assert_eq!(Beast::Turtle.temper(), Temper::Timid);
    for b in [Beast::Bear, Beast::Wolf, Beast::Jaguar, Beast::Crocodile, Beast::Hyena] {
        assert_eq!(b.temper(), Temper::Fierce, "{}", b.name());
    }
    for b in [Beast::Goat, Beast::Boar, Beast::Deer, Beast::Ox, Beast::Elk, Beast::Seal, Beast::Lizard, Beast::Crab] {
        assert_eq!(b.temper(), Temper::Wary, "{}", b.name());
    }
    assert!(Beast::Wolf.def().pack && Beast::Hyena.def().pack && !Beast::Bear.def().pack);
}

#[test]
fn the_new_beasts_are_worth_skinning() {
    assert!(Beast::Wolf.fur() >= 2 && Beast::Jaguar.fur() >= 2);
    assert!(Beast::Elk.meat() >= 6 && Beast::Elk.hide() >= 3);
    assert!(Beast::Hyena.hide() >= 1);
}

#[test]
fn a_bear_comes_for_you_on_sight() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Bear);
    let me = stand_by(&mut w, i, 1.0);
    let lost = wait(&mut w, me, 30);
    assert!(lost > 0.0, "the bear never touched you");
    assert!(w.land.animals[i].pos.dist(me) <= BITE_REACH + 0.01, "it closed in");
    assert!(w.events.iter().any(|e| matches!(e, saltgrave::events::Event::Msg(t, _) if t.contains("bear"))), "you were warned");
}

#[test]
fn prey_runs_and_only_fights_when_hurt() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Deer);
    let me = stand_by(&mut w, i, 0.6);
    let start = w.land.animals[i].pos.dist(me);
    let lost = wait(&mut w, me, 12);
    assert_eq!(lost, 0.0, "a deer leaves you be");
    assert!(w.land.animals[i].pos.dist(me) > start, "it ran");
    // hurt it, and it turns
    let i = find(&w, Beast::Deer);
    let me = stand_by(&mut w, i, 0.25);
    let now = w.tick;
    w.land.provoke(i, now);
    assert!(w.land.animals[i].fighting(now));
    let lost = wait(&mut w, me, 12);
    assert!(lost > 0.0, "the deer fought back");
}

#[test]
fn a_blow_turns_a_wild_ox() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Ox);
    let me = stand_by(&mut w, i, 0.25);
    w.captain.pack.slots.push(Thing::Sword);
    let mut turned = false;
    for _ in 0..20 {
        let h = w.hunt(i, me).expect("in reach");
        if h.hit {
            turned = w.land.animals[i].fighting(w.tick);
            break;
        }
    }
    assert!(turned, "a hit ox turns on you");
}

#[test]
fn a_turtle_never_turns() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Turtle);
    let me = stand_by(&mut w, i, 0.2);
    let now = w.tick;
    w.land.provoke(i, now);
    assert!(!w.land.animals[i].fighting(now));
    assert_eq!(wait(&mut w, me, 20), 0.0);
}

#[test]
fn wolves_fight_as_a_pack() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Wolf);
    // another wolf at its side
    let j = (i + 1..w.land.animals.len()).find(|&j| w.land.animals[j].kind == Beast::Wolf).expect("two wolves");
    let at = w.land.animals[i].pos + sg_engine::math::v2(PACK_R * 0.3, 0.0);
    w.land.animals[j].pos = at;
    w.land.animals[j].home = at;
    let me = stand_by(&mut w, i, 0.25);
    let now = w.tick;
    w.land.provoke(i, now);
    wait(&mut w, me, 1);
    assert!(w.land.animals[j].fighting(w.tick), "the rest of the pack joined in");
}

#[test]
fn walk_away_and_a_bear_lets_you_go() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Bear);
    let me = stand_by(&mut w, i, 1.0);
    wait(&mut w, me, 3);
    assert!(w.land.animals[i].fighting(w.tick));
    let far = me + sg_engine::math::v2(20.0, 0.0);
    wait(&mut w, far, 2);
    assert!(!w.land.animals[i].fighting(w.tick), "it gave up the chase");
    // and off the island, every beast settles
    w.land.walker_at = None;
    w.step();
    assert_eq!(w.land.fighting(w.tick).count(), 0);
}

#[test]
fn the_headdress_cows_even_a_bear() {
    let mut w = World::new(7);
    w.captain.pack.headdress = true;
    w.captain.pack.headdress_on = true;
    let i = find(&w, Beast::Bear);
    let me = stand_by(&mut w, i, 1.0);
    let lost = wait(&mut w, me, 20);
    assert_eq!(lost, 0.0);
    assert!(!w.land.animals[i].fighting(w.tick));
    assert!(w.land.animals[i].pos.dist(me) > 1.0, "it bolted");
}

#[test]
fn mauled_flat_you_come_to_and_the_beasts_settle() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Bear);
    let me = stand_by(&mut w, i, 0.25);
    w.giants.you_hp = 5.0;
    for _ in 0..30 {
        w.land.walker_at = Some(me);
        w.step();
        if w.giants.knockouts > 0 {
            break;
        }
    }
    assert_eq!(w.giants.knockouts, 1, "the bear knocked you out");
    assert!(w.giants.you_hp > 0.0 && w.giants.you_hp <= YOU_HP);
    assert!(!w.land.animals[i].fighting(w.tick));
}

// ------------------------------------------------------------------------------ territory

/// Whether this tick's messages told you to back off.
fn warned(w: &World) -> bool {
    w.events.iter().any(|e| matches!(e, saltgrave::events::Event::Msg(t, _) if t.contains("Back off")))
}

#[test]
fn every_guard_makes_sense() {
    for b in ALL_BEASTS {
        let d = b.def();
        let Some(g) = d.guard else {
            assert_ne!(d.temper, Temper::Fierce, "a fierce {} holds no ground", d.name);
            continue;
        };
        assert!(b.fights(), "{} guards ground it can't fight for", d.name);
        assert!(g.territory > 0.0 && g.warn >= g.charge && g.charge > BITE_REACH, "{}", d.name);
        assert!(g.warn == g.charge || !g.threat.is_empty(), "{} warns without a word", d.name);
        if d.temper == Temper::Fierce {
            assert!(g.charge >= d.sight, "{} charges on its ground from no nearer than on sight", d.name);
        }
    }
    // the true prey only ever runs
    for b in [Beast::Deer, Beast::Lizard, Beast::Turtle] {
        assert!(b.def().guard.is_none(), "{}", b.name());
    }
    // and the big grazers hold more ground than the small fry
    let t = |b: Beast| b.def().guard.unwrap().territory;
    assert!(t(Beast::Ox) > t(Beast::Goat) && t(Beast::Goat) > t(Beast::Crab));
    assert!(t(Beast::Wolf) > t(Beast::Bear));
}

#[test]
fn walk_up_on_an_ox_and_it_charges() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Ox);
    let me = stand_by(&mut w, i, 0.6);
    let lost = wait(&mut w, me, 12);
    assert!(lost > 0.0, "the ox let you walk right up to it");
    assert!(w.events.iter().any(|e| matches!(e, saltgrave::events::Event::Msg(t, _) if t.contains("wild ox"))), "you were told");
}

#[test]
fn an_ox_warns_you_first_and_settles_if_you_back_off() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Ox);
    let g = Beast::Ox.def().guard.unwrap();
    // inside its warning, outside its charge
    let me = stand_by(&mut w, i, (g.warn + g.charge) * 0.5);
    let from = w.land.animals[i].pos;
    wait(&mut w, me, 1);
    assert!(w.land.animals[i].bristling(), "it stands its ground");
    assert!(!w.land.animals[i].fighting(w.tick), "but doesn't charge yet");
    assert!(warned(&w), "and tells you to back off");
    assert!(w.land.animals[i].pos.dist(from) < 1e-4, "it holds still, not running");
    // back right off: it settles, and never touches you
    let away = from + (me - from) * (g.territory * 3.0 / me.dist(from));
    let lost = wait(&mut w, away, 10);
    assert_eq!(lost, 0.0);
    assert!(!w.land.animals[i].bristling() && !w.land.animals[i].fighting(w.tick));
}

#[test]
fn stand_about_on_its_ground_and_it_charges() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Ox);
    let g = Beast::Ox.def().guard.unwrap();
    let me = stand_by(&mut w, i, (g.warn + g.charge) * 0.5);
    wait(&mut w, me, BRISTLE_TICKS as usize);
    assert!(!w.land.animals[i].fighting(w.tick), "it gave you a fair warning");
    wait(&mut w, me, 1);
    assert!(w.land.animals[i].fighting(w.tick), "then charged");
    assert!(wait(&mut w, me, 10) > 0.0, "and gored you");
}

#[test]
fn an_ox_sees_you_off_its_ground_and_lets_you_go() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Ox);
    let g = Beast::Ox.def().guard.unwrap();
    let me = stand_by(&mut w, i, 0.5);
    wait(&mut w, me, 1);
    assert!(w.land.animals[i].fighting(w.tick));
    let home = w.land.animals[i].home;
    let off = home + (me - home) * (g.territory * (SEEN_OFF + 0.2) / me.dist(home).max(0.01));
    wait(&mut w, off, 1);
    assert!(!w.land.animals[i].fighting(w.tick), "off its ground, it let you go");
}

#[test]
fn away_from_its_ground_an_ox_still_runs() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Ox);
    let g = Beast::Ox.def().guard.unwrap();
    // its home is well off: here it's only passing through
    let home = w.land.animals[i].pos + sg_engine::math::v2(g.territory * 3.0, 0.0);
    w.land.animals[i].home = home;
    let me = stand_by(&mut w, i, 0.6);
    let start = w.land.animals[i].pos.dist(me);
    assert_eq!(wait(&mut w, me, 6), 0.0);
    assert!(w.land.animals[i].pos.dist(me) > start, "it ran");
}

#[test]
fn a_wolf_warns_you_off_its_den_from_beyond_its_sight() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Wolf);
    let d = Beast::Wolf.def();
    let g = d.guard.unwrap();
    // further than it would come for you on sight, but on its ground
    let me = stand_by(&mut w, i, (g.charge + g.warn) * 0.5);
    assert!(me.dist(w.land.animals[i].pos) > d.sight);
    wait(&mut w, me, 1);
    assert!(w.land.animals[i].bristling() && warned(&w), "it snarls at you");
    let lost = wait(&mut w, me, 20);
    assert!(lost > 0.0, "stay, and the wolves come for you");
}

#[test]
fn a_jaguar_gives_no_warning() {
    let mut w = World::new(7);
    let i = find(&w, Beast::Jaguar);
    let g = Beast::Jaguar.def().guard.unwrap();
    let me = stand_by(&mut w, i, g.charge * 0.9);
    wait(&mut w, me, 1);
    assert!(w.land.animals[i].fighting(w.tick), "it springs");
    assert!(!warned(&w));
}

#[test]
fn the_headdress_keeps_them_off_their_ground_too() {
    let mut w = World::new(7);
    w.captain.pack.headdress = true;
    w.captain.pack.headdress_on = true;
    let i = find(&w, Beast::Ox);
    let me = stand_by(&mut w, i, 0.6);
    assert_eq!(wait(&mut w, me, 12), 0.0);
    assert!(!w.land.animals[i].bristling());
}
