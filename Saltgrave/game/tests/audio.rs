//! Sound: the world's events and weather become mixer commands, placed by distance and
//! bearing, scaled by the volume settings, and the synth turns them into bounded audio.

use saltgrave::audio::{self, Listener, SoundDirector, BED_RAIN, BED_WIND};
use saltgrave::events::Event;
use saltgrave::settings::Settings;
use saltgrave::ship::tile_of;
use saltgrave::world::World;
use saltgrave::Game;
use sg_engine::audio::{Cmd, Mixer, Sound};
use sg_engine::math::{angle_vec, v2, Vec2};
use sg_engine::{App, Canvas, Input, Key};

fn plays(cmds: &[Cmd]) -> Vec<&Sound> {
    cmds.iter()
        .filter_map(|c| match c {
            Cmd::Play(s) => Some(s),
            _ => None,
        })
        .collect()
}

fn bed(cmds: &[Cmd], i: usize) -> f32 {
    cmds.iter()
        .filter_map(|c| match c {
            Cmd::Bed(j, t) if *j == i => Some(t.gain),
            _ => None,
        })
        .last()
        .expect("bed level sent")
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn at_origin() -> SoundDirector {
    let mut d = SoundDirector::new();
    d.listener = Listener { pos: v2(0.0, 0.0), right: v2(1.0, 0.0) };
    d
}

#[test]
fn the_ghost_ships_horn_is_heard_and_carries_but_fades_with_distance() {
    let mut d = at_origin();
    d.events(&[Event::Horn { pos: v2(20.0, 0.0) }]);
    let near = d.take();
    d.events(&[Event::Horn { pos: v2(200.0, 0.0) }]);
    let far = d.take();
    let (near, far) = (plays(&near)[0], plays(&far)[0]);
    assert!(near.gain > far.gain * 4.0, "{} vs {}", near.gain, far.gain);
    assert!(far.gain > 0.0, "still heard far off");
    assert!(far.muffle < near.muffle, "duller far off");
    assert!(far.echo >= near.echo, "more echo far off over the water");
    assert!(near.pan > 0.3, "off to the right is heard on the right");
}

#[test]
fn a_broadside_is_one_rolling_sound_not_one_per_gun() {
    let mut d = at_origin();
    let guns: Vec<Event> = (0..40).map(|i| Event::Muzzle { pos: v2(5.0, i as f32 * 0.2), dir: v2(1.0, 0.0) }).collect();
    d.events(&guns);
    let cmds = d.take();
    let p = plays(&cmds);
    assert!(p.len() >= 2 && p.len() <= 7, "{} sounds", p.len());
    assert!(p.iter().any(|s| s.delay > 0.0), "the guns go off raggedly, not all at once");
}

#[test]
fn volume_zero_is_silent_and_effects_and_ambience_are_separate() {
    let w = World::new(3);
    let mut d = at_origin();
    let mut s = Settings { effects_volume: 0.0, ..Settings::default() };
    d.set_volumes(&s);
    d.events(&[Event::Horn { pos: v2(1.0, 0.0) }]);
    d.frame(&w, d.listener, false, false);
    let cmds = d.take();
    assert!(plays(&cmds).is_empty(), "effects off");
    assert!(bed(&cmds, BED_WIND) > 0.0, "ambience still on");
    s.effects_volume = 1.0;
    s.master_volume = 0.0;
    d.set_volumes(&s);
    d.events(&[Event::Horn { pos: v2(1.0, 0.0) }]);
    d.frame(&w, d.listener, false, false);
    let cmds = d.take();
    assert!(plays(&cmds).is_empty());
    assert_eq!(bed(&cmds, BED_WIND), 0.0);
}

#[test]
fn a_storm_brings_wind_rain_and_thunder() {
    let mut w = World::new(5);
    let calm_at = w.player_ship().unwrap().center();
    w.clear_storm();
    let mut d = at_origin();
    let ears = Listener { pos: calm_at, right: v2(1.0, 0.0) };
    d.frame(&w, ears, false, false);
    let calm = d.take();
    assert_eq!(bed(&calm, BED_RAIN), 0.0, "no rain in fair weather");
    w.bring_storm_to(calm_at);
    let wind = w.sea.wind;
    w.sea.set_weather(10.0, wind);
    d.frame(&w, ears, false, false);
    let storm = d.take();
    assert!(bed(&storm, BED_RAIN) > 0.05);
    assert!(bed(&storm, BED_WIND) > bed(&calm, BED_WIND) * 2.0);
    // a flash, then thunder a moment after
    d.frame(&w, ears, true, false);
    let t = d.take();
    let thunder = plays(&t);
    assert_eq!(thunder.len(), 1);
    assert!(thunder[0].delay > 0.0, "thunder comes after the flash");
    // and only once per flash
    d.frame(&w, ears, true, false);
    assert!(plays(&d.take()).is_empty());
}

#[test]
fn the_kraken_rising_is_heard() {
    let mut w = World::new(11);
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let p: Vec2 = (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).find(|&p| w.open_deep(p)).expect("open deep water");
    let pid = w.player;
    let s = w.ship_mut(pid).unwrap();
    s.pos = tile_of(p);
    s.prev_pos = s.pos;
    let mut d = at_origin();
    let ears = Listener { pos: p, right: v2(1.0, 0.0) };
    d.frame(&w, ears, false, false);
    d.take();
    assert!(w.raise_kraken(pid));
    d.frame(&w, ears, false, false);
    let cmds = d.take();
    let p = plays(&cmds);
    assert_eq!(p.len(), 1);
    assert!(p[0].length() > 3.0, "a long heave up out of the deep");
}

#[test]
fn every_sound_renders_to_bounded_audio() {
    let mut rng = sg_engine::Rng::new(9);
    let sounds = vec![
        audio::cannon(&mut rng),
        audio::ghost_horn(),
        audio::kraken_rising(),
        audio::thunder(1.0),
        audio::bell(4),
        audio::roar(1.0),
        audio::screech(),
        audio::sinking(),
        audio::splash(&mut rng, 1.0),
        audio::timber(&mut rng, 1.0),
        audio::clash(&mut rng),
        audio::chime(),
    ];
    for s in sounds {
        let len = s.length();
        let mut m = Mixer::new(22050);
        m.apply(Cmd::Play(s));
        let mut buf = vec![0.0; 2 * 22050];
        let mut loud = 0.0f32;
        for _ in 0..((len + 1.0).ceil() as usize + 1) {
            m.render(&mut buf);
            assert!(buf.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
            loud = loud.max(rms(&buf));
        }
        assert!(loud > 0.005, "audible ({loud})");
        assert_eq!(m.voices(), 0, "and it ends");
    }
}

#[test]
fn a_headless_game_never_piles_up_sound() {
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut cv = Canvas::new(640, 360);
    let mut inp = Input::default();
    inp.set(Key::Enter, true);
    g.frame(&inp, 1.0 / 30.0, &mut cv);
    inp.end_frame();
    inp.set(Key::Enter, false);
    g.world.undock();
    for _ in 0..400 {
        g.frame(&inp, 1.0 / 30.0, &mut cv);
        inp.end_frame();
    }
    let cmds = g.take_sounds();
    assert!(cmds.len() <= 300, "{} queued", cmds.len());
    assert!(cmds.iter().filter(|c| matches!(c, Cmd::Bed(..))).count() <= sg_engine::audio::BEDS);
}

#[test]
fn volume_settings_round_trip_and_clamp() {
    let s = Settings::from_text("master_volume = 0.4\neffects_volume = 3\nambience_volume = -1\n");
    assert_eq!(s.master_volume, 0.4);
    assert_eq!(s.effects_volume, 1.0);
    assert_eq!(s.ambience_volume, 0.0);
    assert_eq!(Settings::from_text(&s.to_text()), s);
}

#[test]
fn the_megalodon_rising_is_heard() {
    let mut w = World::new(11);
    let a = &w.terrain.atlas;
    let r = a.spec.crown_r + (a.spec.wall_r - a.spec.crown_r) * 0.35;
    let c = w.terrain.center();
    let p: Vec2 = (0..720).map(|k| c + angle_vec(k as f32 / 720.0 * 6.283) * r).find(|&p| w.open_deep(p)).expect("open deep water");
    let mut d = at_origin();
    let ears = Listener { pos: p, right: v2(1.0, 0.0) };
    d.frame(&w, ears, false, false);
    d.take();
    assert!(w.raise_megalodon_at(p + v2(6.0, 0.0)));
    d.frame(&w, ears, false, false);
    let cmds = d.take();
    assert_eq!(plays(&cmds).len(), 1, "the fin breaking the surface");
    // and nothing more while it just swims
    d.frame(&w, ears, false, false);
    assert!(plays(&d.take()).is_empty());
}

fn renders_bounded_and_ends(s: Sound, what: &str) {
    let len = s.length();
    assert!(len > 0.01 && len < 30.0, "{what}: {len}s");
    let mut m = Mixer::new(22050);
    m.apply(Cmd::Play(s));
    let mut buf = vec![0.0; 2 * 22050];
    let mut loud = 0.0f32;
    for _ in 0..((len + 1.0).ceil() as usize + 1) {
        m.render(&mut buf);
        assert!(buf.iter().all(|v| v.is_finite() && v.abs() <= 1.0), "{what}: out of bounds");
        loud = loud.max(rms(&buf));
    }
    assert!(loud > 0.0005, "{what}: audible ({loud})");
    assert_eq!(m.voices(), 0, "{what}: and it ends");
}

#[test]
fn every_cue_creature_and_tune_renders_to_bounded_audio() {
    use saltgrave::audio::creatures::{self, Mood};
    use saltgrave::audio::music;
    use saltgrave::wildlife::BEASTS;
    let mut rng = sg_engine::Rng::new(4);
    for c in audio::Cue::all() {
        renders_bounded_and_ends(c.sound(&mut rng), &c.name());
    }
    for b in BEASTS.iter() {
        for m in Mood::ALL {
            renders_bounded_and_ends(creatures::call(b.beast, m, &mut rng), &format!("{} {:?}", b.name, m));
        }
        renders_bounded_and_ends(creatures::bite(b.beast, &mut rng), b.name);
    }
    for (n, s) in [
        ("whale blow", creatures::whale_blow()),
        ("whale song", creatures::whale_song(&mut rng)),
        ("dolphins", creatures::dolphin(&mut rng)),
        ("gull", creatures::gull(&mut rng)),
    ] {
        renders_bounded_and_ends(s, n);
    }
    for biome in [
        saltgrave::atlas::Biome::Temperate,
        saltgrave::atlas::Biome::Tropical,
        saltgrave::atlas::Biome::Boreal,
        saltgrave::atlas::Biome::Volcanic,
        saltgrave::atlas::Biome::Arid,
    ] {
        for night in [false, true] {
            renders_bounded_and_ends(creatures::land_chorus(biome, night, &mut rng), &format!("{biome:?} night {night}"));
        }
    }
    for m in music::Mood::ALL {
        renders_bounded_and_ends(music::phrase(m, &mut rng), &format!("music {m:?}"));
    }
}

#[test]
fn every_beast_sounds_different_from_the_others() {
    use saltgrave::audio::creatures::{call, Mood};
    use saltgrave::wildlife::BEASTS;
    let mut rng = sg_engine::Rng::new(1);
    let calls: Vec<Sound> = BEASTS.iter().map(|b| call(b.beast, Mood::Idle, &mut rng)).collect();
    for i in 0..calls.len() {
        for j in i + 1..calls.len() {
            let (a, b) = (&calls[i].layers[0], &calls[j].layers[0]);
            let same = a.wave == b.wave && (a.freq / b.freq - 1.0).abs() < 0.12 && calls[i].layers.len() == calls[j].layers.len();
            assert!(!same, "{} and {} sound alike", BEASTS[i].name, BEASTS[j].name);
        }
    }
}

#[test]
fn a_beast_cries_out_when_struck_and_when_it_falls() {
    use saltgrave::forage::Animal;
    use saltgrave::wildlife::Beast;
    let mut w = World::new(3);
    let mut d = at_origin();
    let ears = Listener { pos: v2(0.0, 0.0), right: v2(1.0, 0.0) };
    w.land.animals = vec![Animal::new(Beast::Bear, 0, v2(3.0, 0.0), 0.0)];
    d.frame(&w, ears, false, false);
    d.take();
    w.land.animals[0].hp -= 1;
    d.frame(&w, ears, false, false);
    let hurt = d.take();
    let hurt = plays(&hurt);
    assert_eq!(hurt.len(), 1, "a cry when struck");
    assert!(hurt[0].pan > 0.2, "off to the right");
    w.land.animals[0].hp = 0;
    w.land.animals[0].dead_until = Some(w.tick + 100);
    d.frame(&w, ears, false, false);
    assert_eq!(plays(&d.take()).len(), 1, "and when it falls");
    // a beast far off isn't heard
    w.land.animals.push(Animal::new(Beast::Wolf, 0, v2(300.0, 0.0), 0.0));
    d.frame(&w, ears, false, false);
    d.take();
    w.land.animals[1].hp -= 1;
    d.frame(&w, ears, false, false);
    assert!(plays(&d.take()).is_empty());
}

#[test]
fn music_and_the_interface_have_their_own_volumes() {
    use saltgrave::audio::{Bus, Cue};
    let w = World::new(3);
    let mut d = at_origin();
    d.title = true;
    let s = Settings { music_volume: 0.0, ..Settings::default() };
    d.set_volumes(&s);
    d.advance(1.0);
    d.frame(&w, d.listener, false, false);
    assert!(plays(&d.take()).is_empty(), "no music with music off");
    d.cue(Cue::UiMove, None);
    assert_eq!(plays(&d.take()).len(), 1, "but the menus still click");
    let s = Settings { interface_volume: 0.0, ..Settings::default() };
    d.set_volumes(&s);
    d.cue(Cue::UiMove, None);
    assert!(plays(&d.take()).is_empty(), "interface off");
    d.cue(Cue::Chop, None);
    assert_eq!(plays(&d.take()).len(), 1, "effects still on");
    assert!(d.volume(Bus::Music) > 0.0);
}

#[test]
fn the_title_plays_its_tune_once_the_clock_runs_and_not_before() {
    let w = World::new(3);
    let mut d = at_origin();
    d.title = true;
    d.frame(&w, d.listener, false, false);
    assert!(plays(&d.take()).is_empty(), "nothing timed before the clock starts");
    let mut heard = Vec::new();
    // four seconds of frames: the tune starts, and doesn't start again till it's done
    for _ in 0..120 {
        d.advance(1.0 / 30.0);
        d.frame(&w, d.listener, false, false);
        heard.extend(d.take());
    }
    let tune = plays(&heard);
    assert_eq!(tune.len(), 1);
    assert!(tune[0].length() > 8.0, "the whole tune");
}

#[test]
fn the_menus_click_in_a_real_game() {
    let mut g = Game::new(7);
    g.walk_demo = false;
    let mut cv = Canvas::new(640, 360);
    let mut inp = Input::default();
    inp.set(Key::Enter, true);
    g.frame(&inp, 1.0 / 30.0, &mut cv);
    inp.end_frame();
    inp.set(Key::Enter, false);
    g.world.undock();
    for _ in 0..5 {
        g.frame(&inp, 1.0 / 30.0, &mut cv);
        inp.end_frame();
    }
    g.take_sounds();
    inp.set(Key::Escape, true);
    g.frame(&inp, 1.0 / 30.0, &mut cv);
    inp.end_frame();
    inp.set(Key::Escape, false);
    let cmds = g.take_sounds();
    assert!(!plays(&cmds).is_empty(), "opening the pause menu is heard");
}
