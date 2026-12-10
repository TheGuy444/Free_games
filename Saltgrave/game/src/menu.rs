//! The pause menu (Esc) and its settings screen.
//!
//! The settings screen is split into tabs (Display, Audio, Controls, Camera, World, Debug).
//! Q/E, Tab or PageUp/PageDown change tab, Up/Down pick a row, Left/Right change it, and the
//! mouse works too: hover to pick, click a tab, click a row to change it (right-click goes
//! back a step), click along a slider to set it, and the wheel scrolls.
//!
//! The menu only edits a `Settings` and reports what the player picked; `Game` applies it to
//! the renderer and the world, and saves it. To add a setting: add the
//! field to `Settings` (and its tab's `reset_*`), a `Row` here (on its tab's list, with its
//! label, value, hint and how left/right change it), and wherever it's read.

use crate::monsters::{MonsterKind, MONSTERS};
use crate::render::hud::{DIM, GOLD, INK};
use crate::render::{CamMode, SCREEN_W};
use crate::settings::{Quality, Settings, WindowSize, FPS_CAPS, RARITIES};
use sg_engine::gfx::Color;
use sg_engine::{Canvas, Input, Key, MouseButton};

/// What the player chose this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    Resume,
    Controls,
    Quit,
    /// Call a Crown escort (out of Crown waters, or home from the Fringe).
    Escort,
    /// Save the game, or load the saved one.
    Save,
    Load,
    /// A setting changed: apply it (and save).
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Main,
    Settings,
}

/// The settings screen's tabs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Display,
    Audio,
    Controls,
    Camera,
    World,
    Debug,
}

impl Tab {
    pub const ALL: [Tab; 6] = [Tab::Display, Tab::Audio, Tab::Controls, Tab::Camera, Tab::World, Tab::Debug];

    fn name(self) -> &'static str {
        match self {
            Tab::Display => "Display",
            Tab::Audio => "Audio",
            Tab::Controls => "Controls",
            Tab::Camera => "Camera",
            Tab::World => "World",
            Tab::Debug => "Debug",
        }
    }

    fn rows(self) -> &'static [Row] {
        match self {
            Tab::Display => DISPLAY,
            Tab::Audio => AUDIO,
            Tab::Controls => CONTROLS,
            Tab::Camera => CAMERA,
            Tab::World => WORLD,
            Tab::Debug => DEBUG,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Header(&'static str),
    // display
    Quality,
    Brightness,
    Fps,
    FpsCap,
    WindowSize,
    Borderless,
    Rain,
    Lightning,
    Grade,
    Sun,
    Night,
    Atmosphere,
    // audio
    MasterVolume,
    MusicVolume,
    EffectsVolume,
    AmbienceVolume,
    InterfaceVolume,
    MuteBackground,
    // controls
    MouseSens,
    InvertY,
    TurnSpeed,
    KeyHints,
    // camera
    View,
    DeckDist,
    Fov,
    Sway,
    // world
    Freak,
    /// A monster's switch, and how often it comes (one pair per row of `monsters::MONSTERS`).
    Monster(MonsterKind),
    Rarity(MonsterKind),
    // debug
    DebugMenu,
    /// Put this tab's settings back as a new game has them.
    Reset(Tab),
    Back,
}

const DISPLAY: &[Row] = &[
    Row::Header("PICTURE"),
    Row::Quality,
    Row::Brightness,
    Row::FpsCap,
    Row::Fps,
    Row::Header("WINDOW"),
    Row::WindowSize,
    Row::Borderless,
    Row::Header("EFFECTS"),
    Row::Rain,
    Row::Lightning,
    Row::Grade,
    Row::Sun,
    Row::Night,
    Row::Atmosphere,
    Row::Reset(Tab::Display),
    Row::Back,
];

const AUDIO: &[Row] = &[
    Row::Header("VOLUME"),
    Row::MasterVolume,
    Row::MusicVolume,
    Row::EffectsVolume,
    Row::AmbienceVolume,
    Row::InterfaceVolume,
    Row::Header("WINDOW"),
    Row::MuteBackground,
    Row::Reset(Tab::Audio),
    Row::Back,
];

const CONTROLS: &[Row] = &[
    Row::Header("MOUSE"),
    Row::MouseSens,
    Row::InvertY,
    Row::Header("KEYBOARD"),
    Row::TurnSpeed,
    Row::Header("ON SCREEN"),
    Row::KeyHints,
    Row::Reset(Tab::Controls),
    Row::Back,
];

const CAMERA: &[Row] = &[Row::Header("VIEW"), Row::View, Row::DeckDist, Row::Fov, Row::Sway, Row::Reset(Tab::Camera), Row::Back];

const WORLD: &[Row] = &world_rows();

/// The World tab: the weather, then a switch and a rarity for every monster in the table.
const fn world_rows() -> [Row; 5 + 2 * MONSTERS.len()] {
    let mut rows = [Row::Back; 5 + 2 * MONSTERS.len()];
    rows[0] = Row::Header("WEATHER");
    rows[1] = Row::Freak;
    rows[2] = Row::Header("MONSTERS");
    let mut i = 0;
    while i < MONSTERS.len() {
        rows[3 + 2 * i] = Row::Monster(MONSTERS[i].kind);
        rows[4 + 2 * i] = Row::Rarity(MONSTERS[i].kind);
        i += 1;
    }
    rows[3 + 2 * MONSTERS.len()] = Row::Reset(Tab::World);
    rows
}

// The weather, clock and monster actions live on the debug panel in play (`game/debug.rs`),
// shown while this switch is on.
const DEBUG: &[Row] = &[Row::DebugMenu, Row::Back];

// The settings panel's layout (HUD pixels), shared by drawing and the mouse.
const PANEL_W: i32 = 440;
const PANEL_X: i32 = (SCREEN_W - PANEL_W) / 2;
const PANEL_Y: i32 = 10;
const TAB_Y: i32 = PANEL_Y + 22;
const TAB_H: i32 = 13;
const ROWS_Y: i32 = TAB_Y + TAB_H + 8;
const ROW_H: i32 = 11;
/// How many settings rows show at once (the rest scroll): the longest tab's, so the panel
/// keeps its size from tab to tab.
const SHOWN_ROWS: usize = 23;
/// Where a row's slider bar starts and how wide it is.
const BAR_X: i32 = PANEL_X + PANEL_W - 150 + 30;
const BAR_W: i32 = 76;

fn tab_rect(i: usize) -> (i32, i32) {
    let w = (PANEL_W - 16) / Tab::ALL.len() as i32;
    (PANEL_X + 8 + i as i32 * w, w)
}

/// The main page's entries. The escort one shows only where an escort answers (`set_escort`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Resume,
    Escort,
    Settings,
    Save,
    Load,
    Controls,
    Quit,
}

