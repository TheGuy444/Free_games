//! Saving and loading a game (`save`): a loaded game is the same game, and it plays on exactly
//! as the one that was saved would have.

use saltgrave::forage::Thing;
use saltgrave::items::{Inv, Item};
use saltgrave::save::{self, ClientState, LoadError, Out, Patch, Persist, WalkerAt};
use saltgrave::ship::{tile_of, Faction, HullKind};
use saltgrave::terrain::{IslandKind, Owner};
use saltgrave::world::{PlayerState, World};
use sg_engine::math::{v2, Dir8};

fn enc<T: Persist>(v: &T) -> Vec<u8> {
    let mut o = Out::new();
    v.put(&mut o);
    o.finish()
}

fn enc_patch<T: Patch>(v: &T) -> Vec<u8> {
    let mut o = Out::new();
    v.put_patch(&mut o);
    o.finish()
}

/// Which parts of two worlds differ (for a readable failure).
fn diff(a: &World, b: &World) -> Vec<&'static str> {
    let mut out = Vec::new();
    macro_rules! cmp {
        ($($f:ident),*) => {$(
            if enc(&a.$f) != enc(&b.$f) {
                out.push(stringify!($f));
            }
        )*};
    }
    macro_rules! cmp_patch {
        ($($f:ident),*) => {$(
            if enc_patch(&a.$f) != enc_patch(&b.$f) {
                out.push(stringify!($f));
            }
        )*};
    }
    cmp!(
        ships,
        ais,
        balls,
        gun_stats,
        boardings,
        wrecks,
        crates,
        tick,
        clock_shift,
        rng,
        wild_rng,
        kraken_rng,
        serpent_rng,
        weather_rng,
        raid_rng,
        fog,
        storm,
        open_wave,
        wave_timer
    );
    cmp!(kraken, krakens_slain, serpent, serpents_slain, giants, ghost, megs, blood, sealife, dolphin_lull, fishery, diver, reef);
    cmp!(captain, player, pstate, work, flare_wait, escort_wait, dock_ticks, spoil_msg_at, crew, voyage, boards, coves, workshops, projects);
    cmp!(bands, musters, swept, next_band, band_cd, spawn_cd, hauler_cd);
    cmp_patch!(terrain, sea, land, prizes, factions, estate, outpost, afterlife);
    out
}

/// Save, load, and check the loaded world saves the same bytes; then run both on side by side
/// and check they stay the same.
fn reload_and_race(w: &mut World, ticks: u32) -> World {
    let bytes = w.save_bytes();
    let mut l = World::load_bytes(&bytes).expect("the save loads");
    assert_eq!(diff(w, &l), Vec::<&str>::new(), "loaded world differs from the saved one");
    assert!(l.save_bytes() == bytes, "a loaded world saves the same bytes");
    for t in 0..ticks {
        w.step();
        l.step();
        // the whole save, so nothing new on the world can slip past; `diff` names the part
        if (t % 50 == 49 || t + 1 == ticks) && w.save_bytes() != l.save_bytes() {
            panic!("after {} ticks the loaded game went its own way in: {:?}", t + 1, diff(w, &l));
        }
    }
    l
}

#[test]
fn a_new_game_saves_and_loads() {
    let mut w = World::new(7);
    let l = reload_and_race(&mut w, 200);
    assert_eq!(l.tick, w.tick);
}

#[test]
fn a_long_game_plays_on_the_same_after_loading() {
    let mut w = World::new(11);
    // let the world run: bands muster, fleets sail, markets trade, weather turns
    for _ in 0..3000 {
        w.step();
    }
    reload_and_race(&mut w, 600);
}

#[test]
fn not_a_save_is_refused() {
    assert_eq!(World::load_bytes(b"hello").err(), Some(LoadError::NotASave));
    let mut bytes = World::new(7).save_bytes();
    bytes.truncate(bytes.len() / 2);
    assert!(matches!(World::load_bytes(&bytes), Err(LoadError::Corrupt(_))));
}

#[test]
fn a_newer_save_is_refused() {
    let mut bytes = World::new(7).save_bytes();
    bytes[save::MAGIC.len()] = (save::FORMAT + 1) as u8;
    assert!(matches!(World::load_bytes(&bytes), Err(LoadError::Newer { .. })));
}

