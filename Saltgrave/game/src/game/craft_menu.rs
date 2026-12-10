//! The craft menu: the right-hand column of the inventory screen (K ashore, or E at a
//! station), beside the captain and their gear (left) and the pack and tools at hand (middle,
//! `inventory.rs`). A tab per station, a search box, what you can make now sorted ahead of
//! what you're short of and what's locked, and the picked recipe under the list, showing where
//! every making comes from (pack, hub storage, warehouse, hold) and why a recipe can't be made.
//! Works from the keyboard and the mouse.
//!
//! The model (which rows, in what order, and their status) is the world's
//! (`World::craft_rows`, `World::craft_status`, `World::craft_sources`): this is the client's
//! side, the menu's own state, its keys and clicks, and drawing it.

use super::inventory::{equip_at, fit, station_line, wrap, COL_H, RW, RX, TOP};
use super::*;
use crate::crafting::{CraftAt, CraftStatus, Make, Station, CRAFTS, STATIONS};
use crate::gear::make_name;

/// The tabs along the top: everything in reach, then one per station.
pub const TABS: usize = 1 + STATIONS.len();

/// The station a tab shows (`None`: everything in reach).
pub fn tab_station(tab: usize) -> Option<Station> {
    if tab == 0 {
        None
    } else {
        STATIONS.get(tab - 1).map(|d| d.station)
    }
}

fn tab_of(st: Station) -> usize {
    1 + st as usize
}

/// The craft menu's own state. Lives only in the client: nothing here is saved.
#[derive(Clone, Debug, Default)]
pub struct CraftMenu {
    pub tab: usize,
    /// The picked row (an index into the rows the tab shows).
    pub sel: usize,
    /// The first row in view.
    top: usize,
    /// The search box's text, and whether it has the keyboard.
    pub query: String,
    pub searching: bool,
    /// Show only what you can make now.
    pub ready_only: bool,
    /// Frames counted while the menu is up, and the last row clicked (for double-clicks).
    frame: u32,
    last_click: Option<(usize, u32)>,
    /// Where the pointer was this frame, in screen pixels (for what it's over).
    pub hover: Option<(i32, i32)>,
}

/// What the menu wants done after a frame's input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CraftAction {
    None,
    Close,
    /// Make recipe `k`; five in a row if `more`.
    Make {
        k: usize,
        more: bool,
    },
    /// The head slot was clicked: put the headdress on or take it off.
    Headdress,
}

// --- layout (screen pixels), shared by drawing and clicking: the right-hand column of the
// inventory screen (`inventory.rs` draws the other two)
const PX: i32 = RX;
const PY: i32 = TOP;
const PW: i32 = RW;
const PH: i32 = COL_H;
const TAB_Y: i32 = PY + 31;
const TAB_GAP: i32 = 3;
const TAB_W: i32 = (PW - 12 - (TABS as i32 - 1) * TAB_GAP) / TABS as i32;
const TAB_H: i32 = 13;
const SEARCH_X: i32 = PX + 6;
const SEARCH_Y: i32 = TAB_Y + TAB_H + 4;
const READY_W: i32 = 74;
const LIST_X: i32 = PX + 6;
const LIST_Y: i32 = SEARCH_Y + TAB_H + 6;
const LIST_W: i32 = PW - 12;
const ROW_H: i32 = 20;
const LIST_ROWS: usize = 6;
const DETAIL_X: i32 = LIST_X;
const DETAIL_Y: i32 = LIST_Y + ROW_H * LIST_ROWS as i32 + 6;
const DETAIL_W: i32 = LIST_W;
const BTN_Y: i32 = PY + PH - 20;
const BTN_H: i32 = 14;

/// A tab's left edge.
fn tab_x(t: usize) -> i32 {
    PX + 6 + t as i32 * (TAB_W + TAB_GAP)
}

/// A tab's short name, to fit its width.
fn tab_name(t: usize) -> &'static str {
    match tab_station(t) {
        None => "All",
        Some(Station::Hand) => "Hand",
        Some(s) => s.name(),
    }
}

