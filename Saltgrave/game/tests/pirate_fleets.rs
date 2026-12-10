//! Pirate fleets in a fight: every ship of a band fights the kraken that grips one of them,
//! from her own berth, and the gripped ship fires both batteries; against the serpent the band
//! boxes in the ship it's hunting and holds fire for a killing volley; the band turns on
//! anyone who shoots at one of theirs; and a knocked-about ship goes home to refit.
//! `cargo run --release --example fleetlab` runs the full monster trials (1 to 5 ships).

use saltgrave::ai::Role;
use saltgrave::items::Item;
use saltgrave::monsters::serpent::Phase as SPhase;
use saltgrave::pirates::Stage;
use saltgrave::ship::{tile_of, HullKind, Side};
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
}

/// A band of `n` ships out at sea, the player far off. Returns (world, band, ships, where).
fn fleet_at_sea(seed: u64, kinds: &[HullKind]) -> (World, u32, Vec<u32>, Vec2) {
    let mut w = quiet_world(seed);
    let skip = (seed as usize * 37) % 40;
    let sea = open_sea(&w, skip);
    let far = open_sea(&w, (skip + 300) % 600);
    let pid = w.player;
    put(&mut w, pid, far);
    let band = w.debug_band_fleet(kinds, sea, Dir8((seed % 8) as u8)).expect("a fleet");
    let ids: Vec<u32> = w.band(band).unwrap().members.iter().map(|m| m.ship).collect();
    // the fights below are balanced against a band on stock guns and bare planking (`upgrades`)
    for &id in &ids {
        let s = w.ship_mut(id).unwrap();
        s.guns = 0;
        s.plate = 0;
    }
    for _ in 0..5 {
        w.step();
    }
    (w, band, ids, sea)
}

fn afloat(w: &World, id: u32) -> bool {
    w.ship(id).map(|s| s.alive && s.sinking.is_none()).unwrap_or(false)
}

fn storm(w: &mut World, at: Vec2) {
    w.storm.pos = at;
    w.storm.r = 40.0;
    w.storm.vel = v2(0.0, 0.0);
    w.sea.set_weather(9.5, Dir8::W);
}

/// A kraken on a fleet's flagship, fought out. Returns (slain, flagship lost, second sets beaten back).
fn kraken_fight(seed: u64, n: usize) -> (bool, bool, u32) {
    use saltgrave::kraken::{Hold, SECOND_TICKS};
    let (mut w, _, ids, sea) = fleet_at_sea(seed, &LINEUP[..n]);
    storm(&mut w, sea);
    assert!(w.raise_kraken(ids[0]));
    let (mut killed, mut beaten) = (false, 0);
    for _ in 0..400 {
        storm(&mut w, sea);
        let was = w.kraken.as_ref().map(|k| k.hold);
        w.step();
        killed |= w.kraken.as_ref().map(|k| k.dead()).unwrap_or(false);
        if let (Some(Hold::Reaching(_)), Some(Hold::One(t))) = (was, w.kraken.as_ref().map(|k| k.hold)) {
            beaten += (t == SECOND_TICKS) as u32;
        }
        if w.kraken.is_none() {
            break;
        }
    }
    (killed, !afloat(&w, ids[0]), beaten)
}

#[test]
fn a_big_fleet_kills_the_kraken_but_a_lone_ship_is_at_real_risk() {
    let mut lone_lost = 0;
    let mut big_killed = 0;
    // (sixty fights: ten was few enough that which seeds came up decided it, not the odds)
    for seed in 1000..1060 {
        lone_lost += kraken_fight(seed, 1).1 as u32;
        big_killed += kraken_fight(seed, 5).0 as u32;
    }
    assert!(lone_lost >= 6, "a lone Brigantine doesn't always come through ({lone_lost}/60 lost)");
    // about three times in four (70-75% over a couple of hundred fights): a fleet usually
    // wins, but not so surely the kraken is no threat to one
    assert!(big_killed >= 38, "five ships usually kill it ({big_killed}/60)");
    assert!(big_killed <= 48, "but not nearly always ({big_killed}/60)");
}

