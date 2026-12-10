//! The camera: where it sits for each view and how it follows you.
//!
//! - **Deck** (default): over the captain's shoulder at the wheel, riding every swell. How far
//!   back it sits is a setting between `DECK_NEAR` (close, like the reference art) and
//!   `DECK_FAR`; PageUp/PageDown nudge it.
//! - **Follow**: a chase camera astern.
//! - **Free**: OSRS-style, fixed to the world.
//! - **Overhead**: the original "god view" high above the ship and the world (kept for
//!   reading fights and debugging).
use super::*;

/// How the camera follows you.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CamMode {
    /// On your own deck, over the captain's shoulder at the helm (arrow keys look about).
    Deck,
    /// Behind the ship, turning with it (arrow keys swing it round and tilt it).
    Follow,
    /// Fixed to the world like OSRS; arrow keys rotate and tilt.
    Free,
    /// High above, for reading a fight or a coastline.
    Overhead,
}

impl CamMode {
    pub fn name(self) -> &'static str {
        match self {
            CamMode::Deck => "deck camera",
            CamMode::Follow => "follow camera",
            CamMode::Free => "free camera",
            CamMode::Overhead => "overhead camera",
        }
    }
}

/// Hold-the-right-mouse-button free look: where the view was when you started looking about,
/// so a tap of the button can swing it back there (the ship and your helm stay as they were
/// throughout).
///
/// Let go and the view **stays** where you left it. A quick tap of the button (no drag) eases
/// it back home; the arrow keys make wherever it is the new home.
#[derive(Clone, Copy, Debug)]
pub struct FreeLook {
    /// The view's yaw and tilt to come back to, in whatever terms this view keeps them
    /// (see `Renderer::look_params`).
    home: (f32, f32),
    pub state: LookState,
    /// The view this was started in; changing views drops it.
    mode: CamMode,
    on_foot: bool,
}

/// Where a free look is at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LookState {
    /// The button's held: the mouse swings the view. `since` is when it went down, `swung`
    /// how far it has swung the view since (radians), to tell a tap from a drag.
    Held { since: f32, swung: f32 },
    /// Let go after a drag: the view holds where it was left.
    Parked,
    /// Tapped: easing back home.
    Returning,
}

/// How quickly the view eases back home after a tap (1/s): about 0.6 s, unhurried.
const LOOK_RETURN: f32 = 4.5;
/// A press shorter than this (s) that barely swings the view is a tap: come back home.
const TAP_SECS: f32 = 0.3;
const TAP_SWING: f32 = 0.03;
/// The most one frame's mouse travel may swing the view (radians), so a pointer that jumps
/// (leaving and re-entering the window, a stutter) can't throw it round.
const LOOK_STEP_MAX: f32 = 0.35;

/// The view through the spyglass: from your own eye, held steady by hand (the yaw and tilt are
/// the world's, so the swell lifts and drops your eye but doesn't swing the glass about).
#[derive(Clone, Copy, Debug)]
pub struct Glass {
    /// Where it points (radians, 0 = north, clockwise) and how far above the horizon.
    pub yaw: f32,
    pub tilt: f32,
    /// How strongly it magnifies now, and where it's being drawn out to.
    pub zoom: f32,
    pub zoom_target: f32,
}

/// The widest the glass sees (radians top to bottom) at 1x: the deck lens. It magnifies from
/// there.
const GLASS_BASE_FOV: f32 = DECK_FOV;

pub const DEFAULT_PITCH: f32 = 0.32;
pub const DECK_PITCH: f32 = 0.2;
/// A wider lens on deck, so the ship around you is in the picture.
pub const DECK_FOV: f32 = 1.12;
/// The deck camera's bounds, as (distance behind the captain's head, height above it, extra
/// tilt). `DECK_NEAR` is the reference art: right behind his hat, looking just down over it, so
/// the eye stays well above the booms (`models::BOOM_Z`) and they never slice along the horizon.
/// `DECK_FAR` is a touch further out than the old fixed camera (which sat at about 0.8 of the way).
pub const DECK_NEAR: (f32, f32, f32) = (0.5, 0.15, 0.0);
pub const DECK_FAR: (f32, f32, f32) = (1.12, 0.26, 0.01);