/// One line of the list: a heading over a run of rows of one kind, or a recipe row.
#[derive(Clone, Debug)]
enum Line {
    Heading(&'static str, usize),
    Row(usize),
}

fn in_rect(p: (i32, i32), x: i32, y: i32, w: i32, h: i32) -> bool {
    p.0 >= x && p.0 < x + w && p.1 >= y && p.1 < y + h
}

impl CraftMenu {
    /// Open it: on the tab of the station you stand at, if any, else on everything in reach.
    pub fn open(&mut self, at_station: Option<Station>) {
        self.tab = at_station.map(tab_of).unwrap_or(0);
        self.sel = 0;
        self.top = 0;
        self.query.clear();
        self.searching = false;
        self.last_click = None;
    }

    fn lines(rows: &[(usize, CraftStatus)]) -> Vec<Line> {
        let mut out = Vec::new();
        for (r, (_, s)) in rows.iter().enumerate() {
            if r == 0 || rows[r - 1].1.rank() != s.rank() {
                let n = rows.iter().filter(|(_, t)| t.rank() == s.rank()).count();
                out.push(Line::Heading(s.heading(), n));
            }
            out.push(Line::Row(r));
        }
        out
    }

    /// Keep the picked row in view.
    fn scroll_to_sel(&mut self, lines: &[Line]) {
        let at = lines.iter().position(|l| matches!(l, Line::Row(r) if *r == self.sel)).unwrap_or(0);
        // show the heading over the first row of a run too
        let want_top = if at > 0 && matches!(lines[at - 1], Line::Heading(..)) { at - 1 } else { at };
        if want_top < self.top {
            self.top = want_top;
        }
        if at >= self.top + LIST_ROWS {
            self.top = at + 1 - LIST_ROWS;
        }
        self.top = self.top.min(lines.len().saturating_sub(LIST_ROWS));
    }

    fn set_tab(&mut self, tab: usize) {
        if tab != self.tab {
            self.tab = tab;
            self.sel = 0;
            self.top = 0;
        }
    }

