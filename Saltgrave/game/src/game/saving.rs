//! Saving and loading from the client: the pause menu's Save and Load, the autosave (when you
//! quit and every few minutes of play), and Continue on the title screen. The world's side of
//! it is `crate::save`; this adds where you're standing and puts the client back round a
//! loaded world.

use super::*;
use crate::save::{self, ClientState, SaveInfo, WalkerAt, AUTOSAVE_FILE, SAVE_FILE};
use std::path::PathBuf;

/// Autosave every 500 ticks of play (5 minutes).
pub const AUTOSAVE_TICKS: u64 = 500;

/// "Docked at Vell" -> "docked at Vell" (to follow a comma).
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().chain(c).collect()).unwrap_or_default()
}

impl Game {
    fn save_path(&self, name: &str) -> Option<PathBuf> {
        self.save_dir.as_ref().map(|d| d.join(name))
    }

    /// Where the player is standing, for the save.
    fn client_state(&self) -> ClientState {
        ClientState {
            walker: self.walker.as_ref().map(|w| WalkerAt {
                hub: w.hub,
                at_hub: w.at_hub,
                island: w.island,
                landing: w.landing,
                open_sea: w.open_sea,
                tile: w.tile,
                facing: w.facing,
            }),
            deck: self.deck.as_ref().map(|d| (d.ship, d.tile, d.facing)),
        }
    }

    /// The game as bytes, with where you stand.
    pub fn save_bytes(&self) -> Vec<u8> {
        save::encode(&self.world, Some(&self.client_state()))
    }

    fn write_save(&mut self, name: &str) -> Result<SaveInfo, String> {
        let Some(path) = self.save_path(name) else { return Err("this build doesn't save".into()) };
        save::write_file(&path, &self.save_bytes()).map_err(|e| format!("couldn't write {}: {e}", path.display()))?;
        self.title_save = None;
        Ok(SaveInfo::of(&self.world))
    }

    /// Save to the save slot (the pause menu's "Save game").
    pub fn save_game(&mut self) {
        match self.write_save(SAVE_FILE) {
            Ok(info) => {
                self.sound.cue(crate::audio::Cue::Saved, None);
                self.say(format!("Game saved: {}, {}", info.when, lower_first(&info.place)), MsgKind::Good)
            }
            Err(e) => self.say(format!("Couldn't save the game: {e}"), MsgKind::Bad),
        }
    }

    /// Save to the autosave slot, if a game is being played. The native layer calls this when
    /// the window closes.
    pub fn autosave(&mut self) {
        if self.screen != Screen::Play || self.save_dir.is_none() {
            return;
        }
        if let Err(e) = self.write_save(AUTOSAVE_FILE) {
            eprintln!("autosave failed: {e}");
        }
        self.autosave_at = self.world.tick + AUTOSAVE_TICKS;
    }

    /// Called every tick: the autosave comes round every few minutes.
    pub(super) fn autosave_tick(&mut self) {
        if self.autosave_at == 0 {
            self.autosave_at = self.world.tick + AUTOSAVE_TICKS;
        } else if self.world.tick >= self.autosave_at {
            self.autosave();
        }
    }

    /// The title screen: Enter continues the latest save (or starts a new game if there's
    /// none, or it won't load), N starts a new game when there's a save, H opens the controls.
    pub(super) fn title_frame(&mut self, inp: &Input, dt: f32, cv: &mut Canvas) {
        self.title_t += dt;
        self.renderer.render(cv, &self.world, 0.0, dt);
        let help = self.overlay == Overlay::Help;
        self.on_ui_layer(cv, |g, ui| {
            g.draw_title(ui);
            if help {
                hud::backdrop(ui);
                g.draw_help(ui);
                hud::unclip(ui);
            }
        });
        self.listen(false, dt);
        // the controls over the title: H or Esc puts them away, back to the title
        if help {
            if inp.pressed(Key::H) || inp.pressed(Key::Escape) || inp.pressed(Key::F1) {
                self.overlay = Overlay::None;
            }
            return;
        }
        if inp.pressed(Key::Enter) || inp.pressed(Key::Space) {
            // pick up where you left off, if there's a save
            let loaded = self.continue_save().is_some_and(|(p, _)| match self.load_from(&p) {
                Ok(_) => true,
                Err(e) => {
                    eprintln!("couldn't load {}: {e}", p.display());
                    false
                }
            });
            if !loaded {
                self.start_playing();
            }
        }
        if inp.pressed(Key::N) && self.continue_save().is_some() {
            self.start_playing();
        }
        if inp.pressed(Key::H) || inp.pressed(Key::F1) {
            self.overlay = Overlay::Help;
        }
    }