const MAIN: [Entry; 7] = [Entry::Resume, Entry::Settings, Entry::Escort, Entry::Save, Entry::Load, Entry::Controls, Entry::Quit];

/// The escort entry on the main page: its label, and why it can't be had now (if it can't).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EscortEntry {
    pub label: String,
    pub blocked: Option<String>,
}

const VIEWS: [CamMode; 4] = [CamMode::Deck, CamMode::Follow, CamMode::Free, CamMode::Overhead];

fn view_name(v: CamMode) -> &'static str {
    match v {
        CamMode::Deck => "Deck (first person)",
        CamMode::Follow => "Follow (astern)",
        CamMode::Free => "Free (OSRS)",
        CamMode::Overhead => "Overhead (god view)",
    }
}

fn cycle<T: Copy + PartialEq>(all: &[T], cur: T, d: i32) -> T {
    let i = all.iter().position(|x| *x == cur).unwrap_or(0) as i32;
    all[(i + d).rem_euclid(all.len() as i32) as usize]
}

#[derive(Clone, Debug)]
pub struct PauseMenu {
    page: Page,
    tab: Tab,
    /// The chosen row: on the main page an entry, on the settings page a row of the tab.
    sel: usize,
    escort: Option<EscortEntry>,
}

impl Default for PauseMenu {
    fn default() -> Self {
        PauseMenu { page: Page::Main, tab: Tab::Display, sel: 0, escort: None }
    }
}

impl PauseMenu {
    /// Back to the top of the main page (each time the menu opens).
    pub fn reset(&mut self) {
        *self = PauseMenu::default();
    }

    /// Show (or hide) the escort entry: the game sets it each time the menu opens.
    pub fn set_escort(&mut self, e: Option<EscortEntry>) {
        self.escort = e;
    }

    /// The main page's entries as shown now.
    fn entries(&self) -> Vec<Entry> {
        MAIN.iter().copied().filter(|&e| e != Entry::Escort || self.escort.is_some()).collect()
    }