    /// A frame's keys and clicks. `rows` are the rows the current tab shows (before this
    /// frame's input), `ready(k)` whether recipe `k` can be made now.
    pub fn input(&mut self, inp: &Input, rows: &[(usize, CraftStatus)]) -> CraftAction {
        self.frame = self.frame.wrapping_add(1);
        let n = rows.len();
        self.sel = self.sel.min(n.saturating_sub(1));
        let make = |k: usize, more: bool| CraftAction::Make { k, more };
        let picked = rows.get(self.sel).map(|r| r.0);
        let ptr = inp.pointer().map(|(fx, fy)| ((fx * SCREEN_W as f32) as i32, (fy * SCREEN_H as f32) as i32));
        self.hover = ptr;

        // --- the search box has the keyboard: type to filter, arrows still pick
        if self.searching {
            let before = self.query.clone();
            for &c in inp.typed() {
                if self.query.chars().count() < 24 {
                    self.query.push(c);
                }
            }
            if inp.pressed_rep(Key::Backspace) {
                self.query.pop();
            }
            if inp.pressed(Key::Escape) {
                self.query.clear();
                self.searching = false;
            } else if inp.pressed(Key::Enter) || inp.pressed(Key::Tab) {
                self.searching = false;
            }
            if self.query != before {
                self.sel = 0;
                self.top = 0;
            }
            if inp.pressed_rep(Key::Up) && n > 0 {
                self.sel = (self.sel + n - 1) % n;
            } else if inp.pressed_rep(Key::Down) && n > 0 {
                self.sel = (self.sel + 1) % n;
            }
        } else {
            let shift = inp.down(Key::Shift);
            if inp.pressed(Key::Escape) {
                if !self.query.is_empty() {
                    self.query.clear();
                    self.sel = 0;
                    self.top = 0;
                } else {
                    return CraftAction::Close;
                }
            } else if inp.pressed(Key::K) {
                return CraftAction::Close;
            } else if inp.pressed_rep(Key::Up) || inp.pressed_rep(Key::W) {
                if n > 0 {
                    self.sel = (self.sel + n - 1) % n;
                }
            } else if inp.pressed_rep(Key::Down) || inp.pressed_rep(Key::S) {
                if n > 0 {
                    self.sel = (self.sel + 1) % n;
                }
            } else if inp.pressed_rep(Key::PageUp) {
                self.sel = self.sel.saturating_sub(LIST_ROWS - 2);
            } else if inp.pressed_rep(Key::PageDown) {
                self.sel = (self.sel + LIST_ROWS - 2).min(n.saturating_sub(1));
            } else if inp.pressed_rep(Key::Left) || inp.pressed_rep(Key::A) || (inp.pressed(Key::Tab) && shift) {
                self.set_tab((self.tab + TABS - 1) % TABS);
            } else if inp.pressed_rep(Key::Right) || inp.pressed_rep(Key::D) || inp.pressed(Key::Tab) {
                self.set_tab((self.tab + 1) % TABS);
            } else if inp.pressed(Key::F) {
                self.searching = true;
            } else if inp.pressed(Key::R) {
                self.ready_only = !self.ready_only;
                self.sel = 0;
                self.top = 0;
            } else if inp.pressed(Key::Enter) || inp.pressed(Key::E) {
                if let Some(k) = picked {
                    return make(k, shift);
                }
            } else {
                let nums = [Key::K1, Key::K2, Key::K3, Key::K4, Key::K5];
                if let Some(t) = nums.iter().take(TABS).position(|&k| inp.pressed(k)) {
                    self.set_tab(t);
                }
            }
        }

        // --- the mouse: wheel picks, a click on a tab, a row, the search box or a button
        let wheel = inp.scroll();
        let over_list = ptr.is_none_or(|p| p.0 >= PX);
        if wheel != 0.0 && n > 0 && over_list {
            if wheel > 0.0 {
                self.sel = self.sel.saturating_sub(1);
            } else {
                self.sel = (self.sel + 1).min(n - 1);
            }
        }
        if let (Some(p), true) = (ptr, inp.button_pressed(MouseButton::Left)) {
            if equip_at(p) == Some(0) {
                return CraftAction::Headdress;
            }
            for t in 0..TABS {
                if in_rect(p, tab_x(t), TAB_Y, TAB_W, TAB_H) {
                    self.set_tab(t);
                    self.searching = false;
                    return CraftAction::None;
                }
            }
            let search_w = PX + PW - 6 - READY_W - 4 - SEARCH_X;
            if in_rect(p, SEARCH_X, SEARCH_Y, search_w, TAB_H) {
                self.searching = true;
                return CraftAction::None;
            }
            if in_rect(p, PX + PW - 6 - READY_W, SEARCH_Y, READY_W, TAB_H) {
                self.ready_only = !self.ready_only;
                self.sel = 0;
                self.top = 0;
                return CraftAction::None;
            }
            self.searching = false;
            let lines = Self::lines(rows);
            if in_rect(p, LIST_X, LIST_Y, LIST_W, ROW_H * LIST_ROWS as i32) {
                let li = self.top + ((p.1 - LIST_Y) / ROW_H) as usize;
                if let Some(Line::Row(r)) = lines.get(li) {
                    let r = *r;
                    let double = self.last_click.is_some_and(|(lr, f)| lr == r && self.frame.wrapping_sub(f) < 25);
                    self.sel = r;
                    self.last_click = Some((r, self.frame));
                    if double {
                        self.last_click = None;
                        return make(rows[r].0, false);
                    }
                }
                return CraftAction::None;
            }
            if let Some(k) = picked {
                let bw = (DETAIL_W - 8) / 2;
                if in_rect(p, DETAIL_X, BTN_Y, bw, BTN_H) {
                    return make(k, false);
                }
                if in_rect(p, DETAIL_X + bw + 8, BTN_Y, bw, BTN_H) {
                    return make(k, true);
                }
            }
        }
        CraftAction::None
    }
}

impl Game {
    /// Open the craft menu where you stand: on the station's own tab if you're at one.
    pub(super) fn open_craft(&mut self) {
        let at = self.craft_at();
        let st = match (at.island, at.pos) {
            (Some(isl), Some(p)) => self.world.site_near(isl, p).map(|i| self.world.workshops.sites[i].station),
            _ => None,
        };
        self.craft.open(st);
        self.craft_open = true;
    }

