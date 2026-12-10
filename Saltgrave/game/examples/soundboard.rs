//! Render every sound the game makes to WAV files, to hear them without playing:
//! `cargo run --release --example soundboard` writes them to `shots/sounds/`.
//! Also writes a few seconds of each ambience (fair, a gale, a storm with rain, a whirlpool, a
//! Crown harbour, under way), every cue the captain and the menus make (`cue_*`), every beast
//! in every mood (`beast_*`), the sea life and the islands' birds and insects, the ship and
//! monster moments the scene hears, and a phrase of music in each mood (`music_*`).

use saltgrave::audio;
use saltgrave::audio::{creatures, music, scene};
use saltgrave::wildlife::BEASTS;
use sg_engine::audio::{BedTarget, Cmd, Mixer, Sound};
use sg_engine::Rng;

const RATE: u32 = 44100;

fn wav(path: &str, samples: &[f32]) {
    let data: Vec<u8> = samples.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
    let mut out = Vec::with_capacity(44 + data.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&2u16.to_le_bytes()); // stereo
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    std::fs::write(path, out).expect("write wav");
    println!("wrote {path}");
}

fn render(cmds: Vec<Cmd>, secs: f32) -> Vec<f32> {
    let mut m = Mixer::new(RATE);
    for c in cmds {
        m.apply(c);
    }
    let mut all = Vec::new();
    let mut buf = vec![0.0; 2 * 1024];
    while all.len() < (secs * RATE as f32) as usize * 2 {
        m.render(&mut buf);
        all.extend_from_slice(&buf);
    }
    all
}

