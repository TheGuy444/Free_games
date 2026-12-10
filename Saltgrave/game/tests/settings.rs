//! Settings: bounds, saving and loading, the deck camera's range, and the pause menu driving
//! them.

use saltgrave::render::camera::{deck_rig, DECK_FAR, DECK_NEAR};
use saltgrave::render::CamMode;
use saltgrave::settings::{Quality, Settings, WindowSize, DEFAULT_DECK_DIST, DEFAULT_FOV};
use saltgrave::Game;
use sg_engine::{App, Canvas, Input, Key};

#[test]
fn settings_round_trip_through_text() {
    let s = Settings {
        quality: Quality::Ultra,
        show_fps: true,
        view: CamMode::Overhead,
        deck_dist: 0.25,
        rain: false,
        lightning: false,
        storm_grade: 0.5,
        sun: false,
        night_grade: 0.5,
        atmosphere: 0.5,
        sway: 0.3,
        freak_weather: false,
        monsters: saltgrave::monsters::MonsterCfg {
            kraken: false,
            kraken_rarity: 4.0,
            serpent: false,
            serpent_rarity: 0.25,
            cyclops: false,
            cyclops_rarity: 4.0,
            ghost_ship: false,
            ghost_ship_rarity: 0.25,
            megalodon: false,
            megalodon_rarity: 4.0,
        },
        master_volume: 0.3,
        effects_volume: 0.7,
        ambience_volume: 0.0,
        brightness: 1.25,
        fps_cap: 144,
        window_size: WindowSize::S1920,
        borderless: true,
        mouse_sens: 1.75,
        invert_y: true,
        turn_speed: 0.5,
        key_hints: false,
        fov: 80.0,
        music_volume: 0.4,
        interface_volume: 0.2,
        mute_in_background: true,
        debug_menu: true,
    };
    assert_eq!(Settings::from_text(&s.to_text()), s);
}

#[test]
fn a_hand_edited_file_is_pulled_back_inside_the_bounds() {
    let s = Settings::from_text(
        "deck_dist = 7\nstorm_grade = -3\nkraken_rarity = 1000\nquality = potato\nnonsense line\nbrightness = 9\nfov = 5\nfps_cap = 75\nwindow_size = huge\nmouse_sens = NaN\nmusic_volume = 3\n",
    );
    assert_eq!(s.brightness, 1.5);
    assert_eq!(s.fov, 50.0);
    assert_eq!(s.fps_cap, 60, "a cap the menu doesn't offer goes back to 60");
    assert_eq!(s.window_size, WindowSize::S1280);
    assert_eq!(s.mouse_sens, 1.0);
    assert_eq!(s.music_volume, 1.0);
    assert_eq!(s.deck_dist, 1.0);
    assert_eq!(s.storm_grade, 0.0);
    assert_eq!(s.monsters.kraken_rarity, 40.0);
    assert_eq!(s.quality, Quality::High, "unknown values keep the default");
}

#[test]
fn the_deck_camera_runs_from_the_reference_view_out_past_the_old_one() {
    // the old fixed camera sat 0.95 behind the captain's head
    let old = 0.95;
    assert_eq!(deck_rig(0.0).0, DECK_NEAR.0);
    assert_eq!(deck_rig(1.0).0, DECK_FAR.0);
    assert!(DECK_NEAR.0 < old && old < DECK_FAR.0, "the old view is inside the range, a hair under the far bound");
    assert!(deck_rig(DEFAULT_DECK_DIST).0 < old, "the default sits a little closer than the old view");
    // and never outside it
    assert_eq!(deck_rig(-5.0).0, DECK_NEAR.0);
    assert_eq!(deck_rig(5.0).0, DECK_FAR.0);
    // monotonic: further out and higher up as it goes
    let mut last = deck_rig(0.0);
    for k in 1..=10 {
        let r = deck_rig(k as f32 / 10.0);
        assert!(r.0 > last.0 && r.1 >= last.1);
        last = r;
    }
}

#[test]
fn graphics_presets_are_whole_multiples_of_the_hud_grid() {
    for q in Quality::ALL {
        let (w, h) = q.size();
        assert_eq!(w % saltgrave::render::SCREEN_W, 0);
        assert_eq!(h % saltgrave::render::SCREEN_H, 0);
        assert_eq!(w / saltgrave::render::SCREEN_W, h / saltgrave::render::SCREEN_H);
    }
}