    /// The craft menu's rows from where you stand, for its current tab, search and filter.
    pub(super) fn craft_rows_now(&self, at: &CraftAt) -> Vec<(usize, CraftStatus)> {
        self.world.craft_rows(at, tab_station(self.craft.tab), &self.craft.query, self.craft.ready_only)
    }

    /// The craft menu's keys and clicks, while it's up.
    pub(super) fn craft_input(&mut self, inp: &Input) {
        let at = self.craft_at();
        let rows = self.craft_rows_now(&at);
        let act = self.craft.input(inp, &rows);
        let rows = self.craft_rows_now(&at);
        self.craft.sel = self.craft.sel.min(rows.len().saturating_sub(1));
        self.craft.scroll_to_sel(&CraftMenu::lines(&rows));
        match act {
            CraftAction::None => {}
            CraftAction::Close => self.craft_open = false,
            CraftAction::Headdress => match self.world.toggle_headdress() {
                Ok(m) => self.say(m, MsgKind::Info),
                Err(_) => self.say("Nothing to wear on your head yet", MsgKind::Info),
            },
            CraftAction::Make { k, more } => {
                let c = &CRAFTS[k];
                match self.world.craft_refuse(k, &at) {
                    None => {
                        self.crafting = Some((k, c.ticks));
                        // Shift: keep at it, five in a row (while you have the makings)
                        self.craft_more = if more && matches!(c.make, Make::Thing(..) | Make::Arrows(_)) { 4 } else { 0 };
                        self.craft_open = false;
                        let at_st = if c.at == Station::Hand { String::new() } else { format!(" at the {}", c.at.name().to_lowercase()) };
                        let times = if self.craft_more > 0 { " (five in a row)" } else { "" };
                        self.say(format!("You set to making {}{}{}...", make_name(c.make), at_st, times), MsgKind::Info);
                    }
                    Some(why) => self.say(why, MsgKind::Warn),
                }
            }
        }
    }