#[test]
fn escorts_beat_back_the_second_set_of_arms() {
    // a kraken too strong to kill quickly: the band has to keep driving its second set off
    let mut beaten = 0;
    for seed in 1000..1010 {
        let (mut w, _, ids, sea) = fleet_at_sea(seed, &LINEUP[..3]);
        storm(&mut w, sea);
        assert!(w.raise_kraken(ids[0]));
        w.kraken.as_mut().unwrap().hp = 3000.0;
        for _ in 0..200 {
            storm(&mut w, sea);
            let was = w.kraken.as_ref().map(|k| k.hold);
            w.step();
            if let (Some(saltgrave::kraken::Hold::Reaching(_)), Some(saltgrave::kraken::Hold::One(t))) = (was, w.kraken.as_ref().map(|k| k.hold)) {
                beaten += (t == saltgrave::kraken::SECOND_TICKS) as u32;
            }
            if w.kraken.as_ref().map(|k| !k.active()).unwrap_or(true) {
                break;
            }
        }
    }
    assert!(beaten >= 2, "the band's guns drove the second set back ({beaten})");
}

#[test]
fn the_serpent_runs_under_a_row_of_ships_and_bucks_up_under_each_keel() {
    let (mut w, _, ids, _) = fleet_at_sea(1000, &[HullKind::Brigantine, HullKind::Brigantine, HullKind::Brigantine]);
    calm_night(&mut w);
    assert!(w.raise_serpent(ids[0]));
    w.serpent.as_mut().unwrap().hp = 5000.0;
    // let the band take its stations off her beams
    for _ in 0..30 {
        w.sea.set_weather(1.5, Dir8::W);
        w.step();
        let sp = w.serpent.as_mut().unwrap();
        if matches!(sp.phase, SPhase::Stalking(_)) {
            sp.phase = SPhase::Stalking(20);
        }
    }
    let hull0: Vec<f32> = ids.iter().map(|&i| w.ship(i).unwrap().hull_hp).collect();
    assert!(w.serpent_run_now(), "off on a run");
    let row = w.serpent.as_ref().unwrap().run.clone();
    assert!(row.len() >= 2, "more than one keel in its row ({:?})", row);
    let mut bucked = 0;
    for _ in 0..60 {
        w.sea.set_weather(1.5, Dir8::W);
        w.step();
        bucked += (w.serpent.as_ref().map(|s| s.buck) == Some(saltgrave::monsters::serpent::BUCK_TICKS)) as u32;
        if !matches!(w.serpent.as_ref().map(|s| s.phase), Some(SPhase::Running(_))) {
            break;
        }
    }
    assert_eq!(bucked as usize, row.len(), "up under every keel in the row, one after another");
    for (j, &id) in ids.iter().enumerate() {
        if row.contains(&id) {
            let s = w.ship(id).unwrap();
            let lost = hull0[j] - s.hull_hp;
            // a strike over the rail does 6 + 7% of her hull; this is far worse
            assert!(lost > 6.0 + s.spec().hull * 0.15, "her bottom planks burst ({lost:.0})");
        }
    }
}

#[test]
fn the_gripped_ship_fires_both_batteries_into_the_arms() {
    let (mut w, _, ids, sea) = fleet_at_sea(1003, &[HullKind::Cutter]);
    storm(&mut w, sea);
    assert!(w.raise_kraken(ids[0]));
    let (mut port, mut star) = (false, false);
    for _ in 0..60 {
        storm(&mut w, sea);
        w.step();
        if let Some(s) = w.ship(ids[0]) {
            port |= s.reload[Side::Port.idx()] > 0;
            star |= s.reload[Side::Starboard.idx()] > 0;
        }
        if w.kraken.as_ref().map(|k| !k.active()).unwrap_or(true) {
            break;
        }
    }
    assert!(port && star, "both broadsides went into it");
}