fn press(g: &mut Game, cv: &mut Canvas, inp: &mut Input, k: Key) {
    inp.set(k, true);
    g.frame(inp, 1.0 / 30.0, cv);
    inp.end_frame();
    inp.set(k, false);
    g.frame(inp, 1.0 / 30.0, cv);
    inp.end_frame();
}

/// A started game, out at sea, with the pause menu open on the settings' first tab.
fn at_settings() -> (Game, Canvas, Input) {
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut cv = Canvas::new(640, 360);
    let mut inp = Input::default();
    press(&mut g, &mut cv, &mut inp, Key::Enter); // start
    g.world.undock();
    // Esc, down to Settings, in
    press(&mut g, &mut cv, &mut inp, Key::Escape);
    press(&mut g, &mut cv, &mut inp, Key::Down);
    press(&mut g, &mut cv, &mut inp, Key::Enter);
    (g, cv, inp)
}

fn presses(g: &mut Game, cv: &mut Canvas, inp: &mut Input, k: Key, n: usize) {
    for _ in 0..n {
        press(g, cv, inp, k);
    }
}

#[test]
fn the_pause_menu_changes_settings_and_they_reach_the_game() {
    let (mut g, mut cv, mut inp) = at_settings();
    // Display: first row is Graphics, right takes it up to Ultra
    press(&mut g, &mut cv, &mut inp, Key::Right);
    assert_eq!(g.settings.quality, Quality::Ultra);
    assert_eq!(g.render_size(), (1920, 1080));
    // brightness, a step up
    press(&mut g, &mut cv, &mut inp, Key::Down);
    press(&mut g, &mut cv, &mut inp, Key::Right);
    assert!((g.settings.brightness - 1.05).abs() < 1e-4);
    // the frame-rate cap cycles the caps offered
    press(&mut g, &mut cv, &mut inp, Key::Down);
    press(&mut g, &mut cv, &mut inp, Key::Right);
    assert_eq!(g.settings.fps_cap, 120);
    // E: the Audio tab, the master volume first
    press(&mut g, &mut cv, &mut inp, Key::E);
    press(&mut g, &mut cv, &mut inp, Key::Left);
    assert!((g.settings.master_volume - 0.7).abs() < 1e-4);
    press(&mut g, &mut cv, &mut inp, Key::Down);
    presses(&mut g, &mut cv, &mut inp, Key::Left, 20);
    assert_eq!(g.settings.music_volume, 0.0, "a volume stops at Off");
    // the Controls tab: mouse speed, then invert
    press(&mut g, &mut cv, &mut inp, Key::E);
    press(&mut g, &mut cv, &mut inp, Key::Right);
    assert_eq!(g.settings.mouse_sens, 1.25);
    press(&mut g, &mut cv, &mut inp, Key::Down);
    press(&mut g, &mut cv, &mut inp, Key::Enter);
    assert!(g.settings.invert_y);
    // the Camera tab: the view, the deck distance, the field of view
    press(&mut g, &mut cv, &mut inp, Key::E);
    press(&mut g, &mut cv, &mut inp, Key::Right);
    assert_eq!(g.settings.view, CamMode::Follow);
    assert_eq!(g.renderer.mode, CamMode::Follow);
    press(&mut g, &mut cv, &mut inp, Key::Down);
    presses(&mut g, &mut cv, &mut inp, Key::Left, 15);
    assert_eq!(g.settings.deck_dist, 0.0);
    assert_eq!(g.renderer.settings.deck_dist, 0.0);
    press(&mut g, &mut cv, &mut inp, Key::Down);
    presses(&mut g, &mut cv, &mut inp, Key::Right, 3);
    assert_eq!(g.settings.fov, DEFAULT_FOV + 6.0);
    assert!(g.renderer.deck_fov() > saltgrave::render::camera::DECK_FOV);
    // the World tab: freak weather, then the kraken's switch reaches the world
    press(&mut g, &mut cv, &mut inp, Key::E);
    press(&mut g, &mut cv, &mut inp, Key::Right);
    assert!(!g.settings.freak_weather);
    press(&mut g, &mut cv, &mut inp, Key::Down);
    press(&mut g, &mut cv, &mut inp, Key::Right);
    assert!(!g.settings.monsters.kraken);
    assert!(!g.world.monsters.kraken);
    // and the serpent's (past the kraken's rarity)
    presses(&mut g, &mut cv, &mut inp, Key::Down, 2);
    press(&mut g, &mut cv, &mut inp, Key::Right);
    assert!(!g.settings.monsters.serpent);
    assert!(!g.world.monsters.serpent);
    // Q goes back a tab, and the tabs wrap round
    press(&mut g, &mut cv, &mut inp, Key::Q);
    assert_eq!(g.settings.view, CamMode::Follow, "changing tab changes nothing");
}