/// Where the deck camera sits for a setting `t` (0 = near .. 1 = far).
pub fn deck_rig(t: f32) -> (f32, f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let l = |a: f32, b: f32| a + (b - a) * t;
    (l(DECK_NEAR.0, DECK_FAR.0), l(DECK_NEAR.1, DECK_FAR.1), l(DECK_NEAR.2, DECK_FAR.2))
}
/// The most the view rolls with the deck (radians): past this it's more sickening than salty.
pub const RIDE_MAX_ROLL: f32 = 0.16;

/// How a view standing on a deck tilted by `(roll, pitch)` (+ starboard down, + bow up) and
/// looking `look` radians clockwise of her bow tilts with her, scaled by `sway` (0..1): how far
/// the view looks up, and its roll for `Camera::rolled`.
pub fn deck_ride((roll, pitch): (f32, f32), look: f32, sway: f32) -> (f32, f32) {
    let (s, c) = look.sin_cos();
    // looking to starboard with her starboard side down, the view dips; looking to starboard
    // the stern is on your right, so her bow lifting drops your right hand
    let up = (pitch * c - roll * s) * sway;
    let right_down = (roll * c + pitch * s) * sway;
    (up.clamp(-0.2, 0.2), (-right_down).clamp(-RIDE_MAX_ROLL, RIDE_MAX_ROLL))
}

/// On foot the camera hangs back a little further, so you see the street around you.
pub const WALK_DIST: f32 = 0.85;
pub const OVERHEAD_PITCH: f32 = 1.05;

impl Renderer {
    /// The field of view on deck and on foot: the design's, widened or narrowed by the
    /// player's setting.
    pub fn deck_fov(&self) -> f32 {
        DECK_FOV * self.settings.fov / crate::settings::DEFAULT_FOV
    }

    /// Swing the camera round (radians) and tilt it.
    pub fn orbit(&mut self, dyaw: f32, dpitch: f32) {
        if self.walk.is_some() {
            self.walk_yaw += dyaw;
            self.deck_pitch = (self.deck_pitch - dpitch).clamp(-0.2, 0.9);
            return;
        }
        match self.mode {
            CamMode::Deck => {
                self.yaw_offset += dyaw;
                // up arrow looks up (aloft at the sails), down looks down at the deck
                self.deck_pitch = (self.deck_pitch - dpitch).clamp(-0.3, 0.75);
                return;
            }
            CamMode::Follow => self.yaw_offset += dyaw,
            _ => self.yaw += dyaw,
        }
        if self.mode != CamMode::Overhead {
            self.pitch = (self.pitch + dpitch).clamp(0.14, 1.25);
        }
    }

    /// The two numbers this view looks about with: (yaw, tilt).
    fn look_params(&self) -> (f32, f32) {
        if self.walk.is_some() {
            return (self.walk_yaw, self.deck_pitch);
        }
        match self.mode {
            CamMode::Deck => (self.yaw_offset, self.deck_pitch),
            CamMode::Follow => (self.yaw_offset, self.pitch),
            CamMode::Free | CamMode::Overhead => (self.yaw, self.pitch),
        }
    }

    fn set_look_params(&mut self, (yaw, tilt): (f32, f32)) {
        if self.walk.is_some() {
            self.walk_yaw = yaw;
            self.deck_pitch = tilt;
            return;
        }
        match self.mode {
            CamMode::Deck => {
                self.yaw_offset = yaw;
                self.deck_pitch = tilt;
            }
            CamMode::Follow => {
                self.yaw_offset = yaw;
                self.pitch = tilt;
            }
            CamMode::Free | CamMode::Overhead => {
                self.yaw = yaw;
                self.pitch = tilt;
            }
        }
    }

    /// Right mouse button down: start looking about, remembering where to come back to.
    pub fn look_begin(&mut self) {
        let (mode, on_foot) = (self.mode, self.walk.is_some());
        // pressed again after a look (held where you left it, or swinging back): home is
        // still where it was before
        let home = match self.free_look {
            Some(fl) if fl.mode == mode && fl.on_foot == on_foot => fl.home,
            _ => self.look_params(),
        };
        let state = LookState::Held { since: self.time, swung: 0.0 };
        self.free_look = Some(FreeLook { home, state, mode, on_foot });
    }

