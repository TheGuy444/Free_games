//! Player settings: display (quality, brightness, the window, frame rate), sound, controls,
//! camera, weather effects and monsters. Changed from the pause menu's tabbed settings screen
//! (`menu`), saved as plain `key = value` lines (the native build keeps them in
//! `saltgrave.cfg` next to where it runs).
//!
//! Every value is clamped to its bounds on load and on change, so a hand-edited file can't put
//! the camera somewhere silly.

use crate::render::CamMode;

/// How much the renderer draws. `Low` is the debug setup (the size the dev captures run at
/// on a small box); `Ultra` is for a strong PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    /// 640x360, a coarse swell mesh: fast, for debugging and slow machines.
    Low,
    /// 1280x720 (the default).
    High,
    /// 1920x1080, a fine swell mesh.
    Ultra,
}

impl Quality {
    pub const ALL: [Quality; 3] = [Quality::Low, Quality::High, Quality::Ultra];

    pub fn name(self) -> &'static str {
        match self {
            Quality::Low => "Low (debug) 640x360",
            Quality::High => "High 1280x720",
            Quality::Ultra => "Ultra 1920x1080",
        }
    }

    /// The size of the frame the world is drawn at (a whole multiple of the HUD's 640x360).
    pub fn size(self) -> (i32, i32) {
        match self {
            Quality::Low => (640, 360),
            Quality::High => (1280, 720),
            Quality::Ultra => (1920, 1080),
        }
    }

    /// The near-sea swell mesh: (cells across, cell size in world units).
    pub fn swell_mesh(self) -> (usize, f32) {
        match self {
            Quality::Low => (40, 0.5),
            Quality::High => (64, 0.32),
            Quality::Ultra => (96, 0.22),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Quality::Low => "low",
            Quality::High => "high",
            Quality::Ultra => "ultra",
        }
    }
}

/// The size the native window opens at (the picture keeps its 16:9 shape inside it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowSize {
    S640,
    S1280,
    S1600,
    S1920,
    S2560,
}

impl WindowSize {
    pub const ALL: [WindowSize; 5] = [WindowSize::S640, WindowSize::S1280, WindowSize::S1600, WindowSize::S1920, WindowSize::S2560];

    pub fn size(self) -> (usize, usize) {
        match self {
            WindowSize::S640 => (640, 360),
            WindowSize::S1280 => (1280, 720),
            WindowSize::S1600 => (1600, 900),
            WindowSize::S1920 => (1920, 1080),
            WindowSize::S2560 => (2560, 1440),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            WindowSize::S640 => "640x360",
            WindowSize::S1280 => "1280x720",
            WindowSize::S1600 => "1600x900",
            WindowSize::S1920 => "1920x1080",
            WindowSize::S2560 => "2560x1440",
        }
    }

    fn key(self) -> &'static str {
        match self {
            WindowSize::S640 => "640",
            WindowSize::S1280 => "1280",
            WindowSize::S1600 => "1600",
            WindowSize::S1920 => "1920",
            WindowSize::S2560 => "2560",
        }
    }
}

/// The frame-rate caps offered (0: no cap).
pub const FPS_CAPS: [u32; 5] = [30, 60, 120, 144, 0];

