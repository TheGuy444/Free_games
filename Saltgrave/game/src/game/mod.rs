//! The client: turns keys into intents, runs the tick clock, draws world + HUD + menus.

use crate::economy::Poster;
use crate::forage::Thing;
use crate::items::{cost_short, Item, ALL_ITEMS, ITEM_COUNT};
use crate::render::hud::{self, bar, CYAN, DIM, GOLD, GREEN, INK, RED};
use crate::render::{Renderer, SCREEN_H, SCREEN_W};
use crate::ship::{Ammo, Faction};
use crate::skills::ALL_SKILLS;
use crate::terrain::{IslandKind, Owner, MAP, NPC_CREWS};
use crate::walk::{self, Ground, Walker};
use crate::world::{build_cost, claim_cost, yard_hulls, DockSite, Event, MsgKind, PlayerState, Work, World, Zone, OBJECTIVES, RECIPES, TICK_SECS};
use sg_engine::font;
use sg_engine::gfx::{mix, Color};
use sg_engine::math::angle_vec;
use sg_engine::{App, Canvas, Input, Key, MouseButton, TickClock};

mod camera;
mod craft_menu;
mod debug;
mod deck;
mod dock;
mod dock_panels;
mod inventory;
mod on_foot;
mod sailing;
mod saving;
mod screens;
mod sounds;
mod spyglass;

use camera::Look;

#[derive(Clone, Copy, PartialEq)]
enum Screen {
    Title,
    Play,
}

#[derive(Clone, Copy, PartialEq)]
enum Overlay {
    None,
    Help,
    Captain,
    Map,
    /// The chart, open to plot a course (`game/deck.rs`).
    Plot,
    Pause,
}

#[derive(Clone, Default)]
struct OfferForm {
    field: usize,
    give: usize,
    give_qty: u32,
    want: usize,
    want_qty: u32,
    lots: u32,
}

#[derive(Default)]
struct DockUi {
    tab: usize,
    sel: usize,
    form: Option<OfferForm>,
    note: Option<(String, bool)>,
}

pub struct Game {
    pub world: World,
    pub renderer: Renderer,
    layer: UiLayer,
    clock: TickClock,
    screen: Screen,
    overlay: Overlay,
    log: Vec<(String, Color, f32)>,
    ui: DockUi,
    quit: bool,
    /// The player's settings; `settings_path` is where they're saved (None: never saved).
    pub settings: crate::settings::Settings,
    pub settings_path: Option<std::path::PathBuf>,
    /// Where games are saved (`save::SAVE_FILE`, `save::AUTOSAVE_FILE`); None: never saved.
    pub save_dir: Option<std::path::PathBuf>,
    /// The tick the next autosave comes at, and the save Continue would load (looked up once).
    autosave_at: u64,
    title_save: Option<Option<(std::path::PathBuf, crate::save::SaveInfo)>>,
    applied_view: crate::render::CamMode,
    menu: crate::menu::PauseMenu,
    /// Smoothed frames per second.
    fps: f32,
    /// The window is in front (the native build says when it isn't; for "mute in background").
    focused: bool,
    title_t: f32,
    /// The chart image, redrawn only when a wave opens: (open_wave, image).
    chart: std::cell::RefCell<Option<(u8, Canvas)>>,
    /// Dock at a Crown hub and you step ashore on foot (on by default; off gives the old
    /// dock menu straight away, which headless tools use).
    pub walk_demo: bool,
    pub walker: Option<Walker>,
    /// You're inside the dockside store (its counter is the dock menu).
    pub store_open: bool,
    /// Which way WASD is walking you (a unit vector in the world), if at all.
    walk_dir: Option<sg_engine::math::Vec2>,
    /// The wheel at the helm: held over right now (-1..1), and for how long since the last
    /// tick (signed seconds).
    helm_now: f32,
    helm_held: f32,
    walk_run: bool,
    walk_phase: f32,
    /// A planned route of person tiles (click-to-walk; also used by scripted demos).
    walk_route: Vec<(i32, i32)>,
    /// The tree you're chopping (prop index), if any.
    pub chopping: Option<usize>,
    /// The rock you're breaking with a pick (prop index), if any.
    pub mining: Option<usize>,
    /// Breaking up one of the Cyclops's boulders (its id), a swing a tick.
    pub breaking: Option<u32>,
    /// The craft menu, its selection (a row of what's makeable here), and what you're making
    /// (`crafting::CRAFTS` index, ticks left), and how many more after it (Shift: 5 in a row).
    pub craft_open: bool,
    /// The craft menu's tab, pick, search and filter (client-only, not saved).
    pub craft: craft_menu::CraftMenu,
    pub crafting: Option<(usize, u8)>,
    craft_more: u8,
    /// Talking to the shipwright at the slip, and which hull is picked.
    pub wright_open: bool,
    wright_sel: usize,
    /// Rowing ashore: (island, beach point), until the walker steps out.
    pending_landing: Option<(usize, sg_engine::math::Vec2)>,
    /// Walking your own deck at sea, away from the wheel, and the way you're heading.
    pub deck: Option<crate::deck::DeckWalker>,
    deck_dir: Option<sg_engine::math::Vec2>,
    /// The chart's cursor while plotting a course, and the port or island picked with Q/E.
    plot_cursor: sg_engine::math::Vec2,
    plot_pick: Option<usize>,
    /// What the world sounds like: queues mixer commands for the platform layer to play.
    pub sound: crate::audio::SoundDirector,
    /// What the client's own sounds remember between frames (`game/sounds.rs`).
    ears: sounds::ClientEars,
    /// The debug panel (shown while Settings > Debug menu is on).
    dbg: debug::DebugPanel,
    /// The help screen was opened from the pause menu (closing it goes back there).
    help_from_pause: bool,
}