#[test]
fn reset_puts_one_tab_back_and_leaves_the_rest() {
    let (mut g, mut cv, mut inp) = at_settings();
    press(&mut g, &mut cv, &mut inp, Key::Right); // Ultra
    press(&mut g, &mut cv, &mut inp, Key::E); // Audio
    press(&mut g, &mut cv, &mut inp, Key::Left); // master down
    assert_ne!(g.settings.master_volume, Settings::default().master_volume);
    // up from the first row wraps to Back, then Reset just above it
    presses(&mut g, &mut cv, &mut inp, Key::Up, 2);
    press(&mut g, &mut cv, &mut inp, Key::Enter);
    assert_eq!(g.settings.master_volume, Settings::default().master_volume);
    assert_eq!(g.settings.quality, Quality::Ultra, "the Display tab keeps its change");
}

#[test]
fn the_mouse_picks_tabs_and_sets_sliders() {
    use sg_engine::MouseButton;
    let (mut g, mut cv, mut inp) = at_settings();
    let click = |g: &mut Game, cv: &mut Canvas, inp: &mut Input, x: f32, y: f32| {
        inp.set_pointer(Some((x / 640.0, y / 360.0)));
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
        inp.set_button(MouseButton::Left, true);
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
        inp.set_button(MouseButton::Left, false);
        g.frame(inp, 1.0 / 30.0, cv);
        inp.end_frame();
    };
    // the tabs run across the top of the panel (440 wide, centred, six tabs 70 wide): Audio
    // is the second
    click(&mut g, &mut cv, &mut inp, 100.0 + 8.0 + 70.0 + 30.0, 36.0);
    // its first row is the master volume (rows start at y 53, 11 apart, after the header)
    // the bar starts at 100+440-120 = 420 and is 76 wide: click its very start for Off
    click(&mut g, &mut cv, &mut inp, 420.0, 53.0 + 11.0 + 3.0);
    assert_eq!(g.settings.master_volume, 0.0);
    // and its end for full
    click(&mut g, &mut cv, &mut inp, 496.0, 53.0 + 11.0 + 3.0);
    assert_eq!(g.settings.master_volume, 1.0);
}

#[test]
fn brightness_lifts_the_picture() {
    let (mut g, mut cv, mut inp) = at_settings();
    press(&mut g, &mut cv, &mut inp, Key::Escape);
    press(&mut g, &mut cv, &mut inp, Key::Escape); // back to the sea
    g.frame(&inp, 1.0 / 30.0, &mut cv);
    let before = cv.px.clone();
    let mut s = g.settings.clone();
    s.brightness = 1.4;
    g.set_settings(s);
    g.frame(&inp, 0.0, &mut cv);
    let lift = |px: &[u32]| px.iter().map(|c| ((c >> 8) & 0xff) as u64).sum::<u64>();
    assert!(lift(&cv.px) > lift(&before) + before.len() as u64, "brighter is brighter");
}

#[test]
fn mute_in_background_only_when_asked() {
    let s = Settings { mute_in_background: true, master_volume: 0.6, ..Settings::default() };
    assert_eq!(s.heard(true).master_volume, 0.6);
    assert_eq!(s.heard(false).master_volume, 0.0);
    let s = Settings { mute_in_background: false, ..s };
    assert_eq!(s.heard(false).master_volume, 0.6);
}

#[test]
fn the_debug_tab_turns_the_debug_menu_on() {
    let (mut g, mut cv, mut inp) = at_settings();
    assert!(!g.settings.debug_menu);
    // Debug is the last tab: Q wraps back to it, and its switch is the first row
    press(&mut g, &mut cv, &mut inp, Key::Q);
    press(&mut g, &mut cv, &mut inp, Key::Enter);
    assert!(g.settings.debug_menu);
}