/// Every setting, with its bounds.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    // display
    pub quality: Quality,
    pub show_fps: bool,
    /// Lifts or sinks the midtones of the world (not the HUD): 0.5 (dark) .. 1.5 (bright).
    pub brightness: f32,
    /// The most frames a second the native build draws (one of `FPS_CAPS`; 0 = no cap).
    pub fps_cap: u32,
    /// The native window's size, and whether it has a border (borderless at the screen's
    /// size stands in for fullscreen).
    pub window_size: WindowSize,
    pub borderless: bool,
    // controls
    /// Mouse look (right button held) speed: 0.25 .. 3.
    pub mouse_sens: f32,
    /// Mouse up looks down.
    pub invert_y: bool,
    /// How fast the arrow keys swing the view: 0.25 .. 3.
    pub turn_speed: f32,
    /// The key hints along the bottom of the screen ("F  fire", "E  talk").
    pub key_hints: bool,
    // camera
    /// The view you start in (C still cycles them in play).
    pub view: CamMode,
    /// How far back the deck camera sits: 0 = right behind the captain (the reference art),
    /// 1 = the farthest it goes (a touch further out than the old default).
    pub deck_dist: f32,
    /// Field of view on deck and on foot, in degrees (vertical): 50 .. 90.
    pub fov: f32,
    /// How much the view rides your ship's roll and pitch at sea: 0 keeps the horizon dead
    /// level, 1 rolls with the deck under you.
    pub sway: f32,
    // weather
    pub rain: bool,
    pub lightning: bool,
    /// How hard a storm grades the picture (drains the color, darkens the corners): 0..1.
    pub storm_grade: f32,
    /// The sun in the sky and its glitter on the water.
    pub sun: bool,
    /// How dark the night gets: 0 (no darkening) .. 1 (full dark, lit by moon and lanterns).
    pub night_grade: f32,
    /// The moody look: filmic color, bloom, sun shafts and a soft vignette (0 off .. 1 full).
    pub atmosphere: f32,
    /// Whirlpools, white squalls and rogue waves come on their own.
    pub freak_weather: bool,
    /// Each monster: whether it comes on its own, and how often against the design (0.25 = rare
    /// .. 40 = every chance, for debugging). One pair per row of `monsters::MONSTERS`.
    pub monsters: crate::monsters::MonsterCfg,
    // sound (0 silent .. 1 full)
    /// Everything together.
    pub master_volume: f32,
    /// One-shots: guns, horns, bells, monsters, splashes.
    pub effects_volume: f32,
    /// The beds under everything: wind, surf, rain.
    pub ambience_volume: f32,
    /// The score.
    pub music_volume: f32,
    /// Menu clicks, coins, message blips.
    pub interface_volume: f32,
    /// Go quiet while the window isn't in front.
    pub mute_in_background: bool,
    // debug
    /// Show the in-game debug panel.
    pub debug_menu: bool,
}

/// The deck distance a new game starts at: a little closer than the old fixed camera.
pub const DEFAULT_DECK_DIST: f32 = 0.6;
/// The master volume a new game starts at (a little under full, so the first broadside
/// doesn't make anyone jump).
pub const DEFAULT_MASTER_VOLUME: f32 = 0.8;
/// The field of view a new game starts at (the deck camera as designed).
pub const DEFAULT_FOV: f32 = 64.0;
/// How much the view rides the deck by default: enough to feel the sea under you.
pub const DEFAULT_SWAY: f32 = 0.6;
pub const DEFAULT_MUSIC_VOLUME: f32 = 0.7;
pub const DEFAULT_INTERFACE_VOLUME: f32 = 0.8;
/// The settings for the kraken's rarity.
pub const RARITIES: [(f32, &str); 4] = [(0.25, "Rare"), (1.0, "As designed"), (4.0, "Often"), (40.0, "Every storm (debug)")];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            quality: Quality::High,
            show_fps: false,
            brightness: 1.0,
            fps_cap: 60,
            window_size: WindowSize::S1280,
            borderless: false,
            mouse_sens: 1.0,
            invert_y: false,
            turn_speed: 1.0,
            key_hints: true,
            view: CamMode::Deck,
            deck_dist: DEFAULT_DECK_DIST,
            fov: DEFAULT_FOV,
            sway: DEFAULT_SWAY,
            rain: true,
            lightning: true,
            storm_grade: 1.0,
            sun: true,
            night_grade: 1.0,
            atmosphere: 1.0,
            freak_weather: true,
            monsters: crate::monsters::MonsterCfg::default(),
            master_volume: DEFAULT_MASTER_VOLUME,
            effects_volume: 1.0,
            ambience_volume: 1.0,
            music_volume: DEFAULT_MUSIC_VOLUME,
            interface_volume: DEFAULT_INTERFACE_VOLUME,
            mute_in_background: false,
            debug_menu: false,
        }
    }
}

fn view_key(v: CamMode) -> &'static str {
    match v {
        CamMode::Deck => "deck",
        CamMode::Follow => "follow",
        CamMode::Free => "free",
        CamMode::Overhead => "overhead",
    }
}

impl Settings {
    /// The monster switches and rarities, as the world takes them.
    pub fn monster_cfg(&self) -> crate::monsters::MonsterCfg {
        self.monsters
    }

