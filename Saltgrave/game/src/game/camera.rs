//! The camera from the client's side: free look on the arrows and the right mouse button,
//! the spyglass, the deck camera's reach and the zoom. (The camera itself is
//! `render/camera.rs`; what the glass can see is `crate::spyglass`.)

use super::*;

/// Free look: radians the view swings per window-width of mouse travel.
pub(super) const MOUSE_LOOK: f32 = 3.4;

/// What the camera keys did this frame, for the rest of the frame's input.
pub(super) struct Look {
    /// I or Esc raised or lowered the glass (that key mustn't act on anything else).
    pub glass_key: bool,
    /// The glass is up.
    pub spying: bool,
    /// The captain is walking: ashore, in the water or on deck.
    pub on_foot: bool,
}

/// How far the arrow keys swing the view this frame: (yaw, tilt).
fn arrow_swing(inp: &Input, dt: f32, speed: f32) -> (f32, f32) {
    let spin = 1.9 * dt * speed;
    let mut dyaw = 0.0;
    let mut dtilt = 0.0;
    if inp.down(Key::Left) {
        dyaw -= spin;
    }
    if inp.down(Key::Right) {
        dyaw += spin;
    }
    if inp.down(Key::Up) {
        dtilt += spin * 0.5;
    }
    if inp.down(Key::Down) {
        dtilt -= spin * 0.5;
    }
    (dyaw, dtilt)
}

impl Game {
    /// The mouse's move this frame as look angles, at the player's speed (and flipped
    /// up/down if they asked).
    fn mouse_look(&self, inp: &Input) -> (f32, f32) {
        let (mx, my) = inp.mouse_delta();
        let k = MOUSE_LOOK * self.settings.mouse_sens;
        (mx * k, if self.settings.invert_y { -my * k } else { my * k })
    }

    /// The camera keys, in order: let go of free look, raise or lower the glass, swing the
    /// glass or the view, then the deck camera's reach or the zoom.
    pub(super) fn camera_input(&mut self, inp: &Input, dt: f32) -> Look {
        if !inp.button_down(MouseButton::Right) && self.renderer.looking() {
            self.renderer.look_end();
        }
        let on_foot = (self.walker.is_some() && !self.store_open) || self.deck.is_some();
        let free_to_look = on_foot || !matches!(self.world.pstate, PlayerState::Docked(_) | PlayerState::Captive { .. } | PlayerState::Captor { .. });
        let glass_key = self.glass_keys(inp, free_to_look);
        let spying = self.renderer.glass.is_some();
        if spying {
            self.swing_glass(inp, dt);
        } else if self.overlay == Overlay::None && free_to_look {
            self.free_look(inp, dt);
        }
        self.reach_and_zoom(inp, spying);
        Look { glass_key, spying, on_foot }
    }

    /// The spyglass: [I] puts it to your eye and takes it down (Esc takes it down too), and
    /// it comes down by itself when a menu opens or you can't look about. Says whether one of
    /// its keys was pressed.
    fn glass_keys(&mut self, inp: &Input, free_to_look: bool) -> bool {
        let glass_ok = self.overlay == Overlay::None && free_to_look && !self.craft_open && !self.wright_open;
        let mut glass_key = false;
        if glass_ok && inp.pressed(Key::I) {
            glass_key = true;
            if self.world.glass_raised() {
                self.world.lower_glass();
            } else if let Err(e) = self.world.raise_glass() {
                self.say(e, MsgKind::Warn);
            }
        } else if self.world.glass_raised() && inp.pressed(Key::Escape) {
            glass_key = true;
            self.world.lower_glass();
        }
        if !glass_ok {
            self.world.lower_glass();
        }
        match (self.world.glass_raised(), self.renderer.glass.is_some()) {
            (true, false) => self.renderer.glass_raise(),
            (false, true) => self.renderer.glass_lower(),
            _ => {}
        }
        glass_key
    }

    /// The glass swings on the arrows or the mouse (right button held), and draws out and in
    /// on the wheel or PageUp/PageDown. You stand still to look through it.
    fn swing_glass(&mut self, inp: &Input, dt: f32) {
        let (mut dyaw, mut dtilt) = arrow_swing(inp, dt, self.settings.turn_speed);
        if inp.button_down(MouseButton::Right) {
            let (mx, my) = self.mouse_look(inp);
            dyaw += mx;
            dtilt -= my * 0.75;
        }
        self.renderer.glass_pan(dyaw, dtilt);
        let mut draw = inp.scroll();
        if inp.pressed_rep(Key::PageUp) {
            draw += 1.0;
        }
        if inp.pressed_rep(Key::PageDown) {
            draw -= 1.0;
        }
        if draw != 0.0 {
            self.renderer.glass_draw(draw);
        }
        self.walk_dir = None;
        self.deck_dir = None;
        self.walk_route.clear();
    }

    /// Arrows look about (OSRS), the right mouse button held looks about freely (let go and
    /// the view stays; tap the button to swing it back), and C cycles deck / follow / free /
    /// overhead. The ship holds her course and you hold your ground while you look.
    fn free_look(&mut self, inp: &Input, dt: f32) {
        let (mut dyaw, mut dpitch) = arrow_swing(inp, dt, self.settings.turn_speed);
        // (the craft and shipwright menus scroll on Up/Down: don't swing the view as well)
        if self.craft_open || self.wright_open {
            (dyaw, dpitch) = (0.0, 0.0);
        }
        if dyaw != 0.0 || dpitch != 0.0 {
            self.renderer.look_keep();
            self.renderer.orbit(dyaw, dpitch);
        }
        if inp.button_pressed(MouseButton::Right) {
            self.renderer.look_begin();
        }
        if inp.button_down(MouseButton::Right) {
            let (mx, my) = self.mouse_look(inp);
            self.renderer.look_drag(mx, -my * 0.75);
        }
        if inp.pressed(Key::C) && !self.craft_open && !self.wright_open {
            let m = self.renderer.cycle_mode();
            self.settings.view = m;
            self.applied_view = m;
            self.save_settings();
            self.say(format!("Camera: {}", m.name()), MsgKind::Info);
        }
    }

    /// At the helm on the deck camera, Z steps it near / default / far and PageUp/PageDown
    /// nudge it; on the other cameras Z steps the zoom. (With the glass up, PageUp/PageDown
    /// and the wheel are the glass's.)
    fn reach_and_zoom(&mut self, inp: &Input, spying: bool) {
        if spying {
            return;
        }
        let deck = self.renderer.mode == crate::render::CamMode::Deck && self.walker.is_none() && self.deck.is_none();
        if self.overlay == Overlay::None && deck {
            use crate::settings::DEFAULT_DECK_DIST;
            let mut d = self.settings.deck_dist;
            if inp.pressed(Key::Z) {
                d = if d < DEFAULT_DECK_DIST - 0.05 {
                    DEFAULT_DECK_DIST
                } else if d < 0.95 {
                    1.0
                } else {
                    0.0
                };
            }
            if inp.pressed_rep(Key::PageUp) {
                d -= 0.1;
            }
            if inp.pressed_rep(Key::PageDown) {
                d += 0.1;
            }
            let d = d.clamp(0.0, 1.0);
            if (d - self.settings.deck_dist).abs() > 1e-4 {
                self.settings.deck_dist = d;
                self.apply_settings();
                self.save_settings();
            }
        } else if inp.pressed(Key::Z) && self.overlay == Overlay::None {
            self.renderer.zoom_target = match self.renderer.zoom_target {
                z if z > 1.5 => 0.7,
                z if z < 1.0 => 1.25,
                _ => 1.8,
            };
        }
    }
}