/// What E does where you stand ashore.
#[derive(Clone, Copy, Debug, PartialEq)]
enum WalkAct {
    Store,
    Helm,
    PickUp(usize),
    Chop(usize),
    NoAxe,
    /// Break rock with a pick (prop index).
    Mine(usize),
    NoPick,
    /// Stand at a crafting station: E (or K) opens the craft menu with its recipes.
    Station,
    Wright,
    Board,
    Hunt(usize),
    /// Pick a thrown spear back up (`Land::dropped`).
    Retrieve(usize),
    /// Strike at the Cyclops.
    Cyclops,
    /// Break up one of its boulders with a pick (its id).
    Boulder(u32),
    Plot(usize),
    Fruit(usize),
    /// Under water: prise open the oyster on this tile.
    Oyster((i32, i32)),
    /// Under water: spear (or grab) reef creature `i`.
    Spear(usize),
    /// In the water: nothing to do but swim, dive and look.
    Swim,
    /// In the sea by your ship's side: climb back aboard.
    ClimbAboard,
}

impl Game {
    pub fn new(seed: u64) -> Game {
        let world = World::new(seed);
        let renderer = Renderer::new(&world);
        Game {
            world,
            renderer,
            layer: UiLayer::new(),
            clock: TickClock::new(TICK_SECS),
            screen: Screen::Title,
            overlay: Overlay::None,
            log: Vec::new(),
            ui: DockUi::default(),
            quit: false,
            settings: crate::settings::Settings::default(),
            settings_path: None,
            save_dir: None,
            autosave_at: 0,
            title_save: None,
            applied_view: crate::render::CamMode::Deck,
            menu: crate::menu::PauseMenu::default(),
            fps: 60.0,
            focused: true,
            title_t: 0.0,
            chart: std::cell::RefCell::new(None),
            walk_demo: true,
            walker: None,
            store_open: false,
            walk_dir: None,
            helm_now: 0.0,
            helm_held: 0.0,
            walk_run: false,
            walk_phase: 0.0,
            walk_route: Vec::new(),
            chopping: None,
            mining: None,
            breaking: None,
            craft_open: false,
            craft: craft_menu::CraftMenu::default(),
            crafting: None,
            craft_more: 0,
            wright_open: false,
            wright_sel: 0,
            pending_landing: None,
            deck: None,
            deck_dir: None,
            plot_cursor: sg_engine::math::v2(0.0, 0.0),
            plot_pick: None,
            sound: crate::audio::SoundDirector::new(),
            ears: sounds::ClientEars::default(),
            dbg: debug::DebugPanel::default(),
            help_from_pause: false,
        }
    }