    /// The save "Continue" would load: the autosave (always the latest when you quit), else the
    /// save slot.
    pub(super) fn continue_save(&mut self) -> Option<(PathBuf, SaveInfo)> {
        if self.title_save.is_none() {
            let found = [AUTOSAVE_FILE, SAVE_FILE].iter().filter_map(|n| self.save_path(n)).find_map(|p| {
                let info = save::read_file(&p).and_then(|b| save::peek(&b)).ok()?;
                Some((p, info))
            });
            self.title_save = Some(found);
        }
        self.title_save.clone().flatten()
    }

    /// Load the save slot (the pause menu's "Load game"). The game you leave is autosaved
    /// first, so loading never loses it.
    pub fn load_game(&mut self) {
        let Some(path) = self.save_path(SAVE_FILE).filter(|p| p.exists()) else {
            self.say("There's no saved game yet: Esc > Save game makes one", MsgKind::Warn);
            return;
        };
        self.autosave();
        if let Err(e) = self.load_from(&path) {
            self.say(format!("Couldn't load the game: {e}"), MsgKind::Bad);
        }
    }

    /// Replace the world with a saved one and put the client back round it.
    pub fn load_from(&mut self, path: &std::path::Path) -> Result<SaveInfo, crate::save::LoadError> {
        let bytes = save::read_file(path)?;
        let (world, client) = save::decode(&bytes)?;
        let info = SaveInfo::of(&world);
        self.install(world, client.unwrap_or_default());
        self.say(format!("Loaded: {}, {}", info.when, lower_first(&info.place)), MsgKind::Good);
        Ok(info)
    }

    /// A loaded world in, and everything the client held about the old one out.
    fn install(&mut self, world: World, client: ClientState) {
        self.world = world;
        self.renderer = Renderer::new(&self.world);
        self.applied_view = self.renderer.mode;
        self.apply_settings();
        *self.chart.borrow_mut() = None;
        self.screen = Screen::Play;
        self.overlay = Overlay::None;
        self.log.clear();
        self.ui = DockUi::default();
        self.walker = None;
        self.deck = None;
        self.store_open = false;
        self.walk_dir = None;
        self.walk_route.clear();
        self.chopping = None;
        self.mining = None;
        self.breaking = None;
        self.craft_open = false;
        self.crafting = None;
        self.craft_more = 0;
        self.wright_open = false;
        self.pending_landing = None;
        self.deck_dir = None;
        self.plot_pick = None;
        self.helm_now = 0.0;
        self.helm_held = 0.0;
        self.autosave_at = self.world.tick + AUTOSAVE_TICKS;
        // back on your feet where you stood
        if let Some(wa) = client.walker {
            let at = walk::tile_center(wa.tile);
            let mut wk = if wa.open_sea {
                Walker::overboard(&self.world, at, wa.facing)
            } else if wa.at_hub {
                Walker::new(&self.world, wa.hub, at)
            } else {
                Walker::ashore(&self.world, wa.island, wa.landing.unwrap_or(at))
            };
            wk.tile = wa.tile;
            wk.prev = wa.tile;
            wk.pos = at;
            wk.facing = wa.facing;
            wk.prev_facing = wa.facing;
            wk.face = wa.facing;
            self.renderer.walk_yaw = wa.facing;
            self.renderer.deck_pitch = 0.18;
            self.walker = Some(wk);
        }
        // (ashore with no word of where you stood, `walk_sync` rows you back aboard)
        if let Some((ship, tile, facing)) = client.deck.filter(|d| self.world.ship(d.0).is_some()) {
            self.deck = Some(crate::deck::DeckWalker::on_tile(ship, tile, facing));
            self.renderer.walk_yaw = self.renderer.yaw;
            self.renderer.deck_pitch = 0.18;
        }
        self.walk_sync();
    }
}