    /// Mouse moved with the button held: swing the view (radians of yaw, and of tilt with
    /// + looking up as the Up arrow does).
    pub fn look_drag(&mut self, dyaw: f32, dpitch: f32) {
        let Some(fl) = &mut self.free_look else { return };
        let LookState::Held { swung, .. } = &mut fl.state else { return };
        let (dyaw, dpitch) = (dyaw.clamp(-LOOK_STEP_MAX, LOOK_STEP_MAX), dpitch.clamp(-LOOK_STEP_MAX, LOOK_STEP_MAX));
        *swung += dyaw.abs() + dpitch.abs();
        self.orbit(dyaw, dpitch);
    }

    /// Button let go: a drag leaves the view where it is; a tap swings it back home.
    pub fn look_end(&mut self) {
        let now = self.time;
        if let Some(fl) = &mut self.free_look {
            if let LookState::Held { since, swung } = fl.state {
                let tap = now - since < TAP_SECS && swung < TAP_SWING;
                fl.state = if tap { LookState::Returning } else { LookState::Parked };
            }
        }
    }

    /// Whether you're looking about with the mouse right now.
    pub fn looking(&self) -> bool {
        self.free_look.is_some_and(|f| matches!(f.state, LookState::Held { .. }))
    }

    /// Take the view as it is now (the arrow keys moved it): it's the new home.
    pub fn look_keep(&mut self) {
        if !self.looking() {
            self.free_look = None;
        }
    }

    /// Ease the view back home after a tap.
    fn look_settle(&mut self, dt: f32) {
        let Some(fl) = self.free_look else { return };
        if fl.mode != self.mode || fl.on_foot != self.walk.is_some() {
            self.free_look = None;
            return;
        }
        if fl.state != LookState::Returning {
            return;
        }
        let (y, t) = self.look_params();
        let k = 1.0 - (-dt * LOOK_RETURN).exp();
        let ny = lerp_angle(y, fl.home.0, k);
        let nt = t + (fl.home.1 - t) * k;
        let dy = {
            let d = (fl.home.0 - ny).rem_euclid(std::f32::consts::TAU);
            d.min(std::f32::consts::TAU - d)
        };
        if dy < 0.002 && (fl.home.1 - nt).abs() < 0.002 {
            self.set_look_params(fl.home);
            self.free_look = None;
        } else {
            self.set_look_params((ny, nt));
        }
    }

    /// Put the spyglass to your eye, looking where the camera looks.
    pub fn glass_raise(&mut self) {
        use crate::spyglass::{ZOOM_MIN, ZOOM_START};
        self.free_look = None;
        let zoom = if self.glass_zoom_last >= ZOOM_MIN { self.glass_zoom_last } else { ZOOM_START };
        let yaw = if self.walk.is_some() { self.walk_yaw } else { self.yaw };
        self.glass = Some(Glass { yaw, tilt: 0.02, zoom: 1.6, zoom_target: zoom });
    }

    pub fn glass_lower(&mut self) {
        if let Some(g) = self.glass.take() {
            self.glass_zoom_last = g.zoom_target;
        }
    }

    /// Swing the glass (radians at 1x: the further it's drawn out, the finer it moves).
    pub fn glass_pan(&mut self, dyaw: f32, dtilt: f32) {
        if let Some(g) = &mut self.glass {
            let k = 1.0 / g.zoom.max(1.0);
            g.yaw = (g.yaw + dyaw.clamp(-LOOK_STEP_MAX, LOOK_STEP_MAX) * k).rem_euclid(std::f32::consts::TAU);
            g.tilt = (g.tilt + dtilt.clamp(-LOOK_STEP_MAX, LOOK_STEP_MAX) * k).clamp(-0.5, 0.6);
        }
    }

    /// Draw the glass out (`steps` > 0) or in: each step is a quarter more or less.
    pub fn glass_draw(&mut self, steps: f32) {
        use crate::spyglass::{ZOOM_MAX, ZOOM_MIN};
        if let Some(g) = &mut self.glass {
            g.zoom_target = (g.zoom_target * 1.25f32.powf(steps)).clamp(ZOOM_MIN, ZOOM_MAX);
        }
    }

    /// Where your eye is, to look through the glass from: on foot or on deck your own head,
    /// at the helm the captain's at the wheel.
    fn captain_eye(&self, w: &World, sea: &SeaFrame, alpha: f32) -> Option<Vec3> {
        if let Some(wv) = &self.walk {
            return Some(wv.pos + v3(0.0, 0.0, models::PERSON_H * 0.95));
        }
        let s = w.player_ship()?;
        let pose = ship_pose(s, alpha);
        let f = models::Frame::of(s, pose, sea);
        let (hu, hz) = models::helm_spot(s.kind);
        Some(f.p(hu - models::HELM_STAND, 0.0, hz + models::PERSON_H * 0.95))
    }