fn put(w: &mut World, id: u32, pos: (i32, i32)) {
    let s = w.ship_mut(id).unwrap();
    s.pos = pos;
    s.prev_pos = pos;
    s.facing = Dir8::N;
    s.prev_facing = Dir8::N;
    s.move_acc = 0.0;
    s.sail = 0;
}

/// Plant your flag on the first charted, unclaimed Islet. Returns the island.
fn claim(w: &mut World) -> usize {
    w.undock();
    let (ii, dock) = w
        .terrain
        .islands
        .iter()
        .enumerate()
        .find(|&(k, i)| {
            // and not a pirate band's hold (theirs until the band is finished)
            i.kind == IslandKind::Islet && i.owner == Owner::Unclaimed && i.wave <= w.open_wave && !w.bands.iter().any(|b| b.settled && b.home == k)
        })
        .map(|(k, i)| (k, w.dock_tile(i.dock)))
        .unwrap();
    let pid = w.player;
    let spot = w.find_spot(dock, HullKind::Cutter, Dir8::N).unwrap();
    put(w, pid, spot);
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Pine, 15), (Item::Hemp, 10)]);
    w.intent.plant = true;
    w.step();
    assert_eq!(w.terrain.islands[ii].owner, Owner::Player);
    ii
}

/// A ship of yours lying derelict right alongside your own.
fn derelict_alongside(w: &mut World, kind: HullKind) -> u32 {
    let p = w.player_ship().unwrap().clone();
    for r in 2..40 {
        for (dx, dy) in [(r, 0), (-r, 0), (0, r), (0, -r), (r, r), (-r, r), (r, -r), (-r, -r)] {
            let at = (p.pos.0 + dx, p.pos.1 + dy);
            if w.find_spot(at, kind, p.facing) != Some(at) {
                continue;
            }
            let id = w.spawn_ship(kind, Faction::Player, "Spare", "nobody", at, p.facing);
            if World::adjacent(w.player_ship().unwrap(), w.ship(id).unwrap()) {
                let s = w.ship_mut(id).unwrap();
                s.derelict = true;
                s.crew = 3.0;
                return id;
            }
            w.ships.retain(|s| s.id != id);
        }
    }
    panic!("no room alongside");
}

/// Everything Jesse named: a contested cove, a ship lost to a band, your fleet, the island log,
/// your pack and hub storage, the time of day, a monster up. Save it all and get it all back.
#[test]
fn coves_lost_ships_fleets_and_the_rest_come_back() {
    let mut w = World::new(5);
    for _ in 0..1500 {
        w.step();
    }
    let ii = claim(&mut w);
    w.cove_mut(ii).unwrap().warehouse.add(Item::Iron, 17);
    let consort = derelict_alongside(&mut w, HullKind::Cutter);
    w.join_fleet().unwrap();
    w.log_island(ii);
    w.captain.pack.slots.extend([Thing::StoneAxe, Thing::Goods(Item::Rope), Thing::Hide]);
    w.captain.pack.quiver = 9;
    let home = w.captain.home;
    w.captain.storage[home].add(Item::Cannon, 3);
    w.captain.exp = 4321;
    w.skip_to_hour(22.0);
    // a band takes your ship (and you get away in the longboat), then you die
    let pid = w.player;
    w.ship_mut(pid).unwrap().hold = Inv::with(&[(Item::Rum, 20)]);
    let at = w.player_ship().unwrap().center();
    let band = (1..30).find_map(|k| w.debug_band_fleet(&[HullKind::Brigantine], at + v2(20.0 + 5.0 * k as f32, 0.0), Dir8::N)).expect("a band");
    let flag = w.band(band).unwrap().flagship();
    w.capture(flag, pid);
    w.walk_the_plank();
    assert!(w.afterlife.is_lost(pid));
    let contest = w.afterlife.contest(ii).expect("the cove is contested").clone();
    for _ in 0..20 {
        w.step();
    }

    let mut l = reload_and_race(&mut w, 0);
    assert_eq!(l.afterlife.contest(ii).map(|c| c.until), Some(contest.until), "the 30-minute contest keeps its clock");
    assert!(l.afterlife.is_lost(pid), "your lost ship is still out there to take back");
    assert_eq!(l.ship(pid).map(|s| (s.band, s.hold.get(Item::Rum))), Some((band, 20)), "with the band that took her, hold and all");
    assert!(l.band(band).unwrap().member(pid).is_some());
    assert_eq!(l.estate.fleet, w.estate.fleet);
    assert!(l.ship(consort).is_some());
    assert!(l.logged(ii), "the island log");
    assert_eq!(l.terrain.islands[ii].owner, Owner::Player);
    assert_eq!(l.cove_mut(ii).unwrap().warehouse.get(Item::Iron), 17);
    assert_eq!(l.captain.pack.slots, w.captain.pack.slots);
    assert_eq!(l.captain.storage[home].get(Item::Cannon), w.captain.storage[home].get(Item::Cannon));
    assert_eq!(l.captain.exp, 4321);
    assert_eq!(l.hour(), w.hour(), "the time of day");
    assert_eq!(l.pstate, w.pstate);
    // and it plays on the same: the contest runs out the same way in both
    for _ in 0..400 {
        w.step();
        l.step();
    }
    assert_eq!(diff(&w, &l), Vec::<&str>::new());
    assert!(w.save_bytes() == l.save_bytes());
}

