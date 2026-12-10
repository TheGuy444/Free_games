//! The ghost ship: a galleon drawn see-through and pale, her canvas grey and torn-looking,
//! cold green lanterns at her stern and mastheads, mist curling round her waterline. Before
//! she shows, a pulse of green light on the dark water where her horns come from.
use crate::monsters::ghost_ship::{GhostShip, GHOST_ID};
use crate::render::models::{self, model};
use crate::render::r3::R3;
use crate::render::ShipPose;
use crate::sea::SeaFrame;
use crate::ship::{tile_of, Faction, HullKind, Ship};
use crate::world::World;
use sg_engine::math::{angle_vec, lerp_angle, v2, Dir8, Vec3};

const LANTERN: u32 = 0x8affc8;
const MIST: u32 = 0xc8f0e0;

pub fn draw_ghost_ship(r: &mut R3, g: &GhostShip, w: &World, sea: &SeaFrame, alpha: f32, time: f32) {
    let pos = g.prev + (g.pos - g.prev) * alpha;
    // the horn: a slow swell of green light low over the water where it sounds from
    let horn = g.horn();
    if horn > 0.0 {
        r.glow(Vec3::from2(pos, 0.6), 0.8 + horn * 0.6, LANTERN, 0.22 * horn);
        r.glow(Vec3::from2(pos, 0.2), 0.5, MIST, 0.12 * horn);
    }
    let shown = g.shown();
    if shown <= 0.0 {
        return;
    }
    let angle = lerp_angle(g.heading, g.heading, alpha);
    let mut s = Ship::new(GHOST_ID, HullKind::Galleon, Faction::Pirate, "", "", tile_of(pos), Dir8::from_vec(angle_vec(angle)));
    s.crew = 0.0;
    s.sail = 1;
    let pose = ShipPose { pos, angle };
    // see-through, and flickering a little, like something not quite there
    let flick = 0.88 + 0.12 * (time * 3.1).sin() * (time * 1.7 + 1.3).sin();
    let keep = r.alpha;
    r.alpha = ((0.55 * shown * flick).clamp(0.05, 1.0) * 256.0) as u32;
    models::draw_ship(r, &s, pose, w, sea, time, false);
    r.alpha = keep;

    // cold green lanterns, and mist round her waterline
    let f = models::Frame::of(&s, pose, sea);
    let m = model(HullKind::Galleon);
    let stern = f.p(-m.l * 0.5 + 0.08, 0.0, m.hd + 0.35);
    r.ball(stern, 0.06, LANTERN);
    r.glow(stern, 0.22, LANTERN, 0.4 * shown * flick);
    for &(u, h, _) in &m.masts {
        let top = f.p(u, 0.0, m.hd + h * 0.92);
        r.ball(top, 0.04, LANTERN);
        r.glow(top, 0.14, LANTERN, 0.35 * shown * flick);
    }
    for k in 0..10 {
        let a = k as f32 / 10.0 * std::f32::consts::TAU + time * 0.4;
        let q = pos + v2(a.cos() * m.l * 0.55, a.sin() * m.b * 0.9);
        r.glow(Vec3::from2(q, 0.05 + 0.04 * (time + k as f32).sin()), 0.3, MIST, 0.07 * shown);
    }
}