#[test]
fn escorts_take_their_own_berths_round_the_kraken() {
    let (mut w, _, ids, sea) = fleet_at_sea(1005, &LINEUP[..4]);
    storm(&mut w, sea);
    // a tough one, so they have to form up round it
    assert!(w.raise_kraken(ids[0]));
    w.kraken.as_mut().unwrap().hp = 2000.0;
    for _ in 0..40 {
        storm(&mut w, sea);
        w.step();
        let s = w.ship_mut(ids[0]).unwrap();
        s.hull_hp = s.spec().hull; // keep her afloat
    }
    let body = w.kraken_body().unwrap();
    let at: Vec<Vec2> = ids[1..].iter().map(|&id| w.ship(id).unwrap().center()).collect();
    for p in &at {
        assert!(p.dist(body) < 8.5, "within gun range of it ({:.1})", p.dist(body));
    }
    for i in 0..at.len() {
        for j in i + 1..at.len() {
            assert!(at[i].dist(at[j]) > 1.0, "not fouling each other");
        }
    }
    for &id in &ids[1..] {
        assert!(w.ship(id).unwrap().hold.get(Item::Powder) < 5 * 30 + 20, "every escort has fired");
    }
}

fn calm_night(w: &mut World) {
    w.clear_storm();
    w.skip_to_hour(23.0);
    w.sea.set_weather(1.5, Dir8::W);
}

/// Run a serpent hunt on the flagship. Returns (slain, fired while it was under).
fn serpent_hunt(seed: u64, n: usize) -> (bool, bool, World, Vec<u32>) {
    let (mut w, _, ids, _) = fleet_at_sea(seed, &LINEUP[..n]);
    calm_night(&mut w);
    assert!(w.raise_serpent(ids[0]));
    let mut slain = false;
    let mut wasted = false;
    for _ in 0..600 {
        w.sea.set_weather(1.5, Dir8::W);
        let loaded: Vec<[u32; 2]> = ids.iter().filter_map(|&id| w.ship(id).map(|s| s.reload)).collect();
        w.step();
        let now: Vec<[u32; 2]> = ids.iter().filter_map(|&id| w.ship(id).map(|s| s.reload)).collect();
        // (the serpent moves before the captains decide, so this is the phase they fired in)
        let under = matches!(w.serpent.as_ref().map(|s| s.phase), Some(SPhase::Sounding(_)) | Some(SPhase::Surfacing(_)));
        if under && loaded.iter().zip(&now).any(|(a, b)| (a[0] == 0 && b[0] > 0) || (a[1] == 0 && b[1] > 0)) {
            wasted = true;
        }
        slain |= w.serpent.as_ref().map(|s| s.dead()).unwrap_or(false);
        if w.serpent.as_ref().map(|s| !s.active()).unwrap_or(true) {
            break;
        }
    }
    (slain, wasted, w, ids)
}

#[test]
fn a_big_fleet_boxes_the_serpent_in_and_kills_it() {
    let mut kills = 0;
    for seed in 1000..1004 {
        let (slain, wasted, w, ids) = serpent_hunt(seed, 5);
        assert!(!wasted, "nobody wastes a broadside while it's under");
        assert!(ids.iter().all(|&id| afloat(&w, id)));
        kills += slain as u32;
    }
    assert!(kills >= 3, "five ships kill it most nights ({kills} of 4)");
}

#[test]
fn a_lone_ship_can_only_drive_the_serpent_off() {
    let (slain, _, w, ids) = serpent_hunt(1000, 1);
    assert!(!slain);
    assert!(w.serpent.as_ref().map(|s| !s.active()).unwrap_or(true), "but it does drive it off");
    assert!(afloat(&w, ids[0]));
}

#[test]
fn the_band_turns_on_whoever_shoots_at_one_of_theirs() {
    let (mut w, band, ids, _) = fleet_at_sea(1001, &LINEUP[..3]);
    let pid = w.player;
    // you come up close astern of the last ship in the line and put a shot into her
    let last = *ids.last().unwrap();
    let c = w.ship(last).unwrap().center();
    let f = w.ship(last).unwrap().facing.vec();
    put(&mut w, pid, c - f * 6.0);
    let now = w.tick;
    {
        let s = w.ship_mut(last).unwrap();
        s.last_hit_by = Some(pid);
        s.last_hit_tick = now;
        s.hull_hp -= 5.0;
    }
    w.step();
    w.step();
    for &id in &ids {
        let t = w.ais.iter().find(|a| a.ship == id).and_then(|a| a.target);
        assert_eq!(t, Some(pid), "every ship of the band comes about for you");
    }
    assert!(w.band(band).is_some());
}