#[test]
fn a_monster_mid_fight_comes_back_mid_fight() {
    let mut w = World::new(9);
    w.undock();
    w.skip_to_hour(23.0);
    let pid = w.player;
    // out into the open deep, where the kraken rises
    let from = w.player_ship().unwrap().center();
    let far = (0..600)
        .map(|k| from + sg_engine::math::angle_vec(k as f32 * 0.7) * (60.0 + k as f32))
        .find(|&p| w.open_deep(p) && w.fits_at(HullKind::Cutter, p, Dir8::N))
        .expect("open water");
    put(&mut w, pid, tile_of(far));
    assert!(w.raise_kraken(pid), "the kraken rises");
    for _ in 0..15 {
        w.step();
    }
    let l = reload_and_race(&mut w, 300);
    assert_eq!(l.krakens_slain, w.krakens_slain);
}

#[test]
fn where_you_stand_is_saved_with_the_game() {
    let w = World::new(7);
    let me =
        ClientState { walker: Some(WalkerAt { hub: 0, at_hub: true, island: 3, landing: None, open_sea: false, tile: (40, 41), facing: 1.5 }), deck: None };
    let bytes = save::encode(&w, Some(&me));
    let (_, back) = save::decode(&bytes).unwrap();
    assert_eq!(back, Some(me));
    let info = save::peek(&bytes).unwrap();
    assert_eq!(info.seed, 7);
    assert!(info.when.starts_with("Day 1, 09:00"), "{}", info.when);
    assert_eq!(info.place, "At sea");
    // a save without where you stand still loads
    assert_eq!(save::decode(&w.save_bytes()).unwrap().1, None);
    let _ = PlayerState::Sailing;
}

/// The format's promise: a struct field the save doesn't know yet takes its default, and one
/// the game has dropped is skipped.
#[test]
fn fields_are_matched_by_name() {
    #[derive(Debug, PartialEq)]
    struct Old {
        a: u32,
        gone: String,
        b: Vec<i32>,
    }
    #[derive(Debug, PartialEq)]
    struct New {
        b: Vec<i32>,
        a: u32,
        added: Option<f32>,
    }
    impl Persist for Old {
        fn put(&self, o: &mut Out) {
            o.begin_struct("T", &["a", "gone", "b"]);
            o.field(&self.a);
            o.field(&self.gone);
            o.field(&self.b);
        }
        fn get(_: &mut save::In) -> save::Res<Self> {
            unreachable!()
        }
    }
    impl Persist for New {
        fn put(&self, _: &mut Out) {
            unreachable!()
        }
        fn get(i: &mut save::In) -> save::Res<Self> {
            let f = i.begin_struct()?;
            Ok(New { b: f.req("T", "b")?, a: f.req("T", "a")?, added: f.req("T", "added")? })
        }
    }
    let mut o = Out::new();
    Old { a: 7, gone: "old news".into(), b: vec![-1, 2] }.put(&mut o);
    let bytes = o.finish();
    let (t, body) = save::Tables::read(&bytes).unwrap();
    let got = New::get(&mut t.reader(body)).unwrap();
    assert_eq!(got, New { b: vec![-1, 2], a: 7, added: None });
}