    /// Where "Settings" is on the main page (Esc from the settings page comes back to it).
    fn settings_row(&self) -> usize {
        self.entries().iter().position(|&e| e == Entry::Settings).unwrap_or(0)
    }

    /// Straight to the settings page, on its first tab.
    pub fn open_settings(&mut self) {
        self.page = Page::Settings;
        self.open_tab(Tab::Display);
    }

    /// Straight to one tab of the settings page.
    pub fn open_tab(&mut self, t: Tab) {
        self.page = Page::Settings;
        self.tab = t;
        self.sel = self.selectable().first().copied().unwrap_or(0);
    }

    pub fn on_settings(&self) -> bool {
        self.page == Page::Settings
    }

    /// The settings tab showing.
    pub fn tab(&self) -> Tab {
        self.tab
    }

    fn back_to_main(&mut self) {
        self.page = Page::Main;
        self.sel = self.settings_row();
    }

    fn selectable(&self) -> Vec<usize> {
        match self.page {
            Page::Main => (0..self.entries().len()).collect(),
            Page::Settings => {
                let rows = self.tab.rows();
                (0..rows.len()).filter(|&i| !matches!(rows[i], Row::Header(_))).collect()
            }
        }
    }

    /// The first settings row shown (the list scrolls to keep the chosen one in view).
    fn top(&self) -> usize {
        let n = self.tab.rows().len();
        let shown = n.min(SHOWN_ROWS);
        (self.sel as i32 - shown as i32 + 3).clamp(0, (n - shown) as i32) as usize
    }

    /// The main page's panel: (x, y, w, h).
    fn main_rect(&self) -> (i32, i32, i32, i32) {
        let entries = self.entries();
        let note = self.escort.as_ref().and_then(|e| e.blocked.as_ref()).filter(|_| entries.get(self.sel) == Some(&Entry::Escort));
        let w = if self.escort.is_some() { 260 } else { 200 }.max(note.map(|n| sg_engine::font::width(n) + 20).unwrap_or(0)).min(SCREEN_W - 20);
        let h = 44 + entries.len() as i32 * 15 + if note.is_some() { 12 } else { 0 };
        ((SCREEN_W - w) / 2, 104, w, h)
    }

