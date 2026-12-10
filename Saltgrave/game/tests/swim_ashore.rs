//! Going ashore under your own power: [L] lets the anchor go and puts you over the side, you
//! swim in and wade out onto the beach, and you swim back out and climb up her side to leave.
//! Nobody is ferried to the sand.

use saltgrave::ship::{tile_of, HullKind};
use saltgrave::terrain::IslandKind;
use saltgrave::voyage::Station;
use saltgrave::world::PlayerState;
use saltgrave::Game;
use sg_engine::math::{Dir8, Vec2};
use sg_engine::{App, Canvas, Input, Key};

fn frame(g: &mut Game, inp: &Input) {
    let mut cv = Canvas::new(640, 360);
    let mut s = g.settings.clone();
    s.quality = saltgrave::settings::Quality::Low;
    g.set_settings(s);
    g.frame(inp, 0.05, &mut cv);
}

fn idle(g: &mut Game) {
    frame(g, &Input::default());
}

fn press(g: &mut Game, k: Key) {
    let mut inp = Input::default();
    inp.set(k, true);
    frame(g, &inp);
    inp.end_frame();
    inp.set(k, false);
    frame(g, &inp);
}

/// A game at sea, the ship lying off an islet's beach with nobody else about.
fn off_a_beach() -> (Game, usize) {
    let mut g = Game::new(7);
    g.start_playing();
    idle(&mut g);
    let w = &mut g.world;
    w.undock();
    let pid = w.player;
    w.ships.retain(|s| s.id == pid);
    w.ais.clear();
    w.spawn_cd = u32::MAX;
    w.hauler_cd = u32::MAX;
    w.band_cd = u32::MAX;
    w.monsters.kraken = false;
    w.monsters.serpent = false;
    w.fishery.enabled = false;
    w.sealife.clear();
    let isl = w.terrain.islands.iter().position(|i| i.kind == IslandKind::Islet).unwrap();
    let c = w.terrain.islands[isl].center;
    let r = w.terrain.islands[isl].radius;
    let spot = (0..64)
        .flat_map(|k| (0..40).map(move |j| (k, j)))
        .map(|(k, j)| c + sg_engine::math::angle_vec(k as f32 / 64.0 * 6.283) * (r + 0.6 + j as f32 * 0.1))
        .find(|&p| w.fits_at(HullKind::Cutter, p, Dir8::N))
        .expect("an anchorage");
    let t = tile_of(spot);
    let s = w.ship_mut(pid).unwrap();
    s.pos = t;
    s.prev_pos = t;
    s.facing = Dir8::N;
    s.prev_facing = Dir8::N;
    s.sail = 0;
    s.way = 0.0;
    idle(&mut g);
    (g, isl)
}

/// Walk (or swim) the captain toward `to` until `done`, a frame at a time.
fn head_for(g: &mut Game, to: Vec2, frames: usize, done: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..frames {
        if done(g) {
            return true;
        }
        if !g.walking() {
            g.walk_to(to, false);
        }
        idle(g);
    }
    done(g)
}

#[test]
fn l_drops_anchor_and_puts_you_over_the_side_not_on_the_beach() {
    let (mut g, _) = off_a_beach();
    assert!(g.world.landing_spot().is_some(), "close enough to go ashore");
    press(&mut g, Key::L);
    let pid = g.world.player;
    assert_eq!(g.world.pstate, PlayerState::Sailing, "not whisked ashore");
    assert!(g.world.at_anchor(pid), "she rides to her anchor while you're gone");
    assert_eq!(g.world.voyage.station, Station::Overboard, "in the water");
    assert!(g.world.diver.swimming);
}

#[test]
fn swim_in_wade_out_then_swim_back_and_climb_aboard() {
    let (mut g, isl) = off_a_beach();
    let (_, beach) = g.world.landing_spot().unwrap();
    assert!(g.swim_for_shore());
    let ship_at = g.world.player_ship().unwrap().center();
    // swim for the sand: you're ashore when your feet find it
    let ashore = head_for(&mut g, beach, 600, |g| matches!(g.world.pstate, PlayerState::Ashore(_)));
    assert!(ashore, "waded out onto the beach");
    assert_eq!(g.world.pstate, PlayerState::Ashore(isl));
    assert!(!g.world.diver.swimming, "out of the water");
    let wk = g.walker.as_ref().unwrap();
    assert!(!wk.open_sea && !wk.at_hub && wk.island == isl, "on foot on the island");
    assert!(g.world.at_anchor(g.world.player), "she's still at anchor offshore");
    assert_eq!(g.world.player_ship().unwrap().center(), ship_at, "and hasn't moved");
    // nobody's drawn a boat up to row you back: you swim
    assert!(!g.walk_prompts().iter().any(|p| p.contains("Row back")), "{:?}", g.walk_prompts());
    // back into the sea and out to her side
    let by_her = head_for(&mut g, ship_at, 900, |g| g.world.diver.swimming && g.walk_prompts().iter().any(|p| p.contains("Climb back aboard")));
    assert!(by_her, "swam out to her side: {:?}", g.walk_prompts());
    press(&mut g, Key::E);
    assert_eq!(g.world.pstate, PlayerState::Sailing);
    assert_eq!(g.world.voyage.station, Station::Deck, "dripping on her deck");
    assert!(g.deck.is_some() && g.walker.is_none());
    assert!(!g.world.diver.swimming);
}

#[test]
fn you_cant_wade_out_onto_a_crown_hub_beach() {
    let g = Game::new(7);
    let w = &g.world;
    let hub = w.terrain.hubs[0];
    let c = w.terrain.islands[hub].center;
    assert!(saltgrave::walk::wade_out_island(w, c).is_none(), "ships dock at the Crown's piers");
}