    /// Skip the title screen (used by headless captures).
    pub fn start_playing(&mut self) {
        self.screen = Screen::Play;
        self.overlay = Overlay::None;
        let home = self.world.terrain.hub_name(self.world.captain.home).to_string();
        let dock = if self.walk_demo { "" } else { " [Enter] to dock." };
        self.say(format!("Welcome to {}, a Crown hub at the heart of the world.{}", home, dock), MsgKind::Info);
        if self.walk_demo {
            self.world.dock(DockSite::Hub(self.world.captain.home));
            self.walk_sync();
        }
    }

    /// Open the pause menu at its top.
    fn open_pause(&mut self) {
        self.menu.reset();
        self.menu.set_escort(self.escort_entry());
        self.overlay = Overlay::Pause;
    }

    /// The pause menu's Crown escort entry: out to the Deep from Crown waters, home from the
    /// Fringe; greyed out with the reason when one won't come yet.
    fn escort_entry(&self) -> Option<crate::menu::EscortEntry> {
        use crate::world::EscortRun;
        let run = self.world.escort_offer()?;
        let label = match run {
            EscortRun::Out => "Crown escort out to the Deep",
            EscortRun::In => "Crown escort home to harbor",
        };
        Some(crate::menu::EscortEntry { label: label.into(), blocked: self.world.escort_check().err() })
    }

    /// The size the world should be drawn at, from the graphics setting (the platform layer
    /// sizes its framebuffer to this).
    pub fn render_size(&self) -> (i32, i32) {
        self.settings.quality.size()
    }

    /// Replace the settings (e.g. loaded from disk) and apply them.
    pub fn set_settings(&mut self, s: crate::settings::Settings) {
        self.settings = s;
        self.settings.clamp();
        self.apply_settings();
    }

    /// Push the settings into the renderer and the world.
    pub fn apply_settings(&mut self) {
        self.settings.clamp();
        self.renderer.settings = self.settings.clone();
        self.sound.set_volumes(&self.settings.heard(self.focused));
        self.world.monsters = self.settings.monster_cfg();
        self.world.sea.freaks.on = self.settings.freak_weather;
        if self.settings.view != self.applied_view {
            self.renderer.set_mode(self.settings.view);
            self.applied_view = self.settings.view;
        }
    }

    /// The native build says whether the window is in front (for "mute when the window is
    /// behind").
    pub fn set_focused(&mut self, focused: bool) {
        if focused != self.focused {
            self.focused = focused;
            self.sound.set_volumes(&self.settings.heard(focused));
        }
    }

    fn save_settings(&self) {
        if let Some(p) = &self.settings_path {
            if let Err(e) = self.settings.save(p) {
                eprintln!("couldn't save settings to {}: {e}", p.display());
            }
        }
    }

    pub fn set_zoom(&mut self, z: f32) {
        self.renderer.zoom = z;
        self.renderer.zoom_target = z;
    }

    fn say(&mut self, s: impl Into<String>, k: MsgKind) {
        let c = match k {
            MsgKind::Info => INK,
            MsgKind::Good => GREEN,
            MsgKind::Bad => RED,
            MsgKind::Warn => 0xffc070,
        };
        let s = s.into();
        // collapse repeats
        if let Some(last) = self.log.last_mut() {
            if last.0 == s {
                last.2 = 0.0;
                return;
            }
        }
        self.log.push((s, c, 0.0));
        if self.log.len() > 40 {
            self.log.remove(0);
        }
    }