    /// Pull every value back inside its bounds.
    pub fn clamp(&mut self) {
        self.deck_dist = if self.deck_dist.is_finite() { self.deck_dist.clamp(0.0, 1.0) } else { DEFAULT_DECK_DIST };
        self.storm_grade = if self.storm_grade.is_finite() { self.storm_grade.clamp(0.0, 1.0) } else { 1.0 };
        for k in crate::monsters::MonsterKind::ALL {
            let (_, r) = self.monsters.knobs_mut(k);
            *r = if r.is_finite() { r.clamp(0.25, 40.0) } else { 1.0 };
        }
        self.night_grade = if self.night_grade.is_finite() { self.night_grade.clamp(0.0, 1.0) } else { 1.0 };
        self.atmosphere = if self.atmosphere.is_finite() { self.atmosphere.clamp(0.0, 1.0) } else { 1.0 };
        self.sway = if self.sway.is_finite() { self.sway.clamp(0.0, 1.0) } else { DEFAULT_SWAY };
        let vol = |v: f32, d: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { d };
        self.master_volume = vol(self.master_volume, DEFAULT_MASTER_VOLUME);
        self.effects_volume = vol(self.effects_volume, 1.0);
        self.ambience_volume = vol(self.ambience_volume, 1.0);
        self.music_volume = vol(self.music_volume, DEFAULT_MUSIC_VOLUME);
        self.interface_volume = vol(self.interface_volume, DEFAULT_INTERFACE_VOLUME);
        let within = |v: f32, lo: f32, hi: f32, d: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.brightness = within(self.brightness, 0.5, 1.5, 1.0);
        self.fov = within(self.fov, 50.0, 90.0, DEFAULT_FOV);
        self.mouse_sens = within(self.mouse_sens, 0.25, 3.0, 1.0);
        self.turn_speed = within(self.turn_speed, 0.25, 3.0, 1.0);
        if !FPS_CAPS.contains(&self.fps_cap) {
            self.fps_cap = 60;
        }
    }

    /// The display settings back as a new game has them (and likewise for the other groups:
    /// the settings screen's "Reset this tab").
    pub fn reset_display(&mut self) {
        let d = Settings::default();
        self.quality = d.quality;
        self.show_fps = d.show_fps;
        self.brightness = d.brightness;
        self.fps_cap = d.fps_cap;
        self.window_size = d.window_size;
        self.borderless = d.borderless;
        self.rain = d.rain;
        self.lightning = d.lightning;
        self.storm_grade = d.storm_grade;
        self.sun = d.sun;
        self.night_grade = d.night_grade;
        self.atmosphere = d.atmosphere;
    }

    pub fn reset_audio(&mut self) {
        let d = Settings::default();
        self.master_volume = d.master_volume;
        self.music_volume = d.music_volume;
        self.effects_volume = d.effects_volume;
        self.ambience_volume = d.ambience_volume;
        self.interface_volume = d.interface_volume;
        self.mute_in_background = d.mute_in_background;
    }

    pub fn reset_controls(&mut self) {
        let d = Settings::default();
        self.mouse_sens = d.mouse_sens;
        self.invert_y = d.invert_y;
        self.turn_speed = d.turn_speed;
        self.key_hints = d.key_hints;
    }

    pub fn reset_camera(&mut self) {
        let d = Settings::default();
        self.view = d.view;
        self.deck_dist = d.deck_dist;
        self.fov = d.fov;
        self.sway = d.sway;
    }

    pub fn reset_world(&mut self) {
        let d = Settings::default();
        self.freak_weather = d.freak_weather;
        self.monsters = d.monsters;
    }

    /// The volumes as the speakers should have them now: nothing while muted in the background.
    pub fn heard(&self, focused: bool) -> Settings {
        let mut s = self.clone();
        if self.mute_in_background && !focused {
            s.master_volume = 0.0;
        }
        s
    }