/// A position or vector field added after a save was made loads at zero, like any number: a
/// ship's `sub` (smooth sailing, after saves came in) once refused every older save.
#[test]
fn a_vector_field_newer_than_the_save_loads_at_zero() {
    use sg_engine::math::{Vec2, Vec3};
    struct Old {
        a: u32,
    }
    #[derive(Debug, PartialEq)]
    struct New {
        a: u32,
        sub: Vec2,
        lift: Vec3,
    }
    impl Persist for Old {
        fn put(&self, o: &mut Out) {
            o.begin_struct("T", &["a"]);
            o.field(&self.a);
        }
        fn get(_: &mut save::In) -> save::Res<Self> {
            unreachable!()
        }
    }
    impl Persist for New {
        fn put(&self, _: &mut Out) {
            unreachable!()
        }
        fn get(i: &mut save::In) -> save::Res<Self> {
            let f = i.begin_struct()?;
            Ok(New { a: f.req("T", "a")?, sub: f.req("T", "sub")?, lift: f.req("T", "lift")? })
        }
    }
    let mut o = Out::new();
    Old { a: 7 }.put(&mut o);
    let bytes = o.finish();
    let (t, body) = save::Tables::read(&bytes).unwrap();
    let got = New::get(&mut t.reader(body)).expect("an older save loads");
    assert_eq!(got, New { a: 7, sub: Vec2::default(), lift: Vec3::default() });
}

/// The game's own Save and Load: a fresh directory, a game saved standing on the pier, a few
/// minutes played, and loaded back to where you stood.
#[test]
fn the_game_saves_and_loads_where_you_stand() {
    let dir = std::env::temp_dir().join(format!("saltgrave_save_test_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = saltgrave::Game::new(7);
    g.save_dir = Some(dir.clone());
    g.start_playing();
    for _ in 0..30 {
        g.step_world();
    }
    let tile = g.walker.as_ref().expect("ashore at the hub").tile;
    let tick = g.world.tick;
    let bytes = g.world.save_bytes();
    g.save_game();
    assert!(dir.join(save::SAVE_FILE).exists());
    for _ in 0..40 {
        g.step_world();
    }
    g.world.captain.exp += 999;
    g.load_game();
    assert_eq!(g.world.tick, tick);
    let mut saved = World::load_bytes(&bytes).unwrap();
    // (where the walker stands is told to the animals afresh each tick)
    saved.land.walker_at = g.world.land.walker_at;
    assert_eq!(diff(&g.world, &saved), Vec::<&str>::new(), "the world is the one saved");
    assert_eq!(g.walker.as_ref().map(|w| w.tile), Some(tile), "standing where you saved");
    // loading autosaved the game you left, so it isn't lost
    let auto = World::load_from(&dir.join(save::AUTOSAVE_FILE)).unwrap();
    assert_eq!(auto.tick, tick + 40);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_megalodon_and_blood_in_the_water_come_back() {
    let mut w = World::new(9);
    w.undock();
    let pid = w.player;
    let from = w.player_ship().unwrap().center();
    let far = (0..600)
        .map(|k| from + sg_engine::math::angle_vec(k as f32 * 0.7) * (60.0 + k as f32))
        .find(|&p| w.open_deep(p) && w.fits_at(HullKind::Cutter, p, Dir8::N))
        .expect("open water");
    put(&mut w, pid, tile_of(far));
    w.spill_blood(far + v2(3.0, 0.0), 5.0);
    assert!(w.raise_megalodon_near(far, (12.0, 25.0)), "the Megalodon rises");
    for _ in 0..20 {
        w.step();
    }
    assert!(w.megs.beast.is_some() && !w.blood.slicks.is_empty());
    reload_and_race(&mut w, 300);
}

#[test]
fn a_boarding_fought_on_deck_comes_back_mid_fight() {
    let mut w = World::new(11);
    w.undock();
    let pid = w.player;
    let from = w.player_ship().unwrap().center();
    let far = (0..600)
        .map(|k| from + sg_engine::math::angle_vec(k as f32 * 0.7) * (60.0 + k as f32))
        .find(|&p| w.open_deep(p) && w.fits_at(HullKind::Brigantine, p, Dir8::N))
        .expect("open water");
    put(&mut w, pid, tile_of(far));
    let id = derelict_alongside(&mut w, HullKind::Sloop);
    {
        let s = w.ship_mut(id).unwrap();
        s.faction = Faction::Pirate;
        s.derelict = false;
        s.crew = 6.0;
    }
    w.start_boarding(id, pid);
    for _ in 0..5 {
        w.intent.strike = true;
        w.step();
    }
    assert!(w.deck_fight().is_some(), "still fighting when saved");
    reload_and_race(&mut w, 120);
}