    fn drain_events(&mut self) {
        let events = std::mem::take(&mut self.world.events);
        self.renderer.absorb(&events);
        self.sound.events(&events);
        for e in events {
            match e {
                Event::Msg(m, k) => self.say(m, k),
                Event::KnockedOut => self.come_to_by_boat(),
                Event::LevelUp(s, l) => {
                    self.say(format!("{} level {}!", s.name(), l), MsgKind::Good);
                    if let Some(p) = self.world.player_ship() {
                        let pos = p.center();
                        self.renderer.absorb(&[Event::Float { pos, text: format!("{} {}!", s.name(), l), color: 0xffe08a }]);
                    }
                }
                _ => {}
            }
        }
    }

    /// The sound commands queued since the last call (the platform layer plays them; with no
    /// sound device, dropping them is fine).
    pub fn take_sounds(&mut self) -> Vec<sg_engine::audio::Cmd> {
        self.sound.take()
    }

    /// Hear the world this frame from where the camera is (`dt`: the frame's real seconds).
    fn listen(&mut self, paused: bool, dt: f32) {
        self.sound.advance(dt);
        self.sound.title = self.screen == Screen::Title;
        if !paused {
            self.footsteps();
        }
        let v = &self.renderer.view;
        let right = v.right.xy();
        let right = if right.len() > 1e-3 { right.norm() } else { sg_engine::math::v2(1.0, 0.0) };
        let listener = crate::audio::Listener { pos: v.eye.xy(), right };
        let flash = crate::render::weather::lightning(self.renderer.time, 1.0) > 0.5;
        self.sound.frame(&self.world, listener, flash, paused);
    }

    pub fn step_world(&mut self) {
        self.world.step();
        self.world.dock_tick();
        self.drain_events();
        self.autosave_tick();
    }
}

/// The HUD is drawn on a half-size copy of the 3D frame (`SCREEN_W` x `SCREEN_H`), then every
/// pixel it changed is blown back up onto the full frame: crisp 3D, chunky pixel-font HUD.
pub struct UiLayer {
    pub cv: Canvas,
    before: Vec<u32>,
}

impl UiLayer {
    pub fn new() -> UiLayer {
        UiLayer { cv: Canvas::new(SCREEN_W, SCREEN_H), before: vec![0; (SCREEN_W * SCREEN_H) as usize] }
    }

    /// Start a HUD frame over `hi` (box-filtered down to the HUD grid).
    fn begin(&mut self, hi: &Canvas) {
        let k = (hi.w / SCREEN_W).max(1) as usize;
        let (w, h) = (SCREEN_W as usize, SCREEN_H as usize);
        let hw = hi.w as usize;
        let n = (k * k) as u32;
        for y in 0..h {
            for x in 0..w {
                let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
                for dy in 0..k {
                    let row = (y * k + dy) * hw + x * k;
                    for dx in 0..k {
                        let c = hi.px[row + dx];
                        r += (c >> 16) & 0xff;
                        g += (c >> 8) & 0xff;
                        b += c & 0xff;
                    }
                }
                self.cv.px[y * w + x] = ((r / n) << 16) | ((g / n) << 8) | (b / n);
            }
        }
        self.before.copy_from_slice(&self.cv.px);
        self.cv.depth = None;
    }

    /// Put what the HUD drew back onto the full frame.
    fn finish(&self, hi: &mut Canvas) {
        let k = (hi.w / SCREEN_W).max(1) as usize;
        let (w, h) = (SCREEN_W as usize, SCREEN_H as usize);
        let hw = hi.w as usize;
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let c = self.cv.px[i];
                if c != self.before[i] {
                    for dy in 0..k {
                        let row = (y * k + dy) * hw + x * k;
                        hi.px[row..row + k].fill(c);
                    }
                }
            }
        }
    }
}

impl Default for UiLayer {
    fn default() -> Self {
        Self::new()
    }
}