    pub fn to_text(&self) -> String {
        let b = |v: bool| if v { "on" } else { "off" };
        let mut t = String::from("# Saltgrave settings\n");
        let mut kv = |k: &str, v: String| {
            t.push_str(k);
            t.push_str(" = ");
            t.push_str(&v);
            t.push('\n');
        };
        kv("quality", self.quality.key().into());
        kv("show_fps", b(self.show_fps).into());
        kv("brightness", format!("{:.2}", self.brightness));
        kv("fps_cap", self.fps_cap.to_string());
        kv("window_size", self.window_size.key().into());
        kv("borderless", b(self.borderless).into());
        kv("mouse_sens", format!("{:.2}", self.mouse_sens));
        kv("invert_y", b(self.invert_y).into());
        kv("turn_speed", format!("{:.2}", self.turn_speed));
        kv("key_hints", b(self.key_hints).into());
        kv("view", view_key(self.view).into());
        kv("deck_dist", format!("{:.2}", self.deck_dist));
        kv("fov", format!("{:.0}", self.fov));
        kv("sway", format!("{:.2}", self.sway));
        kv("rain", b(self.rain).into());
        kv("lightning", b(self.lightning).into());
        kv("storm_grade", format!("{:.2}", self.storm_grade));
        kv("sun", b(self.sun).into());
        kv("night_grade", format!("{:.2}", self.night_grade));
        kv("atmosphere", format!("{:.2}", self.atmosphere));
        for d in &crate::monsters::MONSTERS {
            let (on, rarity) = self.monsters.knobs(d.kind);
            kv(d.cfg_key, b(on).into());
            kv(&format!("{}_rarity", d.cfg_key), rarity.to_string());
        }
        kv("freak_weather", b(self.freak_weather).into());
        kv("master_volume", format!("{:.2}", self.master_volume));
        kv("music_volume", format!("{:.2}", self.music_volume));
        kv("effects_volume", format!("{:.2}", self.effects_volume));
        kv("ambience_volume", format!("{:.2}", self.ambience_volume));
        kv("interface_volume", format!("{:.2}", self.interface_volume));
        kv("mute_in_background", b(self.mute_in_background).into());
        kv("debug_menu", b(self.debug_menu).into());
        t
    }

    /// Read settings; anything missing or unreadable keeps its default.
    pub fn from_text(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let on = v == "on" || v == "true" || v == "1";
            match k {
                "quality" => {
                    if let Some(q) = Quality::ALL.iter().find(|q| q.key() == v) {
                        s.quality = *q;
                    }
                }
                "show_fps" => s.show_fps = on,
                "brightness" => s.brightness = v.parse().unwrap_or(s.brightness),
                "fps_cap" => s.fps_cap = v.parse().unwrap_or(s.fps_cap),
                "window_size" => {
                    if let Some(w) = WindowSize::ALL.iter().find(|w| w.key() == v) {
                        s.window_size = *w;
                    }
                }
                "borderless" => s.borderless = on,
                "mouse_sens" => s.mouse_sens = v.parse().unwrap_or(s.mouse_sens),
                "invert_y" => s.invert_y = on,
                "turn_speed" => s.turn_speed = v.parse().unwrap_or(s.turn_speed),
                "key_hints" => s.key_hints = on,
                "fov" => s.fov = v.parse().unwrap_or(s.fov),
                "view" => {
                    for m in [CamMode::Deck, CamMode::Follow, CamMode::Free, CamMode::Overhead] {
                        if view_key(m) == v {
                            s.view = m;
                        }
                    }
                }
                "deck_dist" => s.deck_dist = v.parse().unwrap_or(s.deck_dist),
                "sway" => s.sway = v.parse().unwrap_or(s.sway),
                "rain" => s.rain = on,
                "lightning" => s.lightning = on,
                "storm_grade" => s.storm_grade = v.parse().unwrap_or(s.storm_grade),
                "sun" => s.sun = on,
                "night_grade" => s.night_grade = v.parse().unwrap_or(s.night_grade),
                "atmosphere" => s.atmosphere = v.parse().unwrap_or(s.atmosphere),
                "freak_weather" => s.freak_weather = on,
                "master_volume" => s.master_volume = v.parse().unwrap_or(s.master_volume),
                "effects_volume" => s.effects_volume = v.parse().unwrap_or(s.effects_volume),
                "ambience_volume" => s.ambience_volume = v.parse().unwrap_or(s.ambience_volume),
                "music_volume" => s.music_volume = v.parse().unwrap_or(s.music_volume),
                "interface_volume" => s.interface_volume = v.parse().unwrap_or(s.interface_volume),
                "mute_in_background" => s.mute_in_background = on,
                "debug_menu" => s.debug_menu = on,
                _ => {
                    // a monster's switch (`kraken`) or how often it comes (`kraken_rarity`)
                    let key = k.strip_suffix("_rarity").unwrap_or(k);
                    if let Some(d) = crate::monsters::MONSTERS.iter().find(|d| d.cfg_key == key) {
                        let (o, r) = s.monsters.knobs_mut(d.kind);
                        if key == k {
                            *o = on;
                        } else {
                            *r = v.parse().unwrap_or(*r);
                        }
                    }
                }
            }
        }
        s.clamp();
        s
    }

    pub fn load(path: &std::path::Path) -> Option<Settings> {
        std::fs::read_to_string(path).ok().map(|t| Settings::from_text(&t))
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        std::fs::write(path, self.to_text())
    }
}