    /// The view through the glass, if it's up and there's an eye to put it to.
    fn glass_view(&mut self, w: &World, sea: &SeaFrame, alpha: f32, dt: f32) {
        let Some(mut g) = self.glass else { return };
        let Some(eye) = self.captain_eye(w, sea, alpha) else { return };
        let k = 1.0 - (-dt * 9.0).exp();
        g.zoom += (g.zoom_target - g.zoom) * k;
        self.glass = Some(g);
        // the glass looks out from just in front of your eye, past your own rigging close by
        let fov = GLASS_BASE_FOV / g.zoom.max(1.0);
        let mut cam = Camera::look(eye, g.yaw, -g.tilt, -0.02, fov, self.sw, self.sh);
        cam.near = if self.walk.is_some() { 0.3 } else { 0.9 };
        self.view = cam;
    }

    /// How strongly the glass magnifies right now (1 when it's down).
    pub fn glass_zoom(&self) -> f32 {
        self.glass.map(|g| g.zoom).unwrap_or(1.0)
    }

    pub fn set_mode(&mut self, m: CamMode) {
        self.free_look = None;
        self.mode = m;
        self.yaw_offset = 0.0;
        self.deck_pitch = DECK_PITCH;
    }

    pub fn cycle_mode(&mut self) -> CamMode {
        self.free_look = None;
        self.mode = match self.mode {
            CamMode::Deck => CamMode::Follow,
            CamMode::Follow => CamMode::Free,
            CamMode::Free => CamMode::Overhead,
            CamMode::Overhead => CamMode::Deck,
        };
        self.yaw_offset = 0.0;
        self.deck_pitch = DECK_PITCH;
        self.mode
    }

    pub fn update_camera(&mut self, w: &World, sea: &SeaFrame, alpha: f32, dt: f32) {
        if let Some((target, yaw, pitch, dist)) = self.pinned {
            let mut cam = Camera::look(target, yaw, pitch, dist, super::FOV_Y, self.sw, self.sh);
            cam.near = 0.05;
            self.view = cam;
            return;
        }
        self.place_camera(w, sea, alpha, dt);
        self.glass_view(w, sea, alpha, dt);
    }