impl App for Game {
    /// One frame. On the title screen that's the title; in play it runs in this order, and
    /// the order matters (a key one step uses mustn't reach the next):
    ///
    /// 1. `overlay_input`: the open overlay (pause menu, help, chart...) or the keys that open one
    /// 2. `camera_input`: free look, the spyglass, the deck camera and zoom (`game/camera.rs`)
    /// 3. `play_input`: the helm, walking, the dock menu, or a captive's choices
    /// 4. `run_ticks`: the world's ticks due this frame, and the client kept in step with them
    /// 5. `draw_frame`: the world, then the HUD and whatever's open over it
    fn frame(&mut self, inp: &Input, dt: f32, cv: &mut Canvas) {
        if dt > 1e-4 {
            self.fps += (1.0 / dt - self.fps) * 0.08;
        }
        let dt = dt.min(0.1);
        let ui_was = self.ui_sig();
        if self.screen == Screen::Title {
            self.title_frame(inp, dt, cv);
            self.ui_sounds(ui_was, inp);
            return;
        }
        // (the key that closed the chart mustn't reach the helm too)
        let plotting = self.overlay == Overlay::Plot;
        self.overlay_input(inp, dt);
        self.debug_panel_input(inp);
        let look = self.camera_input(inp, dt);
        let overlay_open = self.overlay != Overlay::None || plotting;
        let paused = matches!(self.overlay, Overlay::Pause | Overlay::Help);
        self.play_input(inp, dt, overlay_open, &look);
        self.run_ticks(dt, paused);
        self.ui_sounds(ui_was, inp);
        self.draw_frame(cv, dt, paused);
    }

    fn wants_quit(&self) -> bool {
        self.quit
    }
}

impl Game {
    /// Draw on the HUD layer (half size, blown back up over the 3D frame: see `UiLayer`).
    fn on_ui_layer(&mut self, cv: &mut Canvas, draw: impl FnOnce(&mut Game, &mut Canvas)) {
        let mut ui = std::mem::take(&mut self.layer);
        ui.begin(cv);
        draw(self, &mut ui.cv);
        ui.finish(cv);
        self.layer = ui;
    }

    /// The overlay that's open takes the keys (and closes on its own key or Esc); with none
    /// open, H/F1, Tab and M open help, the captain and the map.
    fn overlay_input(&mut self, inp: &Input, dt: f32) {
        match self.overlay {
            Overlay::Pause => self.pause_input(inp),
            // (opened from the pause menu's Controls, it goes back to the pause menu)
            Overlay::Help if inp.pressed(Key::H) || inp.pressed(Key::Escape) || inp.pressed(Key::F1) => {
                self.overlay = if std::mem::take(&mut self.help_from_pause) { Overlay::Pause } else { Overlay::None }
            }
            Overlay::Captain if inp.pressed(Key::Tab) || inp.pressed(Key::Escape) => self.overlay = Overlay::None,
            Overlay::Map if inp.pressed(Key::M) || inp.pressed(Key::Escape) => self.overlay = Overlay::None,
            Overlay::Map => self.map_click(inp),
            Overlay::Plot => self.plot_input(inp, dt),
            // the craft menu takes letters (its search) and Tab (its stations) for itself
            Overlay::None if self.craft_open => {
                if inp.pressed(Key::F1) {
                    self.overlay = Overlay::Help;
                }
            }
            Overlay::None => {
                if inp.pressed(Key::H) || inp.pressed(Key::F1) {
                    self.overlay = Overlay::Help;
                } else if inp.pressed(Key::Tab) {
                    self.overlay = Overlay::Captain;
                } else if inp.pressed(Key::M) {
                    self.overlay = Overlay::Map;
                }
            }
            _ => {}
        }
    }

    /// The pause menu (Esc): resume, the Crown escort, save, load, settings, quit.
    fn pause_input(&mut self, inp: &Input) {
        use crate::menu::MenuAction;
        let mut s = self.settings.clone();
        match self.menu.input(inp, &mut s) {
            MenuAction::Resume => self.overlay = Overlay::None,
            MenuAction::Escort => {
                self.overlay = Overlay::None;
                match self.world.request_escort() {
                    Ok(m) => self.say(m, MsgKind::Info),
                    Err(e) => self.say(e, MsgKind::Warn),
                }
                self.drain_events();
            }
            MenuAction::Controls => {
                self.overlay = Overlay::Help;
                self.help_from_pause = true;
            }
            MenuAction::Quit => {
                self.autosave();
                self.quit = true;
            }
            MenuAction::Save => {
                self.overlay = Overlay::None;
                self.save_game();
            }
            MenuAction::Load => {
                self.overlay = Overlay::None;
                self.load_game();
            }
            MenuAction::Changed => {
                self.settings = s;
                self.apply_settings();
                self.save_settings();
            }
            MenuAction::None => {}
        }
    }