    pub fn input(&mut self, inp: &Input, s: &mut Settings) -> MenuAction {
        let sel = self.selectable();
        let at = sel.iter().position(|&i| i == self.sel).unwrap_or(0) as i32;
        let n = sel.len() as i32;
        let mut step = 0;
        if inp.pressed_rep(Key::Up) || inp.pressed_rep(Key::W) {
            step -= 1;
        }
        if inp.pressed_rep(Key::Down) || inp.pressed_rep(Key::S) {
            step += 1;
        }
        // the wheel walks the list too
        let wheel = inp.scroll();
        if wheel > 0.0 {
            step -= 1;
        } else if wheel < 0.0 {
            step += 1;
        }
        if step != 0 {
            self.sel = sel[((at + step).rem_euclid(n)) as usize];
        }
        let ptr = inp.pointer_at(SCREEN_W, crate::render::SCREEN_H);
        let moved = inp.pointer_moved();
        let click = inp.button_pressed(MouseButton::Left);
        let rclick = inp.button_pressed(MouseButton::Right);
        match self.page {
            Page::Main => {
                if inp.pressed(Key::Escape) {
                    return MenuAction::Resume;
                }
                if inp.pressed(Key::Y) {
                    return MenuAction::Quit;
                }
                let (x, y, w, _) = self.main_rect();
                let under = ptr.and_then(|(px, py)| {
                    let k = (py - y - 25).div_euclid(15);
                    (px >= x + 6 && px < x + w - 6 && py >= y + 25 && k >= 0 && (k as usize) < self.entries().len()).then_some(k as usize)
                });
                if let Some(k) = under {
                    if moved || click {
                        self.sel = k;
                    }
                }
                if inp.pressed(Key::Enter) || inp.pressed(Key::Space) || (click && under.is_some()) {
                    return match self.entries().get(self.sel).copied().unwrap_or(Entry::Resume) {
                        Entry::Resume => MenuAction::Resume,
                        Entry::Escort => MenuAction::Escort,
                        Entry::Settings => {
                            self.open_settings();
                            MenuAction::None
                        }
                        Entry::Save => MenuAction::Save,
                        Entry::Load => MenuAction::Load,
                        Entry::Controls => MenuAction::Controls,
                        Entry::Quit => MenuAction::Quit,
                    };
                }
                MenuAction::None
            }
            Page::Settings => {
                if inp.pressed(Key::Escape) {
                    self.back_to_main();
                    return MenuAction::None;
                }
                // change tab: Q/E, Tab (Shift+Tab back), PageUp/PageDown, or click one
                let mut dt = 0;
                if inp.pressed(Key::Q) || inp.pressed_rep(Key::PageUp) || (inp.pressed(Key::Tab) && inp.down(Key::Shift)) {
                    dt = -1;
                }
                if inp.pressed(Key::E) || inp.pressed_rep(Key::PageDown) || (inp.pressed(Key::Tab) && !inp.down(Key::Shift)) {
                    dt = 1;
                }
                if let (Some((px, py)), true) = (ptr, click) {
                    if (TAB_Y..TAB_Y + TAB_H).contains(&py) {
                        for (i, t) in Tab::ALL.iter().enumerate() {
                            let (tx, tw) = tab_rect(i);
                            if (tx..tx + tw).contains(&px) && *t != self.tab {
                                self.open_tab(*t);
                                return MenuAction::None;
                            }
                        }
                    }
                }
                if dt != 0 {
                    self.open_tab(cycle(&Tab::ALL, self.tab, dt));
                    return MenuAction::None;
                }
                let rows = self.tab.rows();
                // the mouse over a row picks it
                let top = self.top();
                let shown = rows.len().min(SHOWN_ROWS);
                let under = ptr.and_then(|(px, py)| {
                    let k = (py - ROWS_Y + 2).div_euclid(ROW_H);
                    let i = top + k.max(0) as usize;
                    let inside = px >= PANEL_X + 6 && px < PANEL_X + PANEL_W - 6 && py >= ROWS_Y - 2 && (k as usize) < shown;
                    (inside && !matches!(rows[i], Row::Header(_))).then_some(i)
                });
                if let Some(i) = under {
                    if moved || click || rclick {
                        self.sel = i;
                    }
                }
                let mut d = 0;
                if inp.pressed_rep(Key::Left) || inp.pressed_rep(Key::A) {
                    d = -1;
                }
                if inp.pressed_rep(Key::Right) || inp.pressed_rep(Key::D) {
                    d = 1;
                }
                let clicked = under.is_some() && click;
                if under.is_some() && rclick {
                    d = -1;
                }
                let enter = inp.pressed(Key::Enter) || inp.pressed(Key::Space) || clicked;
                let row = rows[self.sel];
                match row {
                    Row::Back if enter => {
                        self.back_to_main();
                        return MenuAction::None;
                    }
                    Row::Reset(t) if enter => {
                        let before = s.clone();
                        match t {
                            Tab::Display => s.reset_display(),
                            Tab::Audio => s.reset_audio(),
                            Tab::Controls => s.reset_controls(),
                            Tab::Camera => s.reset_camera(),
                            Tab::World => s.reset_world(),
                            Tab::Debug => {}
                        }
                        return if *s != before { MenuAction::Changed } else { MenuAction::None };
                    }
                    _ => {}
                }
                // a click along a slider sets it there
                if let (true, Some((px, _)), Some(sl)) = (clicked, ptr, slider(row)) {
                    if (BAR_X - 4..BAR_X + BAR_W + 4).contains(&px) {
                        let t = ((px - BAR_X) as f32 / BAR_W as f32).clamp(0.0, 1.0);
                        let v = sl.lo + ((sl.hi - sl.lo) * t / sl.step).round() * sl.step;
                        let before = s.clone();
                        set_slider(row, s, v);
                        s.clamp();
                        return if *s != before { MenuAction::Changed } else { MenuAction::None };
                    }
                }
                if d == 0 && enter {
                    d = 1;
                }
                if d != 0 && change(row, s, d) {
                    s.clamp();
                    return MenuAction::Changed;
                }
                MenuAction::None
            }
        }
    }