fn main() {
    let dir = "shots/sounds";
    std::fs::create_dir_all(dir).unwrap();
    let mut rng = Rng::new(3);
    // a broadside: guns down the side, ragged
    let mut broadside = Vec::new();
    for i in 0..6 {
        let mut s = audio::cannon(&mut rng);
        s.delay = i as f32 * rng.range_f(0.05, 0.16);
        s.pan = -0.6 + i as f32 * 0.24;
        s.gain = 0.75;
        broadside.push(Cmd::Play(s));
    }
    broadside.push(Cmd::Play(audio::rumble(0.5, 1.6)));
    let far_horn = {
        let mut s = audio::ghost_horn();
        s.gain = 0.4;
        s.muffle = 0.35;
        s.echo = 0.8;
        s.pan = -0.5;
        s
    };
    let one: Vec<(&str, Sound)> = vec![
        ("cannon", audio::cannon(&mut rng)),
        ("ghost_horn", audio::ghost_horn()),
        ("ghost_horn_far", far_horn),
        ("ghost_rise", audio::ghost_rise()),
        ("ghost_round_burst", audio::ghost_burst()),
        ("kraken_rising", audio::kraken_rising()),
        ("kraken_hurt", audio::groan(70.0, 0.5)),
        ("kraken_dies", audio::death_groan(55.0)),
        ("megalodon_fin", audio::meg_rising()),
        ("megalodon_charge", audio::meg_charge()),
        ("serpent_hiss", audio::hiss(1.0)),
        ("serpent_rears", audio::screech()),
        ("cyclops_wakes", audio::roar(1.0)),
        ("boulder_lands", audio::thud(1.2, false)),
        ("thunder_close", audio::thunder(1.0)),
        ("thunder_far", audio::thunder(0.3)),
        ("ships_bell_4", audio::bell(4)),
        ("shot_hits_timber", audio::timber(&mut rng, 1.0)),
        ("shot_in_the_sea", audio::splash(&mut rng, 1.0)),
        ("cutlasses", audio::clash(&mut rng)),
        ("ship_goes_down", audio::sinking()),
        ("rogue_wave_coming", audio::rumble(0.8, 4.0)),
        ("level_up", audio::chime()),
    ];
    wav(&format!("{dir}/broadside.wav"), &render(broadside, 4.0));
    for (name, s) in one {
        let len = s.length() + 1.2;
        wav(&format!("{dir}/{name}.wav"), &render(vec![Cmd::Play(s)], len));
    }
    let bed = |gain: f32, cutoff: f32, swell: f32, swell_hz: f32, gust: f32| BedTarget { gain, cutoff, swell, swell_hz, gust };
    let scenes: [(&str, Vec<(usize, BedTarget)>); 6] = [
        ("ambience_fair", vec![(audio::BED_WIND, bed(0.12, 500.0, 0.0, 0.1, 0.4)), (audio::BED_SURF, bed(0.15, 680.0, 0.75, 0.1, 0.1))]),
        ("ambience_gale", vec![(audio::BED_WIND, bed(0.26, 960.0, 0.0, 0.1, 0.85)), (audio::BED_SURF, bed(0.21, 840.0, 0.75, 0.12, 0.1))]),
        (
            "ambience_storm",
            vec![
                (audio::BED_WIND, bed(0.38, 1550.0, 0.0, 0.1, 1.0)),
                (audio::BED_SURF, bed(0.25, 900.0, 0.75, 0.13, 0.1)),
                (audio::BED_RAIN, bed(0.16, 5200.0, 0.0, 0.1, 0.25)),
                (audio::BED_ROAR, bed(0.08, 140.0, 0.4, 0.23, 0.4)),
            ],
        ),
        (
            "ambience_whirlpool",
            vec![
                (audio::BED_WIND, bed(0.12, 500.0, 0.0, 0.1, 0.4)),
                (audio::BED_SURF, bed(0.15, 680.0, 0.75, 0.1, 0.1)),
                (audio::BED_ROAR, bed(0.3, 260.0, 0.4, 0.23, 0.4)),
            ],
        ),
        ("ambience_harbour", vec![(audio::BED_SURF, bed(0.09, 560.0, 0.75, 0.1, 0.1)), (audio::BED_TOWN, bed(0.07, 650.0, 0.3, 0.13, 0.6))]),
        (
            "ambience_under_way",
            vec![
                (audio::BED_WIND, bed(0.15, 600.0, 0.0, 0.1, 0.5)),
                (audio::BED_SURF, bed(0.15, 680.0, 0.75, 0.1, 0.1)),
                (audio::BED_WAKE, bed(0.12, 1800.0, 0.35, 0.25, 0.3)),
            ],
        ),
    ];
    for (name, beds) in scenes {
        let mut cmds: Vec<Cmd> = beds.into_iter().map(|(i, t)| Cmd::Bed(i, t)).collect();
        if name == "ambience_storm" {
            let mut t = audio::thunder(0.9);
            t.delay = 3.0;
            cmds.push(Cmd::Play(t));
        }
        wav(&format!("{dir}/{name}.wav"), &render(cmds, 10.0));
    }
    // everything else, one file each
    let mut more: Vec<(String, Sound)> = Vec::new();
    for c in audio::Cue::all() {
        more.push((format!("cue_{}", c.name()), c.sound(&mut rng)));
    }
    for b in BEASTS.iter() {
        for m in creatures::Mood::ALL {
            more.push((format!("beast_{}_{:?}", b.name, m).to_lowercase(), creatures::call(b.beast, m, &mut rng)));
        }
        more.push((format!("beast_{}_bite", b.name), creatures::bite(b.beast, &mut rng)));
    }
    more.push(("sea_whale_blow".into(), creatures::whale_blow()));
    more.push(("sea_whale_song".into(), creatures::whale_song(&mut rng)));
    more.push(("sea_dolphins".into(), creatures::dolphin(&mut rng)));
    more.push(("sea_dolphin_leap".into(), creatures::dolphin_leap(&mut rng)));
    more.push(("gulls".into(), creatures::gull(&mut rng)));
    use saltgrave::atlas::Biome;
    for b in [Biome::Temperate, Biome::Tropical, Biome::Boreal, Biome::Volcanic, Biome::Arid] {
        for night in [false, true] {
            // a few in a row, as you'd hear them
            let mut cmds = Vec::new();
            for i in 0..4 {
                let mut s = creatures::land_chorus(b, night, &mut rng);
                s.delay = i as f32 * 2.5;
                cmds.push(Cmd::Play(s));
            }
            let name = format!("island_{:?}_{}", b, if night { "night" } else { "day" }).to_lowercase();
            wav(&format!("{dir}/{name}.wav"), &render(cmds, 11.0));
        }
    }
    more.extend([
        ("ship_sails_up".to_string(), scene::sails(true, &mut rng)),
        ("ship_sails_down".into(), scene::sails(false, &mut rng)),
        ("ship_anchor_down".into(), scene::anchor(true, &mut rng)),
        ("ship_anchor_up".into(), scene::anchor(false, &mut rng)),
        ("ship_guns_run_out".into(), scene::guns_run_out(&mut rng)),
        ("ship_shot_clank".into(), scene::shot_clank()),
        ("ship_runs_aground".into(), scene::grounding()),
        ("ship_canvas_rips".into(), scene::canvas_rip(&mut rng)),
        ("ship_mooring".into(), scene::mooring()),
        ("ship_creak".into(), scene::creak(&mut rng, 1.0)),
        ("crew_boarders_away".into(), scene::grapples(&mut rng)),
        ("crew_mutiny".into(), scene::crowd(1.0, &mut rng)),
        ("alarm_bell".into(), scene::alarm_bell()),
        ("death_knell".into(), scene::knell()),
        ("fishing_cast".into(), scene::cast_line()),
        ("fishing_bite".into(), scene::float_bobs()),
        ("fishing_reel_in".into(), scene::reel_in(&mut rng)),
        ("kraken_arm_slaps".into(), scene::tentacle_slap(&mut rng)),
        ("kraken_hull_groans".into(), scene::hull_groan()),
        ("cyclops_tears_roots".into(), scene::roots_tear(&mut rng)),
        ("cyclops_hurls".into(), scene::hurl()),
        ("ghost_wail".into(), scene::ghost_wail()),
        ("ghost_whispers".into(), scene::whispers(&mut rng)),
    ]);
    for m in music::Mood::ALL {
        more.push((format!("music_{:?}", m).to_lowercase(), music::phrase(m, &mut rng)));
    }
    for (name, s) in more {
        let len = s.length() + 1.2;
        wav(&format!("{dir}/{name}.wav"), &render(vec![Cmd::Play(s)], len));
    }
}
