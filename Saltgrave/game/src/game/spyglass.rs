//! Looking through the spyglass: the round view, the bearing, and what's in the middle of it
//! (the rules, and what the glass can make out, are in `crate::spyglass`).

use super::*;
use crate::render::hud::RED;
use crate::spyglass::SightKind;
use sg_engine::math::Dir8;

impl Game {
    /// The prompts along the bottom while the glass is up.
    pub(super) fn glass_prompts(&self) -> Vec<String> {
        let at_helm = self.world.pstate == PlayerState::Sailing && self.walker.is_none() && self.deck.is_none();
        let mut v = vec!["←→↑↓ / hold RMB: swing the glass · wheel or PgUp/PgDn: draw it out / in · I or Esc: lower it".to_string()];
        if at_helm {
            v.push("She holds her course while you look: A / D still steer".into());
        }
        v
    }

    /// The view through the glass: everything outside its round lens blacked out, a brass rim,
    /// a fine cross, and below it the bearing and what you're looking at.
    pub(super) fn draw_glass(&self, cv: &mut Canvas) {
        let Some(g) = self.renderer.glass else { return };
        let (w, h) = (cv.w, cv.h);
        let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
        let r = h as f32 * 0.47;
        // the lens: black outside, a soft dark edge just inside the brass
        for y in 0..h {
            for x in 0..w {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                if d > r + 2.0 {
                    cv.put(x, y, 0x050403);
                } else if d > r - 1.0 {
                    cv.put(x, y, if d > r + 0.8 { 0x6a4a1c } else { 0xc8a048 });
                } else if d > r - 14.0 {
                    cv.blend(x, y, 0x000000, ((d - (r - 14.0)) / 14.0).powi(2) * 0.7);
                }
            }
        }
        // the cross: fine lines with a gap in the middle
        let (ix, iy) = (cx as i32, cy as i32);
        let ink = 0x1a1410;
        for k in [-1, 1] {
            cv.line_a(ix + k * 8, iy, ix + k * 40, iy, ink, 150);
            cv.line_a(ix, iy + k * 8, ix, iy + k * 40, ink, 150);
        }
        // what's in the middle, ringed where it is
        let eye = self.renderer.view.eye.xy();
        let cone = crate::render::DECK_FOV / g.zoom.max(1.0) * 0.2;
        let seen = self.world.glass_sighting(eye, g.yaw, cone);
        let deg = (g.yaw.to_degrees().rem_euclid(360.0)).round() as i32 % 360;
        let compass = Dir8::from_vec(angle_vec(g.yaw)).name();
        let line1 = format!("x{:.1}   bearing {:03}° {}", g.zoom, deg, compass);
        // (at the top of the lens, clear of the prompts along the bottom)
        let by = (cy - r) as i32 + 22;
        cv.text_center(ix + 1, by + 1, &line1, 0x000000);
        cv.text_center(ix, by, &line1, GOLD);
        if let Some(s) = seen {
            let col = match s.kind {
                SightKind::Ship(f) => match f {
                    crate::ship::Faction::Pirate => RED,
                    crate::ship::Faction::Merchant => 0xf0f0e0,
                    crate::ship::Faction::Player => CYAN,
                    _ => GOLD,
                },
                SightKind::Monster => 0xff9a5a,
                SightKind::Land => 0xc8e0b0,
            };
            let km = s.dist * 0.01;
            let line2 = if km < 0.1 { format!("{} · close aboard", s.what) } else { format!("{} · {:.1} km", s.what, km) };
            cv.text_center(ix + 1, by + 13, &line2, 0x000000);
            cv.text_center(ix, by + 12, &line2, col);
            if s.kind != SightKind::Land {
                let cam = self.renderer.view_for(w);
                if cam.depth(sg_engine::math::Vec3::from2(s.at, 0.3)) > cam.near {
                    let p = cam.to_screen(s.at, 0.3);
                    let (px, py) = (p.x as i32, p.y as i32);
                    // corner brackets round it
                    for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                        let (x0, y0) = (px + sx * 14, py + sy * 10);
                        cv.line_a(x0, y0, x0 - sx * 5, y0, col, 200);
                        cv.line_a(x0, y0, x0, y0 - sy * 5, col, 200);
                    }
                }
            }
        }
    }
}