    pub fn draw(&self, cv: &mut Canvas, s: &Settings) {
        match self.page {
            Page::Main => {
                let entries = self.entries();
                let note = self.escort.as_ref().and_then(|e| e.blocked.as_ref()).filter(|_| entries.get(self.sel) == Some(&Entry::Escort));
                let (x, y, w, h) = self.main_rect();
                crate::render::hud::window(cv, x, y, w, h, "PAUSED", "[Esc] resume");
                for (k, item) in entries.iter().enumerate() {
                    let yy = y + 28 + k as i32 * 15;
                    let on = self.sel == k;
                    if on {
                        cv.blend_rect(x + 6, yy - 3, w - 12, 13, 0x5a4a22, 0.8);
                    }
                    let (label, ok) = match item {
                        Entry::Resume => ("Resume", true),
                        Entry::Escort => {
                            let e = self.escort.as_ref().unwrap();
                            (e.label.as_str(), e.blocked.is_none())
                        }
                        Entry::Settings => ("Settings", true),
                        Entry::Save => ("Save game", true),
                        Entry::Load => ("Load game", true),
                        Entry::Controls => ("Controls", true),
                        Entry::Quit => ("Quit to desktop", true),
                    };
                    cv.text_sh(x + 14, yy, if on { ">" } else { " " }, GOLD);
                    let col = match (ok, on) {
                        (false, _) => DIM,
                        (true, true) => GOLD,
                        (true, false) => INK,
                    };
                    cv.text_sh(x + 26, yy, label, col);
                }
                if let Some(n) = note {
                    cv.text(x + 10, y + h - 24, &crate::render::hud::fit_px(n, w - 20), 0xffb070);
                }
                cv.text(x + 10, y + h - 12, "A live server wouldn't wait.", DIM);
            }
            Page::Settings => self.draw_settings(cv, s),
        }
    }

    fn draw_settings(&self, cv: &mut Canvas, s: &Settings) {
        let rows = self.tab.rows();
        let (x, w) = (PANEL_X, PANEL_W);
        let shown = rows.len().min(SHOWN_ROWS);
        let top = self.top();
        let h = (ROWS_Y - PANEL_Y) + SHOWN_ROWS as i32 * ROW_H + 30;
        let y = PANEL_Y;
        crate::render::hud::window(cv, x, y, w, h, "SETTINGS", "saved as you change them");
        // the tabs
        for (i, t) in Tab::ALL.iter().enumerate() {
            let (tx, tw) = tab_rect(i);
            let on = *t == self.tab;
            cv.blend_rect(tx + 1, TAB_Y, tw - 2, TAB_H, if on { 0x5a4a22 } else { 0x2a241a }, if on { 0.95 } else { 0.7 });
            if on {
                cv.fill_rect(tx + 1, TAB_Y + TAB_H - 1, tw - 2, 1, GOLD);
            }
            let name = t.name();
            let nx = tx + (tw - sg_engine::font::width(name)) / 2;
            cv.text(nx, TAB_Y + 3, name, if on { GOLD } else { DIM });
        }
        cv.fill_rect(x + 8, TAB_Y + TAB_H, w - 16, 1, 0x3a3226);
        if top > 0 {
            cv.text(x + w / 2 - 3, ROWS_Y - 8, "^", DIM);
        }
        if top + shown < rows.len() {
            cv.text(x + w / 2 - 3, ROWS_Y + shown as i32 * ROW_H, "v", DIM);
        }
        let mut yy = ROWS_Y;
        for (i, row) in rows.iter().enumerate().skip(top).take(shown) {
            let on = self.sel == i;
            match row {
                Row::Header(t) => {
                    cv.fill_rect(x + 8, yy + 8, w - 16, 1, 0x3a3226);
                    cv.text_sh(x + 10, yy, t, 0xc8a050);
                }
                _ => {
                    if on {
                        cv.blend_rect(x + 6, yy - 2, w - 12, ROW_H, 0x5a4a22, 0.8);
                    }
                    let (label, value, col) = describe(*row, s);
                    cv.text(x + 18, yy, label, if on { GOLD } else { INK });
                    if let Row::DeckDist = row {
                        near_far(cv, yy, s.deck_dist, on);
                    } else if let Some(sl) = slider(*row) {
                        let v = get_slider(*row, s);
                        bar(cv, yy, (v - sl.lo) / (sl.hi - sl.lo), &value, col, on);
                    } else if !value.is_empty() {
                        let vw = sg_engine::font::width(&value);
                        let vx = x + w - 14 - vw;
                        cv.text(vx, yy, &value, col);
                        if on && !matches!(row, Row::Reset(_)) {
                            cv.text(vx - 10, yy, "<", GOLD);
                            cv.text(x + w - 11, yy, ">", GOLD);
                        }
                    }
                }
            }
            yy += ROW_H;
        }
        // what the chosen row does, then the keys
        let foot = y + h - 24;
        cv.fill_rect(x + 8, foot - 4, w - 16, 1, 0x3a3226);
        if let Some(row) = rows.get(self.sel) {
            cv.text(x + 10, foot, hint(*row), 0xc8c0a8);
        }
        cv.text(x + 10, y + h - 11, "Q/E tab  Up/Down choose  Left/Right change  Enter do  Esc back", DIM);
    }
}