    /// The inventory screen: the captain and their gear on the left, the pack and the tools
    /// at hand in the middle, and on the right the craft menu (tabs, search and filter, the
    /// rows with ready ones first, and the picked recipe in full under them).
    pub(super) fn draw_craft(&self, cv: &mut Canvas) {
        let at = self.craft_at();
        let rows = self.craft_rows_now(&at);
        let lines = CraftMenu::lines(&rows);
        let m = &self.craft;
        let sel = m.sel.min(rows.len().saturating_sub(1));
        let near = self.world.stations_at(&at);
        let crown = at.hub.is_some() || at.island.zip(at.pos).is_some_and(|(i, p)| self.world.crown_land(i, p));
        self.draw_inventory_cols(cv, m.hover);
        crate::render::hud::panel_a(cv, PX, PY, PW, PH, 0.96);

        // --- title, and what the tab's station means for you here
        cv.text(PX + 6, PY + 6, "CRAFTING", GOLD);
        if crown {
            let c = "Crown waters: starter tier";
            cv.text(PX + PW - 6 - font::width(c), PY + 6, c, CYAN);
        }
        let info = match tab_station(m.tab) {
            None => {
                let stations: Vec<&str> = near.iter().filter(|&&s| s != Station::Hand).map(|s| s.name()).collect();
                if stations.is_empty() {
                    "In reach: by hand only".to_string()
                } else {
                    format!("In reach: by hand + {}", stations.join(", "))
                }
            }
            Some(st) => station_line(&self.world, st, near.contains(&st)),
        };
        cv.text(PX + 6, PY + 18, &fit(&info, ((PW - 12) / font::ADVANCE) as usize), 0x6a8a9a);

        // --- tabs, each with how many you can make there now
        for t in 0..TABS {
            let x = tab_x(t);
            let st = tab_station(t);
            let reach = st.is_none_or(|s| near.contains(&s));
            let ready = self.world.craft_rows(&at, st, "", true).len();
            let on = t == m.tab;
            cv.fill_rect(x, TAB_Y, TAB_W, TAB_H, if on { 0x3a4a52 } else { 0x16222a });
            cv.rect(x, TAB_Y, TAB_W, TAB_H, if on { GOLD } else { 0x3a3428 });
            let r = if ready > 0 { ready.to_string() } else { String::new() };
            let room = ((TAB_W - 4 - font::width(&r) - if r.is_empty() { 0 } else { 3 }) / font::ADVANCE) as usize;
            let name = tab_name(t);
            let name = if name.chars().count() > room { name.chars().take(room).collect::<String>() } else { name.to_string() };
            cv.text(
                x + 2,
                TAB_Y + 3,
                &name,
                if on {
                    GOLD
                } else if reach {
                    INK
                } else {
                    DIM
                },
            );
            if !r.is_empty() {
                cv.text(x + TAB_W - 2 - font::width(&r), TAB_Y + 3, &r, GREEN);
            }
        }
        // --- the search box and the ready-only switch
        let search_w = PX + PW - 6 - READY_W - 4 - SEARCH_X;
        cv.fill_rect(SEARCH_X, SEARCH_Y, search_w, TAB_H, if m.searching { 0x24343c } else { 0x101a20 });
        cv.rect(SEARCH_X, SEARCH_Y, search_w, TAB_H, if m.searching { GOLD } else { 0x3a3428 });
        let caret = if m.searching && (m.frame / 20).is_multiple_of(2) { "_" } else { "" };
        let (stext, scol) = if m.query.is_empty() && !m.searching { ("[F] find...".to_string(), DIM) } else { (format!("{}{}", m.query, caret), INK) };
        cv.text(SEARCH_X + 4, SEARCH_Y + 3, &fit(&stext, ((search_w - 8) / font::ADVANCE) as usize), scol);
        let rx = PX + PW - 6 - READY_W;
        cv.fill_rect(rx, SEARCH_Y, READY_W, TAB_H, 0x101a20);
        cv.rect(rx, SEARCH_Y, READY_W, TAB_H, if m.ready_only { GREEN } else { 0x3a3428 });
        cv.text(rx + 4, SEARCH_Y + 3, &format!("{} ready [R]", if m.ready_only { '☑' } else { '□' }), if m.ready_only { GREEN } else { DIM });

        // --- the rows
        cv.fill_rect(LIST_X, LIST_Y - 2, LIST_W, ROW_H * LIST_ROWS as i32 + 2, 0x0a1218);
        if rows.is_empty() {
            let why = if !m.query.is_empty() {
                format!("Nothing matches \"{}\" [Esc] clears", m.query)
            } else if m.ready_only {
                "Nothing you can make now [R] shows all".to_string()
            } else {
                "Nothing to make here".to_string()
            };
            cv.text(LIST_X + 6, LIST_Y + 4, &fit(&why, ((LIST_W - 12) / font::ADVANCE) as usize), DIM);
        }
        let top = m.top.min(lines.len().saturating_sub(LIST_ROWS));
        for (li, line) in lines.iter().enumerate().skip(top).take(LIST_ROWS) {
            let y = LIST_Y + (li - top) as i32 * ROW_H;
            match line {
                Line::Heading(h, n) => {
                    let col = if *h == CraftStatus::Ready.heading() {
                        GREEN
                    } else if *h == CraftStatus::Missing.heading() {
                        GOLD
                    } else {
                        DIM
                    };
                    let t = format!("{} ({})", h, n);
                    cv.text(LIST_X + 4, y + 8, &t, col);
                    let lx = LIST_X + 10 + font::width(&t);
                    cv.fill_rect(lx, y + 11, LIST_X + LIST_W - 6 - lx, 1, 0x2a3a44);
                }
                Line::Row(r) => {
                    let (k, st) = &rows[*r];
                    let c = &CRAFTS[*k];
                    let hot = m.hover.is_some_and(|p| in_rect(p, LIST_X, y, LIST_W, ROW_H));
                    if *r == sel {
                        cv.fill_rect(LIST_X + 1, y, LIST_W - 2, ROW_H - 1, 0x2c3a40);
                        cv.rect(LIST_X + 1, y, LIST_W - 2, ROW_H - 1, 0x6a8a9a);
                    } else if hot {
                        cv.rect(LIST_X + 1, y, LIST_W - 2, ROW_H - 1, 0x3a4a52);
                    }
                    // a tick for what you can make now, a lock for what you can't yet
                    let (mark, mark_col) = match st {
                        CraftStatus::Ready => ("■", GREEN),
                        CraftStatus::Missing => ("□", 0xd08a7a),
                        _ => ("·", DIM),
                    };
                    cv.text(LIST_X + 4, y + 3, mark, mark_col);
                    let name_col = match st {
                        CraftStatus::Ready => INK,
                        CraftStatus::Missing => 0xd8cfb8,
                        _ => DIM,
                    };
                    // the station, on the right, when the tab mixes them
                    let station = (m.tab == 0 && near.len() > 1).then(|| c.at.name());
                    let room = (LIST_W - 18 - station.map(|s| font::width(s) + 6).unwrap_or(0)) / font::ADVANCE;
                    cv.text(LIST_X + 12, y + 3, &fit(c.name, room as usize), name_col);
                    if let Some(s) = station {
                        cv.text(LIST_X + LIST_W - 6 - font::width(s), y + 3, s, 0x6a8a9a);
                    }
                    // under it: the makings, have/need, or why it's shut
                    let under = match st {
                        CraftStatus::Ready | CraftStatus::Missing => {
                            let parts: Vec<String> = c
                                .cost
                                .iter()
                                .map(|&(t, n)| format!("{}/{} {}", self.world.gear_have(t, &at).min(n as u32), n, t.name().to_lowercase()))
                                .collect();
                            parts.join("  ")
                        }
                        CraftStatus::Blocked(why) | CraftStatus::Locked(why) => why.clone(),
                        CraftStatus::Capped(_) => format!("only at a {} of your own, out of Crown waters", c.at.name().to_lowercase()),
                        CraftStatus::Away => format!("stand at a {}", c.at.name().to_lowercase()),
                    };
                    let col = match st {
                        CraftStatus::Ready => GREEN,
                        CraftStatus::Missing => 0xd08a7a,
                        CraftStatus::Locked(_) | CraftStatus::Capped(_) => 0xc09070,
                        _ => DIM,
                    };
                    cv.text(LIST_X + 12, y + 11, &fit(&under, ((LIST_W - 18) / font::ADVANCE) as usize), col);
                }
            }
        }
        // a scroll bar when there's more than shows
        if lines.len() > LIST_ROWS {
            let h = ROW_H * LIST_ROWS as i32;
            let bh = (h * LIST_ROWS as i32 / lines.len() as i32).max(8);
            let by = LIST_Y + (h - bh) * top as i32 / (lines.len() - LIST_ROWS) as i32;
            cv.fill_rect(LIST_X + LIST_W - 2, by, 2, bh, 0x6a8a9a);
        }

        // --- the picked recipe in full, under the list
        cv.fill_rect(DETAIL_X, DETAIL_Y - 3, DETAIL_W, 1, 0x2a3a44);
        match rows.get(sel) {
            Some((k, st)) => self.draw_craft_detail(cv, *k, st, &at),
            None => {
                cv.text(DETAIL_X, DETAIL_Y + 2, "Pick a recipe to see what it takes.", DIM);
            }
        }

        // --- the keys, under all three columns
        let keys = if m.searching {
            "type to search · [Up/Down] pick · [Enter] done · [Esc] clear"
        } else {
            "[W/S] pick  [A/D] [1-5] station  [Enter] make  [Shift] x5  [F] find  [R] ready  [K/Esc] close · or click"
        };
        let kw = font::width(keys).min(SCREEN_W - 12);
        cv.text((SCREEN_W - kw) / 2, TOP + COL_H + 6, &fit(keys, ((SCREEN_W - 12) / font::ADVANCE) as usize), DIM);
    }

