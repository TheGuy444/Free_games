//! The client's own sounds: footsteps and swimming strokes from the walk cycle, and the
//! interface, heard by comparing what's open and picked before and after the frame's keys.
//! (The captain's actions cue their sounds where they happen, in `on_foot.rs` and friends.)

use super::*;
use crate::audio::{Cue, Surface, Weapon};
use crate::forage::Thing;

/// What's open and picked on screen: compared across a frame's input to hear the interface.
#[derive(Clone, PartialEq, Default)]
pub(super) struct UiSig {
    title: bool,
    overlay: u8,
    store: bool,
    craft_open: bool,
    wright: bool,
    wright_sel: usize,
    tab: usize,
    sel: usize,
    craft_tab: usize,
    craft_sel: usize,
    form: Option<usize>,
    note: Option<(String, bool)>,
}

/// What the client remembers between frames, for its sounds.
#[derive(Clone, Default)]
pub(super) struct ClientEars {
    /// The log's length last frame (new messages may blip).
    log_len: usize,
    /// Which footfall of the walk cycle we're on.
    step: Option<i32>,
}

/// What a carried tool or weapon sounds like swung or loosed.
pub(super) fn weapon_of(t: Thing) -> Weapon {
    use crate::gear::KitClass;
    match crate::gear::Kit::of(t).map(|k| k.class()) {
        Some(KitClass::Bow) => Weapon::Bow,
        Some(KitClass::Spear) => Weapon::Spear,
        Some(KitClass::Bolas) => Weapon::Bolas,
        // anything swung (and a tool that isn't a weapon)
        Some(KitClass::Blade) | None => Weapon::Blade,
    }
}

impl Game {
    /// Where the captain stands on foot, if they are.
    pub(super) fn here(&self) -> Option<sg_engine::math::Vec2> {
        self.walker.as_ref().map(|w| walk::tile_center(w.tile))
    }

    /// A sound for something the captain just did, where they stand.
    pub(super) fn sfx(&mut self, c: Cue) {
        let at = self.here();
        self.sound.cue(c, at);
    }

    pub(super) fn ui_sig(&self) -> UiSig {
        UiSig {
            title: self.screen == Screen::Title,
            overlay: self.overlay as u8,
            store: self.store_open,
            craft_open: self.craft_open,
            wright: self.wright_open,
            wright_sel: self.wright_sel,
            tab: self.ui.tab,
            sel: self.ui.sel,
            craft_tab: self.craft.tab,
            craft_sel: self.craft.sel,
            form: self.ui.form.as_ref().map(|f| f.field),
            note: self.ui.note.clone(),
        }
    }

    /// The interface's sounds: what this frame's keys opened, closed, moved or settled. One
    /// sound a frame at most, the most telling.
    pub(super) fn ui_sounds(&mut self, was: UiSig, inp: &Input) {
        let now = self.ui_sig();
        let new_msgs: Vec<Color> = self.log.iter().skip(self.ears.log_len).map(|m| m.1).collect();
        self.ears.log_len = self.log.len();
        let cue = if was.title && !now.title {
            Some(Cue::Start)
        } else if was.store != now.store {
            Some(Cue::ShopDoor)
        } else if was.overlay != now.overlay {
            Some(match self.overlay {
                Overlay::None => Cue::UiClose,
                Overlay::Map | Overlay::Plot => Cue::Paper,
                _ => Cue::UiOpen,
            })
        } else if was.craft_open != now.craft_open || was.wright != now.wright || was.form.is_some() != now.form.is_some() {
            Some(if now.craft_open || now.wright || now.form.is_some() { Cue::UiOpen } else { Cue::UiClose })
        } else if now.note != was.note && now.note.is_some() {
            let ok = now.note.as_ref().is_some_and(|n| n.1);
            let trade = ok && matches!(self.world.pstate, PlayerState::Docked(DockSite::Hub(_))) && matches!(now.tab, 1 | 2 | 5);
            Some(if trade {
                Cue::Trade
            } else if ok {
                Cue::UiConfirm
            } else {
                Cue::UiDeny
            })
        } else if new_msgs.contains(&RED) {
            Some(Cue::UiAlert)
        } else if new_msgs.contains(&0xffc070) {
            Some(Cue::UiDeny)
        } else if was.tab != now.tab || was.craft_tab != now.craft_tab {
            Some(Cue::UiTab)
        } else if was.sel != now.sel || was.craft_sel != now.craft_sel || was.wright_sel != now.wright_sel || was.form != now.form {
            Some(Cue::UiMove)
        } else if self.overlay == Overlay::Pause && was.overlay == now.overlay {
            // the pause menu and its settings, heard from the keys
            let moved = [Key::Up, Key::Down, Key::W, Key::S, Key::Left, Key::Right, Key::A, Key::D].iter().any(|&k| inp.pressed_rep(k));
            if inp.pressed(Key::Enter) || inp.pressed(Key::Space) {
                Some(Cue::UiConfirm)
            } else if moved {
                Some(Cue::UiMove)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(c) = cue {
            self.sound.cue(c, None);
        }
    }

    /// A footfall each time a foot comes down, on whatever's underfoot; strokes in the water.
    pub(super) fn footsteps(&mut self) {
        let Some(wv) = self.renderer.walk.as_ref() else {
            self.ears.step = None;
            return;
        };
        let step = (wv.phase / std::f32::consts::PI).floor() as i32;
        let moving = wv.moving;
        let at = wv.pos.xy();
        let was = self.ears.step.replace(step);
        if was.is_none_or(|s| s == step) || moving < 0.05 {
            return;
        }
        let run = moving > 1.3;
        let cue = if self.deck.is_some() {
            Cue::Footstep(Surface::Wood, run)
        } else if self.world.diver.swimming {
            // a stroke every other footfall's worth
            if step % 2 != 0 {
                return;
            }
            if self.world.diver.under {
                Cue::SwimUnder
            } else {
                Cue::SwimStroke
            }
        } else {
            let Some(wk) = self.walker.as_ref() else { return };
            let sea = self.world.sea.frame_at_tick(self.world.tick, 0.0);
            match wk.ground(&self.world, &sea) {
                Some(Ground::Pier) | Some(Ground::Plank) | Some(Ground::Deck) => Cue::Footstep(Surface::Wood, run),
                Some(Ground::Water) => Cue::Footstep(Surface::Shallows, run),
                // the Crown's streets are cobbled
                _ if wk.at_hub => Cue::Footstep(Surface::Stone, run),
                _ => {
                    let h = self.world.terrain.mesh_height_at(at);
                    Cue::Footstep(
                        if h < 0.03 {
                            Surface::Shallows
                        } else if h < 0.12 {
                            Surface::Sand
                        } else if h > 0.6 {
                            Surface::Stone
                        } else {
                            Surface::Earth
                        },
                        run,
                    )
                }
            }
        };
        self.sound.cue(cue, Some(at));
    }
}