/// A slider row's range and step.
struct Slider {
    lo: f32,
    hi: f32,
    step: f32,
}

fn slider(row: Row) -> Option<Slider> {
    let (lo, hi, step) = match row {
        Row::MasterVolume | Row::MusicVolume | Row::EffectsVolume | Row::AmbienceVolume | Row::InterfaceVolume => (0.0, 1.0, 0.1),
        Row::Brightness => (0.5, 1.5, 0.05),
        Row::MouseSens | Row::TurnSpeed => (0.25, 3.0, 0.25),
        Row::Fov => (50.0, 90.0, 2.0),
        Row::DeckDist => (0.0, 1.0, 0.1),
        Row::Sway => (0.0, 1.0, 0.1),
        _ => return None,
    };
    Some(Slider { lo, hi, step })
}

fn get_slider(row: Row, s: &Settings) -> f32 {
    match row {
        Row::MasterVolume => s.master_volume,
        Row::MusicVolume => s.music_volume,
        Row::EffectsVolume => s.effects_volume,
        Row::AmbienceVolume => s.ambience_volume,
        Row::InterfaceVolume => s.interface_volume,
        Row::Brightness => s.brightness,
        Row::MouseSens => s.mouse_sens,
        Row::TurnSpeed => s.turn_speed,
        Row::Fov => s.fov,
        Row::DeckDist => s.deck_dist,
        Row::Sway => s.sway,
        _ => 0.0,
    }
}

fn set_slider(row: Row, s: &mut Settings, v: f32) {
    match row {
        Row::MasterVolume => s.master_volume = v,
        Row::MusicVolume => s.music_volume = v,
        Row::EffectsVolume => s.effects_volume = v,
        Row::AmbienceVolume => s.ambience_volume = v,
        Row::InterfaceVolume => s.interface_volume = v,
        Row::Brightness => s.brightness = v,
        Row::MouseSens => s.mouse_sens = v,
        Row::TurnSpeed => s.turn_speed = v,
        Row::Fov => s.fov = v,
        Row::DeckDist => s.deck_dist = v,
        Row::Sway => s.sway = v,
        _ => {}
    }
}

/// Move a slider a step, landing on the step grid (so 0.1 + 0.1 + 0.1 is 0.3, not 0.30000001).
fn step_slider(row: Row, s: &mut Settings, d: i32) {
    if let Some(sl) = slider(row) {
        let v = get_slider(row, s);
        let k = ((v - sl.lo) / sl.step).round() + d as f32;
        let n = ((sl.hi - sl.lo) / sl.step).round();
        set_slider(row, s, sl.lo + k.clamp(0.0, n) * sl.step);
    }
}

/// The deck camera distance as a bar between the reference view and the far bound.
fn near_far(cv: &mut Canvas, y: i32, t: f32, on: bool) {
    cv.text(BAR_X - 30, y, "near", DIM);
    cv.fill_rect(BAR_X, y + 3, BAR_W, 1, 0x6a6050);
    let kx = BAR_X + (t.clamp(0.0, 1.0) * BAR_W as f32) as i32;
    cv.fill_rect(kx - 1, y, 3, 7, if on { GOLD } else { INK });
    cv.text(BAR_X + BAR_W + 6, y, "far", DIM);
}

/// A slider as a filled bar and its value.
fn bar(cv: &mut Canvas, y: i32, t: f32, value: &str, col: Color, on: bool) {
    cv.fill_rect(BAR_X, y + 2, BAR_W, 3, 0x3a3226);
    cv.fill_rect(BAR_X, y + 2, (t.clamp(0.0, 1.0) * BAR_W as f32).round() as i32, 3, if on { GOLD } else { INK });
    cv.text(BAR_X + BAR_W + 6, y, value, col);
}

fn onoff(b: bool) -> (String, Color) {
    if b {
        ("On".into(), 0x8ae08a)
    } else {
        ("Off".into(), DIM)
    }
}

fn volume_text(v: f32) -> (String, Color) {
    if v <= 0.001 {
        ("Off".into(), DIM)
    } else {
        (format!("{:.0}%", v * 100.0), INK)
    }
}

