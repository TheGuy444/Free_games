//! State that has to be let go when you change where you are: what you were doing on foot
//! when you're taken off your feet, and ships changing hands in the hangar.

use saltgrave::items::Inv;
use saltgrave::ship::HullKind;
use saltgrave::world::{DockSite, PlayerState, StoredShip, World};
use saltgrave::Game;
use sg_engine::{App, Canvas, Input};

fn frame(g: &mut Game) {
    let mut cv = Canvas::new(640, 360);
    let mut s = g.settings.clone();
    s.quality = saltgrave::settings::Quality::Low;
    g.set_settings(s);
    g.frame(&Input::default(), 0.05, &mut cv);
}

#[test]
fn leaving_your_feet_stops_the_work_and_shuts_the_menus() {
    let mut g = Game::new(7);
    g.start_playing();
    frame(&mut g);
    assert!(g.walker.is_some(), "on foot at the hub");
    // at the forge with the craft menu up and something on the go...
    g.craft_open = true;
    g.crafting = Some((0, 200));
    // ...when the harbor master sends your ship back out
    g.world.pstate = PlayerState::Sailing;
    frame(&mut g);
    assert!(g.walker.is_none());
    assert!(!g.craft_open, "the craft menu doesn't stay open at sea");
    assert!(g.crafting.is_none(), "the making doesn't carry over to the next landing");
    // and stepping ashore again doesn't pop it back up
    let home = g.world.captain.home;
    g.world.dock(DockSite::Hub(home));
    frame(&mut g);
    assert!(g.walker.is_some());
    assert!(!g.craft_open && g.crafting.is_none());
}

#[test]
fn a_hangar_swap_trades_the_ships_both_ways() {
    let mut w = World::new(5);
    let home = w.captain.home;
    w.dock(DockSite::Hub(home));
    let before = w.player_ship().unwrap().kind;
    w.captain.hangar.push(StoredShip {
        hub: home,
        kind: HullKind::Sloop,
        name: "Spare".into(),
        hold: Inv::default(),
        hull_hp: HullKind::Sloop.spec().hull,
        sails_hp: 100.0,
        refits: Default::default(),
        guns: 0,
        plate: 0,
    });
    let n = w.captain.hangar.len();
    w.hangar_swap(n - 1).expect("swap");
    assert_eq!(w.player_ship().unwrap().kind, HullKind::Sloop);
    assert_eq!(w.captain.hangar.len(), n, "the old ship took her place in the hangar");
    assert_eq!(w.captain.hangar.last().unwrap().kind, before);
    let n = w.captain.hangar.len();
    w.hangar_swap(n - 1).expect("and back");
    assert_eq!(w.player_ship().unwrap().kind, before);
    assert!(w.captain.hangar.iter().any(|s| s.name == "Spare"));
}

#[test]
fn the_harbor_master_warns_before_sending_a_big_hull_out() {
    use saltgrave::world::{Event, BIG_HULL_DOCK_LIMIT, BIG_HULL_WARN_TICKS};
    let mut w = World::new(5);
    let home = w.captain.home;
    w.dock(DockSite::Hub(home));
    w.captain.hangar.push(StoredShip {
        hub: home,
        kind: HullKind::Frigate,
        name: "Big".into(),
        hold: Inv::default(),
        hull_hp: HullKind::Frigate.spec().hull,
        sails_hp: 100.0,
        refits: Default::default(),
        guns: 0,
        plate: 0,
    });
    let n = w.captain.hangar.len();
    w.hangar_swap(n - 1).expect("swap to the frigate");
    assert!(w.player_ship().unwrap().spec().deep);
    w.dock_ticks = 0;
    let mut warned_at = Vec::new();
    for _ in 0..=BIG_HULL_DOCK_LIMIT {
        w.events.clear();
        w.dock_tick();
        if w.events.iter().any(|e| matches!(e, Event::Msg(m, _) if m.contains("harbor master") && !m.contains("sends your big hull"))) {
            warned_at.push(BIG_HULL_DOCK_LIMIT - w.dock_ticks);
        }
        if !matches!(w.pstate, PlayerState::Docked(_)) {
            break;
        }
    }
    assert_eq!(warned_at, vec![BIG_HULL_WARN_TICKS, BIG_HULL_WARN_TICKS / 4], "a minute's warning, then a last call");
    assert_eq!(w.pstate, PlayerState::Sailing, "then out she goes");
}