    fn draw_craft_detail(&self, cv: &mut Canvas, k: usize, st: &CraftStatus, at: &CraftAt) {
        let c = &CRAFTS[k];
        let (x, w) = (DETAIL_X, DETAIL_W);
        let cols = (w / font::ADVANCE) as usize;
        let mut y = DETAIL_Y;
        cv.text(x, y, &fit(c.name, cols), GOLD);
        let tier = if c.crown { "starter tier" } else { "own station only" };
        cv.text(x + w - font::width(tier), y, tier, if c.crown { DIM } else { 0xc09070 });
        y += 10;
        let mut req = match c.at.skill() {
            Some(sk) => {
                let have = self.world.captain.skills.level(sk);
                format!("{} · {} {} (you {})", c.at.name(), sk.name(), c.skill.max(1), have)
            }
            None => "By hand, anywhere ashore".to_string(),
        };
        if c.level > 1 {
            req = format!("{} · captain lv {}", req, c.level);
        }
        cv.text(x, y, &fit(&req, cols), 0x6a8a9a);
        y += 9;
        cv.text(x, y, &fit(c.what, cols), INK);
        y += 12;
        cv.text(x, y, "NEEDS", DIM);
        cv.text(x + 84, y, "HAVE", DIM);
        cv.text(x + 120, y, "FROM", DIM);
        y += 9;
        for &(t, n) in c.cost {
            let have = self.world.gear_have(t, at);
            let ok = have >= n as u32;
            cv.text(x, y, &fit(&format!("{} {}", n, t.name().to_lowercase()), 13), if ok { INK } else { 0xd08a7a });
            cv.text(x + 84, y, &format!("{}{}", if ok { '■' } else { '□' }, have), if ok { GREEN } else { RED });
            let from = self.world.craft_sources(t, at);
            let line = if from.is_empty() {
                match t {
                    Thing::Goods(_) if !self.world.craft_stores(at).any() => "none (hold/storage not in reach)".to_string(),
                    _ => "none".to_string(),
                }
            } else {
                from.iter().map(|(s, n)| format!("{} {}", s.name(), n)).collect::<Vec<_>>().join(" · ")
            };
            cv.text(x + 120, y, &fit(&line, ((w - 120) / font::ADVANCE) as usize), DIM);
            y += 9;
        }
        if let Make::Bag(b) = c.make {
            if let Some(from) = b.from() {
                let ok = self.world.captain.pack.bag == Some(from);
                cv.text(x, y, &fit(&format!("your {}", from.name().to_lowercase()), 17), if ok { INK } else { 0xd08a7a });
                cv.text(x + 120, y, if ok { "worn" } else { "make it first" }, DIM);
                y += 9;
            }
        }
        y += 3;
        cv.text(x, y, &fit(&format!("MAKES {} -> {}", make_name(c.make), self.world.craft_output_to(k, at)), cols), INK);
        y += 10;
        // --- why not, or go (with the time it takes and what it teaches)
        let xp = match c.at.skill() {
            Some(sk) => format!("{} xp", sk.name()),
            None => "captain's xp".to_string(),
        };
        let (msg, col) = match st {
            CraftStatus::Ready => (format!("Ready · {:.1} s · +{} {}", c.ticks as f32 * TICK_SECS, c.exp, xp), GREEN),
            CraftStatus::Away => (format!("Made at a {}: walk up to one and press E.", c.at.name().to_lowercase()), DIM),
            _ => (self.world.craft_refuse(k, at).unwrap_or_default(), 0xd08a7a),
        };
        for l in wrap(&msg, cols).into_iter().take(3) {
            if y + 8 > BTN_Y - 1 {
                break;
            }
            cv.text(x, y, &l, col);
            y += 9;
        }
        // --- the buttons
        let ready = *st == CraftStatus::Ready;
        let bw = (w - 8) / 2;
        let many = matches!(c.make, Make::Thing(..) | Make::Arrows(_));
        for (b, label, on) in [(0, "[Enter] Make", ready), (1, "[Shift+Enter] x5", ready && many)] {
            let bx = x + b * (bw + 8);
            cv.fill_rect(bx, BTN_Y, bw, BTN_H, if on { 0x2e4a34 } else { 0x16222a });
            cv.rect(bx, BTN_Y, bw, BTN_H, if on { GREEN } else { 0x3a3428 });
            cv.text(bx + (bw - font::width(label)) / 2, BTN_Y + 4, label, if on { INK } else { DIM });
        }
    }
}