#[test]
fn a_knocked_about_ship_goes_home_to_refit_and_comes_back_out() {
    let (mut w, band, ids, _) = fleet_at_sea(1002, &[HullKind::Brigantine]);
    let id = ids[0];
    {
        let s = w.ship_mut(id).unwrap();
        s.hull_hp = s.spec().hull * 0.3;
        s.crew = 9.0;
        s.hold.take(Item::RoundShot, 1000);
    }
    let home = w.terrain.islands[w.band(band).unwrap().home].center;
    let mut seen = Vec::new();
    for _ in 0..20_000 {
        w.step();
        let st = w.band(band).unwrap().members[0].stage;
        if seen.last() != Some(&st) {
            seen.push(st);
        }
        if st == Stage::Patrol && seen.contains(&Stage::Repairing) {
            break;
        }
    }
    assert_eq!(seen, vec![Stage::Refitting, Stage::Repairing, Stage::Patrol], "home, refit, back out");
    let s = w.ship(id).unwrap();
    assert!(s.center().dist(home) < w.terrain.islands[w.band(band).unwrap().home].radius + 60.0, "she went home for it");
    assert!(s.hull_ratio() > 0.99 && s.crew >= s.spec().crew - 0.01);
    assert!(s.hold.get(Item::RoundShot) >= s.spec().guns * 6, "her magazine is full again");
}

#[test]
fn a_band_wiped_out_by_sinking_and_capture_loses_its_island_and_new_bands_keep_coming() {
    let (mut w, band, ids, sea) = fleet_at_sea(1005, &LINEUP);
    let home = w.band(band).unwrap().home;
    // a hull on their slip, to be swept away
    w.pirate_cfg.medium_build_ticks = u64::MAX / 4;
    w.pirate_cfg.large_build_ticks = u64::MAX / 4;
    let rival = w.debug_band_fleet(&[HullKind::Brigantine], sea + v2(0.0, 30.0), Dir8::N).expect("a rival");
    let taker = w.band(rival).unwrap().flagship();
    // four of the five go down...
    for &id in &ids[..4] {
        w.ship_mut(id).unwrap().sinking = Some(0);
    }
    w.step();
    assert_eq!(w.band(band).map(|b| b.members.len()), Some(1), "one ship left");
    assert_eq!(w.band(band).unwrap().home, home, "still their island");
    // ...and the last is taken by a rival band
    w.capture(taker, ids[4]);
    w.step();
    assert!(w.band(band).is_none(), "the band is finished");
    assert!(!w.bands.iter().any(|b| b.home == home), "and their island is no one's");
    assert_eq!(w.band(rival).unwrap().members.len(), 2, "the prize joins the rival's fleet");
    // new bands keep mustering at the Crown, and one can take the island that's free
    w.band_cd = 0;
    let before = w.bands.len();
    w.step();
    assert_eq!(w.bands.len(), before + 1, "a new band musters at a Crown hub");
    let newest = w.bands.last().unwrap();
    assert_eq!(newest.members.len(), 1);
    assert_eq!(w.ship(newest.flagship()).unwrap().kind, HullKind::Cutter);
}

#[test]
fn the_seas_fill_up_with_rival_bands_that_fight_capped_at_five_ships_each() {
    assert!((10..=20).contains(&saltgrave::pirates::PirateConfig::default().max_bands));
    let mut w = World::new(3);
    let mut most = 0;
    let mut biggest = 0;
    let mut fought = false;
    for _ in 0..saltgrave::pirates::secs(60 * 60) {
        w.step();
        most = most.max(w.bands.len());
        for b in &w.bands {
            biggest = biggest.max(b.members.len());
            for m in &b.members {
                let t = w.ais.iter().find(|a| a.ship == m.ship).and_then(|a| a.target).and_then(|t| w.ship(t));
                fought |= t.map(|t| t.band != 0 && t.band != b.id).unwrap_or(false);
            }
        }
    }
    assert!(most >= 10, "10 or more bands at sea at once ({most})");
    assert!(biggest <= 5, "no fleet past five ships");
    assert!(fought, "rival bands came to blows");
}