fn three_step(v: f32) -> &'static str {
    match (v * 2.0).round() as i32 {
        0 => "Off",
        1 => "Soft",
        _ => "Full",
    }
}

fn fps_cap_name(c: u32) -> String {
    if c == 0 {
        "No cap".into()
    } else {
        format!("{c} fps")
    }
}

fn describe(row: Row, s: &Settings) -> (&'static str, String, Color) {
    let toggle = |label: &'static str, b: bool| {
        let (v, c) = onoff(b);
        (label, v, c)
    };
    match row {
        Row::Quality => ("Graphics quality", s.quality.name().into(), INK),
        Row::Brightness => ("Brightness", format!("{:.0}%", s.brightness * 100.0), INK),
        Row::Fps => toggle("Show frame rate", s.show_fps),
        Row::FpsCap => ("Frame rate limit", fps_cap_name(s.fps_cap), INK),
        Row::WindowSize => ("Window size", s.window_size.name().into(), INK),
        Row::Borderless => toggle("Borderless window", s.borderless),
        Row::Rain => toggle("Rain", s.rain),
        Row::Lightning => toggle("Lightning flashes", s.lightning),
        Row::Grade => ("Storm darkening", three_step(s.storm_grade).into(), INK),
        Row::Sun => toggle("Sun and glare", s.sun),
        Row::Night => ("Night darkness", three_step(s.night_grade).into(), INK),
        Row::Atmosphere => ("Atmosphere", three_step(s.atmosphere).into(), INK),
        Row::MasterVolume => {
            let (v, c) = volume_text(s.master_volume);
            ("Master volume", v, c)
        }
        Row::MusicVolume => {
            let (v, c) = volume_text(s.music_volume);
            ("Music", v, c)
        }
        Row::EffectsVolume => {
            let (v, c) = volume_text(s.effects_volume);
            ("Effects (guns, beasts, monsters)", v, c)
        }
        Row::AmbienceVolume => {
            let (v, c) = volume_text(s.ambience_volume);
            ("Ambience (wind, surf, rain)", v, c)
        }
        Row::InterfaceVolume => {
            let (v, c) = volume_text(s.interface_volume);
            ("Interface (menus, coins)", v, c)
        }
        Row::MuteBackground => toggle("Mute when the window is behind", s.mute_in_background),
        Row::MouseSens => ("Mouse look speed", format!("{:.2}x", s.mouse_sens), INK),
        Row::InvertY => toggle("Invert mouse up/down", s.invert_y),
        Row::TurnSpeed => ("Arrow key look speed", format!("{:.2}x", s.turn_speed), INK),
        Row::KeyHints => toggle("Key hints", s.key_hints),
        Row::View => ("Starting camera", view_name(s.view).into(), INK),
        Row::DeckDist => ("Deck camera distance", String::new(), INK),
        Row::Fov => ("Field of view", format!("{:.0} deg", s.fov), INK),
        Row::Sway => ("Ride the deck", if s.sway < 0.05 { "Level".into() } else { format!("{:.0}%", s.sway * 100.0) }, INK),
        Row::Freak => toggle("Freak weather", s.freak_weather),
        Row::Monster(k) => toggle(k.def().toggle_label, s.monsters.knobs(k).0),
        Row::Rarity(k) => ("  How often", rarity_name(s.monsters.knobs(k).1, k.def().most_label).into(), INK),
        Row::DebugMenu => toggle("Debug menu", s.debug_menu),
        Row::Reset(_) => ("Reset this tab to defaults", "[Enter]".into(), DIM),
        Row::Back => ("Back", String::new(), INK),
        Row::Header(t) => (t, String::new(), INK),
    }
}