    /// The keys for where the captain is: at the helm, walking the deck, ashore or in the
    /// water, at the dock menu, or a captive's (or captor's) choices. Nothing gets them while
    /// an overlay is open, on the frame the glass went up or down, or while you look through
    /// it on foot (you stand still to look).
    fn play_input(&mut self, inp: &Input, dt: f32, overlay_open: bool, look: &Look) {
        if !overlay_open && !look.glass_key && !(look.spying && look.on_foot) {
            match self.world.pstate.clone() {
                PlayerState::Sailing => match self.world.voyage.station {
                    crate::voyage::Station::Deck if self.deck.is_some() => self.deck_input(inp),
                    crate::voyage::Station::Overboard if self.walker.is_some() => self.walk_input(inp),
                    _ if inp.pressed(Key::Escape) => self.open_pause(),
                    _ => self.sailing_input(inp, dt),
                },
                PlayerState::Docked(DockSite::Hub(_)) if self.walker.is_some() && !self.store_open => self.walk_input(inp),
                PlayerState::Ashore(_) if self.walker.is_some() => self.walk_input(inp),
                PlayerState::Docked(site) => self.dock_input(inp, site),
                _ => self.modal_input(inp),
            }
        } else {
            self.walk_dir = None;
            self.deck_dir = None;
        }
        // your bow answers the wheel at once (on screen), the turn itself on the tick
        let at_helm = !overlay_open && self.world.pstate == PlayerState::Sailing && self.deck.is_none() && self.walker.is_none();
        if !at_helm {
            self.helm_now = 0.0;
            self.helm_held = 0.0;
        }
        self.renderer.hulls.helm = self.helm_now;
    }

    /// Run the world's ticks due this frame (none while paused), keeping the walker and the
    /// deck walker in step with each, then glide them on between ticks.
    fn run_ticks(&mut self, dt: f32, paused: bool) {
        if !paused {
            let n = self.clock.advance(dt);
            for _ in 0..n {
                if self.helm_held != 0.0 {
                    self.world.intent.helm = (self.helm_held / TICK_SECS).clamp(-1.0, 1.0);
                    self.helm_held = 0.0;
                }
                self.step_world();
                self.walk_sync();
                self.deck_sync();
                self.deck_tick();
                if let Some(wk) = self.walker.as_mut() {
                    // you walk every frame (`walk_glide`); the tick counts the steps you took
                    wk.tick_free();
                    self.walk_work();
                    self.swim_sync();
                }
            }
        }
        self.walk_sync();
        self.deck_sync();
        if !paused {
            self.walk_glide(dt);
            self.deck_glide(self.clock.alpha(), dt);
        }
        // the log holds still behind a menu, so news that came in while it was open is still
        // there to read when it closes
        if !self.menu_open() {
            for m in &mut self.log {
                m.2 += dt;
            }
        }
    }

    /// A full-screen menu is open over the game: an overlay (pause, settings, help, the log,
    /// the chart), the dock or store counter, the craft and inventory screen, or the
    /// shipwright's window. The HUD veils itself behind it (`hud::HudInfo::modal`).
    fn menu_open(&self) -> bool {
        if self.overlay != Overlay::None || self.craft_open || self.wright_open {
            return true;
        }
        match self.world.pstate {
            PlayerState::Docked(DockSite::Hub(_)) => self.walker.is_none() || self.store_open,
            PlayerState::Docked(DockSite::Cove(_)) | PlayerState::Captive { .. } | PlayerState::Captor { .. } => true,
            _ => false,
        }
    }