    fn place_camera(&mut self, w: &World, sea: &SeaFrame, alpha: f32, dt: f32) {
        self.look_settle(dt);
        let (target, heading) = match w.player_ship() {
            Some(s) => {
                let pose = ship_pose(s, alpha);
                (pose.pos + angle_vec(pose.angle) * 1.6, pose.angle)
            }
            None => {
                let k = w.captain.home;
                let (x, y) = w.terrain.hub_dock(k);
                let c = &w.terrain.atlas.crowns[k];
                (v2(x as f32 + 0.5, y as f32 + 0.5), c.angle + std::f32::consts::PI)
            }
        };
        if !self.cam_init || self.cam.dist(target) > 12.0 {
            self.cam = target;
            if !self.cam_init {
                self.yaw = heading;
            }
            self.cam_init = true;
        } else {
            let k = 1.0 - (-dt * 10.0).exp();
            self.cam = self.cam.lerp(target, k);
        }
        let k = 1.0 - (-dt * 8.0).exp();
        self.zoom += (self.zoom_target - self.zoom) * k;
        if self.walk.is_none() {
            self.walk_follow = None;
        }
        if let Some(wv) = &self.walk {
            // over your shoulder as you walk; the arrows swing it round
            let want_d = (WALK_DIST * 1.25 / self.zoom).min(wv.cam_max / self.deck_pitch.cos().max(0.3));
            // ease the height followed (steps, slopes, the gangplank) and the distance let out
            // again after a wall; snap if you've been put somewhere new
            let (fz, fd) = match self.walk_follow {
                Some((z, d)) if (z - wv.pos.z).abs() < 0.3 => {
                    let z = z + (wv.pos.z - z) * (1.0 - (-dt * 9.0).exp());
                    let d = if want_d < d { want_d } else { d + (want_d - d) * (1.0 - (-dt * 4.0).exp()) };
                    (z, d)
                }
                _ => (wv.pos.z, want_d),
            };
            self.walk_follow = Some((fz, fd));
            let head = v3(wv.pos.x, wv.pos.y, fz + models::PERSON_H * 0.95);
            let side = angle_vec(self.walk_yaw + std::f32::consts::FRAC_PI_2) * 0.05;
            let dist = fd;
            let target = head + v3(side.x, side.y, 0.06);
            let mut cam = Camera::look(target, self.walk_yaw, self.deck_pitch, dist, self.deck_fov(), self.sw, self.sh);
            let floor = wv.pos.z + 0.1;
            if cam.eye.z < floor {
                cam.eye.z = floor;
            }
            if wv.under {
                // stay in the water: under the surface, over the seabed
                let bed = w.seabed_z(cam.eye.xy()) + 0.04;
                cam.eye.z = cam.eye.z.min(-0.025).max(bed);
            } else if wv.swimming {
                // your head's just out: keep the camera out of the water
                cam.eye.z = cam.eye.z.max(0.07);
            }
            cam.near = 0.03;
            self.yaw = self.walk_yaw;
            self.view = cam;
            return;
        }
        if self.mode == CamMode::Deck {
            if let Some(s) = w.player_ship() {
                // over the shoulder of the captain at the wheel: you ride every swell with her
                let pose = ship_pose(s, alpha);
                let f = models::Frame::of(s, pose, sea);
                let (hu, hz) = models::helm_spot(s.kind);
                // fishing at the quarter rail, you look out over the side to your float
                let (cu, cv, turn) = match super::fishing::captain_angling(s, w) {
                    Some((u, v, _, _)) => (u, v, std::f32::consts::FRAC_PI_2 * 0.75),
                    None => (hu - models::HELM_STAND, 0.0, 0.0),
                };
                let head = f.p(cu, cv, hz + models::PERSON_H * 0.95);
                // (her heading as drawn: her bow already answering the wheel)
                self.yaw = f.fwd.x.atan2(-f.fwd.y) + turn + self.yaw_offset;
                let (dist, lift, tilt) = deck_rig(self.settings.deck_dist);
                // a touch over the right shoulder, so the deck ahead is open
                let side = angle_vec(self.yaw + std::f32::consts::FRAC_PI_2) * 0.03;
                let target = head + v3(side.x, side.y, lift);
                // you stand on her: the view rolls and pitches with the deck (as much as the
                // "ride the deck" setting lets it), turned to wherever you're looking
                let (up, roll) = deck_ride(f.tilt(), turn + self.yaw_offset, self.settings.sway);
                let mut cam = Camera::look(target, self.yaw, self.deck_pitch + tilt - up, dist, self.deck_fov(), self.sw, self.sh).rolled(roll);
                // never down through the planking or behind the bulwarks
                let floor = f.p(cu, cv, hz).z + 0.16;
                if cam.eye.z < floor {
                    cam.eye.z = floor;
                }
                cam.near = 0.03;
                self.view = cam;
                return;
            }
        }
        if self.mode == CamMode::Follow || self.mode == CamMode::Deck {
            // swing round behind the ship as it turns, unhurried
            let want = heading + self.yaw_offset;
            self.yaw = lerp_angle(self.yaw, want, 1.0 - (-dt * 2.2).exp());
        }
        let mut dist = 13.0 * 1.25 / self.zoom;
        let mut pitch = self.pitch;
        if self.mode == CamMode::Overhead {
            dist *= 2.6;
            pitch = OVERHEAD_PITCH;
        }
        let mut target = v3(self.cam.x, self.cam.y, 0.4);
        let mut roll = 0.0;
        if self.mode == CamMode::Follow {
            // the chase boat rides the same sea: a little of her heave and roll comes through
            if let Some(s) = w.player_ship() {
                let f = models::Frame::of(s, ship_pose(s, alpha), sea);
                target.z += f.z * 0.6 * self.settings.sway;
                roll = deck_ride(f.tilt(), self.yaw - heading, self.settings.sway).1 * 0.35;
            }
        }
        self.view = Camera::look(target, self.yaw, pitch, dist, FOV_Y, self.sw, self.sh).rolled(roll);
    }

    /// The size of the last frame drawn.
    pub fn frame_size(&self) -> (i32, i32) {
        (self.sw as i32, self.sh as i32)
    }

    /// This frame's camera on a screen of `w` pixels across (the HUD layer).
    pub fn view_for(&self, w: i32) -> Camera {
        self.view.scaled(w as f32 / self.sw)
    }
}