/// One line on what the chosen row does.
fn hint(row: Row) -> &'static str {
    match row {
        Row::Quality => "How sharp the world is drawn. Low is fastest, Ultra wants a strong PC.",
        Row::Brightness => "Lifts or darkens the shadows of the world. The menus stay as they are.",
        Row::Fps => "A frame counter in the corner, green when smooth.",
        Row::FpsCap => "The most frames a second. A lower cap keeps a laptop cool.",
        Row::WindowSize => "The size the window opens at. You can still drag its edges.",
        Row::Borderless => "No title bar. At your screen's size it plays like fullscreen.",
        Row::Rain => "Rain streaks in storms.",
        Row::Lightning => "The white flash of lightning. Off for anyone sensitive to flashes.",
        Row::Grade => "How much a storm drains the color and darkens the corners.",
        Row::Sun => "The sun in the sky and its glitter on the water.",
        Row::Night => "How dark the night gets. Off keeps it as bright as day.",
        Row::Atmosphere => "Filmic color, bloom, sun shafts and soft corners. Off is the plain look.",
        Row::MasterVolume => "Everything together.",
        Row::MusicVolume => "The music under your voyage.",
        Row::EffectsVolume => "Cannon, bells, horns, splashes, animals and monsters.",
        Row::AmbienceVolume => "The wind, surf and rain under everything.",
        Row::InterfaceVolume => "Menu clicks, coins and message chimes.",
        Row::MuteBackground => "Go quiet while you're in another window.",
        Row::MouseSens => "How far the view swings when you look with the right mouse button.",
        Row::InvertY => "Push the mouse up to look down, like a flight stick.",
        Row::TurnSpeed => "How fast the arrow keys swing the view.",
        Row::KeyHints => "The key reminders along the bottom of the screen (F fire, E talk...).",
        Row::View => "The camera you start in. C still cycles them as you play.",
        Row::DeckDist => "How far behind the captain the deck camera sits (Z and PgUp/PgDn too).",
        Row::Fov => "How wide you see on deck and on foot. Wider shows more.",
        Row::Sway => "How much the view rolls and pitches with your ship. Level keeps the horizon still.",
        Row::Freak => "Whirlpools, white squalls and rogue waves come on their own.",
        Row::Monster(_) => "Off and it never comes on its own (Debug can still call it).",
        Row::Rarity(_) => "How often it comes, against the design.",
        Row::DebugMenu => "A panel in play for testing (F3 folds it), and a chart showing everything.",
        Row::Reset(_) => "Puts every setting on this tab back as a new game has it.",
        Row::Back => "Back to the pause menu.",
        Row::Header(_) => "",
    }
}

fn rarity_name(v: f32, debug: &'static str) -> &'static str {
    RARITIES.iter().find(|r| (r.0 - v).abs() < 1e-3).map(|r| if r.0 >= 40.0 { debug } else { r.1 }).unwrap_or("As designed")
}

fn step_rarity(v: f32, d: i32) -> f32 {
    let i = RARITIES.iter().position(|r| (r.0 - v).abs() < 1e-3).unwrap_or(1) as i32;
    RARITIES[(i + d).clamp(0, RARITIES.len() as i32 - 1) as usize].0
}

fn step_three(v: f32, d: i32) -> f32 {
    ((v * 2.0).round() + d as f32).clamp(0.0, 2.0) / 2.0
}

/// Apply left (-1) or right (+1) to a row. True if anything changed.
fn change(row: Row, s: &mut Settings, d: i32) -> bool {
    let before = s.clone();
    if slider(row).is_some() {
        step_slider(row, s, d);
        return *s != before;
    }
    match row {
        Row::Quality => s.quality = cycle(&Quality::ALL, s.quality, d),
        Row::Fps => s.show_fps = !s.show_fps,
        Row::FpsCap => s.fps_cap = cycle(&FPS_CAPS, s.fps_cap, d),
        Row::WindowSize => s.window_size = cycle(&WindowSize::ALL, s.window_size, d),
        Row::Borderless => s.borderless = !s.borderless,
        Row::Rain => s.rain = !s.rain,
        Row::Lightning => s.lightning = !s.lightning,
        Row::Grade => s.storm_grade = step_three(s.storm_grade, d),
        Row::Sun => s.sun = !s.sun,
        Row::Night => s.night_grade = step_three(s.night_grade, d),
        Row::Atmosphere => s.atmosphere = step_three(s.atmosphere, d),
        Row::MuteBackground => s.mute_in_background = !s.mute_in_background,
        Row::InvertY => s.invert_y = !s.invert_y,
        Row::KeyHints => s.key_hints = !s.key_hints,
        Row::DebugMenu => s.debug_menu = !s.debug_menu,
        Row::View => s.view = cycle(&VIEWS, s.view, d),
        Row::Freak => s.freak_weather = !s.freak_weather,
        Row::Monster(k) => {
            let (on, _) = s.monsters.knobs_mut(k);
            *on = !*on;
        }
        Row::Rarity(k) => {
            let (_, r) = s.monsters.knobs_mut(k);
            *r = step_rarity(*r, d);
        }
        _ => {}
    }
    *s != before
}