    /// Draw the world (frozen while paused), hear it, then draw the HUD over it.
    fn draw_frame(&mut self, cv: &mut Canvas, dt: f32, paused: bool) {
        let alpha = if paused { 1.0 } else { self.clock.alpha() };
        let real_dt = dt;
        let dt = if paused { 0.0 } else { dt };
        self.walk_view(alpha, dt);
        self.renderer.render(cv, &self.world, alpha, dt);
        crate::render::brighten(cv, self.settings.brightness);
        self.listen(paused, real_dt);
        self.on_ui_layer(cv, |g, ui| {
            g.renderer.labels(ui, &g.world);
            g.draw_ui(ui, alpha);
        });
    }
}

impl Game {
    /// Everything drawn on the HUD layer while playing.
    fn draw_ui(&mut self, cv: &mut Canvas, alpha: f32) {
        self.draw_glass(cv);
        let prompts = if self.renderer.glass.is_some() {
            self.glass_prompts()
        } else if self.deck.is_some() {
            self.deck_prompts()
        } else if self.world.pstate == PlayerState::Sailing && self.walker.is_none() {
            self.prompts()
        } else if self.walker.is_some() && !self.store_open {
            self.walk_prompts()
        } else {
            Vec::new()
        };
        let prompts = if self.settings.key_hints { prompts } else { Vec::new() };
        let modal = self.menu_open();
        let info = hud::HudInfo { messages: &self.log, prompts: &prompts, modal };
        let iso = self.renderer.view_for(cv.w);
        hud::draw(cv, &self.world, &iso, alpha, &self.renderer.minimap, &info, self.renderer.time);
        match self.world.pstate {
            PlayerState::Docked(DockSite::Hub(_)) | PlayerState::Ashore(_) if self.walker.is_some() && !self.store_open => {
                // the inventory screen shows the pack itself, so the corner pack steps aside (and
                // it would only show through the shipwright's window)
                if !self.craft_open && !self.wright_open {
                    self.draw_pack(cv);
                }
                if self.world.diver.swimming {
                    self.draw_breath(cv);
                }
                self.draw_cyclops(cv);
                if self.craft_open {
                    self.draw_craft(cv);
                }
                if self.wright_open {
                    self.draw_wright(cv);
                }
            }
            PlayerState::Sailing if self.walker.is_some() => {
                self.draw_pack(cv);
                if self.world.diver.swimming {
                    self.draw_breath(cv);
                }
            }
            PlayerState::Docked(site) => self.draw_dock(cv, site),
            PlayerState::Captive { .. } | PlayerState::Captor { .. } => self.draw_modal(cv),
            _ => {}
        }
        hud::unclip(cv);
        match self.overlay {
            Overlay::Help => self.draw_help(cv),
            Overlay::Captain => self.draw_captain(cv),
            Overlay::Map => self.draw_map(cv),
            Overlay::Plot => self.draw_plot(cv),
            Overlay::Pause => self.menu.draw(cv, &self.settings),
            Overlay::None => {}
        }
        hud::unclip(cv);
        self.draw_debug_panel(cv);
        hud::unclip(cv);
        self.draw_teleport_hint(cv);
        if self.settings.show_fps {
            let t = format!("{:.0} fps  {:.1} ms  {}x{}", self.fps, 1000.0 / self.fps.max(1.0), self.renderer.frame_size().0, self.renderer.frame_size().1);
            cv.blend_rect(6, 162, sg_engine::font::width(&t) + 8, 11, 0x0c1620, 0.7);
            cv.text(
                10,
                164,
                &t,
                if self.fps >= 50.0 {
                    GREEN
                } else if self.fps >= 25.0 {
                    GOLD
                } else {
                    RED
                },
            );
        }
        // zone flash when crossing into the Deep
        if let Some(p) = self.world.player_ship() {
            if self.world.zone_at(p.center()) == Zone::Deep && p.cover == 0 && p.lane_flag == 0 {
                // subtle red vignette edge to signal danger
                for k in 0..3 {
                    let a = 0.08 - k as f32 * 0.025;
                    cv.blend_rect(0, k, SCREEN_W, 1, 0x801010, a);
                    cv.blend_rect(0, SCREEN_H - 1 - k, SCREEN_W, 1, 0x801010, a);
                }
            }
        }
    }
}
