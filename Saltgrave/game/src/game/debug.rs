//! The debug panel (Settings > Debug > Debug menu): a folding panel down the right of the
//! screen in play, worked with the mouse (F3 folds it). The clock, the monsters (called up to
//! come for you, whatever the hour or the water), pirates, teleporting by the chart, god mode,
//! goods and gear, the weather, and a chart that shows every ship and monster. The world-side
//! tools are in `debug_tools.rs`.

use super::*;

/// The weather the panel can bring down on you.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Weather {
    StormHere,
    StormAway,
    Calm,
    Whirlpool,
    Squall,
    RogueWave,
}

impl Game {
    /// Bring weather down on you now.
    pub(super) fn weather_action(&mut self, d: Weather) {
        let Some(p) = self.world.player_ship().map(|s| s.center()) else {
            self.say("You need to be at sea for that", MsgKind::Warn);
            return;
        };
        match d {
            Weather::StormHere => {
                self.world.bring_storm_to(p);
                let wind = self.world.sea.wind;
                let f = self.world.sea.force.max(10.0);
                self.world.sea.set_weather(f, wind);
                self.say("The storm is on you.", MsgKind::Bad);
            }
            Weather::StormAway => {
                self.world.clear_storm();
                let wind = self.world.sea.wind;
                self.world.sea.set_weather(4.0, wind);
                self.say("The storm blows itself out over the horizon.", MsgKind::Good);
            }
            Weather::Calm => {
                self.world.clear_storm();
                let wind = self.world.sea.wind;
                self.world.sea.set_weather(1.5, wind);
                self.say("The wind dies away. The sea lies flat and still.", MsgKind::Info);
            }
            Weather::Whirlpool => {
                if !self.world.spawn_whirlpool_near(p, 13.0, 20.0) {
                    self.say("No room for a whirlpool here: it needs open water, clear of land and Crown waters.", MsgKind::Warn);
                }
            }
            Weather::Squall => self.world.spawn_squall_toward(p),
            Weather::RogueWave => self.world.spawn_rogue_toward(p),
        }
    }
}

/// The monsters the panel can call up and send away: every row of `monsters::MONSTERS`.
pub(super) type Beast = crate::monsters::MonsterKind;

/// What a click on the debug panel does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Tool {
    /// Fold the panel down to its title bar, or open it again.
    Fold,
    /// Wind the clock on to this hour.
    Hour(f32),
    /// An hour on.
    PlusHour,
    Summon(Beast),
    Banish(Beast),
    Pirates,
    /// A privateer warship off your bow: at peace, or her company at war with you.
    Privateer {
        hunt: bool,
    },
    /// The next click on the chart moves your ship there.
    Teleport,
    God,
    Resupply,
    PrevGoods,
    NextGoods,
    GiveGoods,
    PrevGear,
    NextGear,
    GiveGear,
    /// The chart shows every ship and monster, seen or not.
    RevealChart,
    /// Weather brought down on you now.
    Weather(Weather),
}

/// The debug panel's own state (client only, not saved).
#[derive(Clone, Debug)]
pub(super) struct DebugPanel {
    /// Folded down to its title bar.
    pub folded: bool,
    /// The next click on the chart moves your ship there.
    pub teleport: bool,
    /// The chart shows everything while the debug menu is on.
    pub reveal: bool,
    goods: usize,
    gear: usize,
    /// The button under the pointer (drawn lit).
    hover: Option<Tool>,
}

impl Default for DebugPanel {
    fn default() -> Self {
        DebugPanel { folded: false, teleport: false, reveal: true, goods: 0, gear: 0, hover: None }
    }
}

/// A clickable box on the panel.
struct Button {
    x: i32,
    y: i32,
    w: i32,
    label: String,
    tool: Tool,
    /// A toggle's state (drawn green when on).
    on: Option<bool>,
}

/// A line of text on the panel.
struct Line {
    x: i32,
    y: i32,
    text: String,
    color: Color,
}

const PANEL_W: i32 = 328;
/// The left column (the clock and the monsters); the right one takes the rest.
const COL_W: i32 = 146;
const ROW_H: i32 = 11;
const GOODS_LOT: u32 = 20;

impl Game {
    /// Where the panel sits: the right of the screen, under the minimap and the ship's notes
    /// and over the prompts, in two columns so it stays out of the way of both.
    /// On foot it steps up and left, clear of the pack in the corner and the messages.
    fn debug_panel_origin(&self) -> (i32, i32) {
        if self.walker.is_some() {
            // (clear of the courier and hold lines under the minimap, and of the pack)
            (SCREEN_W - PANEL_W - 112, 150)
        } else {
            (SCREEN_W - PANEL_W - 4, 198)
        }
    }

    /// Lay the panel out: its buttons and text, and how tall it is.
    fn debug_layout(&self) -> (Vec<Button>, Vec<Line>, i32) {
        let (x0, y0) = self.debug_panel_origin();
        let mut b = Vec::new();
        let mut l = Vec::new();
        let w = &self.world;
        let p = &self.dbg;
        let fold = if p.folded { "+" } else { "-" };
        b.push(Button { x: x0 + PANEL_W - 16, y: y0 + 2, w: 13, label: fold.into(), tool: Tool::Fold, on: None });
        l.push(Line { x: x0 + 6, y: y0 + 4, text: "DEBUG  [F3] fold".into(), color: GOLD });
        if p.folded {
            return (b, l, 16);
        }
        let head = |l: &mut Vec<Line>, x: i32, y: &mut i32, t: String| {
            l.push(Line { x, y: *y + 1, text: t, color: 0xc8a050 });
            *y += ROW_H;
        };
        // a row of buttons, each as wide as its label
        let row = |b: &mut Vec<Button>, x: i32, y: &mut i32, items: &[(&str, Tool, Option<bool>)]| {
            let mut x = x;
            for (label, tool, on) in items {
                let bw = font::width(label) + 6;
                b.push(Button { x, y: *y, w: bw, label: label.to_string(), tool: *tool, on: *on });
                x += bw + 2;
            }
            *y += ROW_H;
        };

        // left: the clock and the monsters
        let (xl, mut y) = (x0 + 5, y0 + 17);
        let hour = w.hour();
        let (hh, mm) = (hour.floor() as u32, (hour.fract() * 60.0) as u32);
        b.push(Button { x: xl + COL_W - 26, y, w: font::width("+1h") + 6, label: "+1h".into(), tool: Tool::PlusHour, on: None });
        head(&mut l, xl, &mut y, format!("TIME {:02}:{:02} {}", hh, mm, crate::clock::watch_name(hour)));
        row(
            &mut b,
            xl,
            &mut y,
            &[("Dawn", Tool::Hour(6.0), None), ("Noon", Tool::Hour(12.0), None), ("Dusk", Tool::Hour(19.5), None), ("Night", Tool::Hour(23.5), None)],
        );
        head(&mut l, xl, &mut y, "MONSTERS".into());
        for d in &crate::monsters::MONSTERS {
            let (m, name) = (d.kind, d.name);
            let up = self.beast_up(m);
            l.push(Line { x: xl, y: y + 2, text: name.into(), color: if up { RED } else { INK } });
            let mut x = xl + 66;
            for (label, tool) in [("Call", Tool::Summon(m)), ("Away", Tool::Banish(m))] {
                let bw = font::width(label) + 6;
                b.push(Button { x, y, w: bw, label: label.into(), tool, on: None });
                x += bw + 2;
            }
            if up {
                l.push(Line { x: x + 1, y: y + 2, text: "up".into(), color: RED });
            }
            y += ROW_H;
        }
        let left_end = y;

        // right: ships, travel, you, the weather and the chart
        let (xr, mut y) = (x0 + COL_W + 6, y0 + 17);
        row(&mut b, xr, &mut y, &[("Pirates near me", Tool::Pirates, None), ("Privateer", Tool::Privateer { hunt: false }, None)]);
        row(&mut b, xr, &mut y, &[("Privateer hunting me", Tool::Privateer { hunt: true }, None)]);
        row(&mut b, xr, &mut y, &[("Teleport: click the chart", Tool::Teleport, Some(p.teleport))]);
        row(&mut b, xr, &mut y, &[("God mode", Tool::God, Some(w.god_mode)), ("Repair + stores", Tool::Resupply, None)]);
        let goods = crate::items::ALL_ITEMS[p.goods % crate::items::ALL_ITEMS.len()];
        let lot = format!("+{} {}", GOODS_LOT, goods.name());
        row(&mut b, xr, &mut y, &[("<", Tool::PrevGoods, None), (">", Tool::NextGoods, None), (lot.as_str(), Tool::GiveGoods, None)]);
        let gear = crate::debug_tools::PACK_GEAR[p.gear % crate::debug_tools::PACK_GEAR.len()];
        let give = format!("{} to pack", gear.name());
        row(&mut b, xr, &mut y, &[("<", Tool::PrevGear, None), (">", Tool::NextGear, None), (give.as_str(), Tool::GiveGear, None)]);
        use Weather as D;
        row(
            &mut b,
            xr,
            &mut y,
            &[("Storm", Tool::Weather(D::StormHere), None), ("Storm off", Tool::Weather(D::StormAway), None), ("Calm", Tool::Weather(D::Calm), None)],
        );
        row(
            &mut b,
            xr,
            &mut y,
            &[("Whirlpool", Tool::Weather(D::Whirlpool), None), ("Squall", Tool::Weather(D::Squall), None), ("Rogue wave", Tool::Weather(D::RogueWave), None)],
        );
        row(&mut b, xr, &mut y, &[("Chart shows everything", Tool::RevealChart, Some(p.reveal))]);
        (b, l, left_end.max(y) - y0 + 3)
    }

    fn beast_up(&self, m: Beast) -> bool {
        (m.def().up)(&self.world)
    }

    /// Whether the debug panel shows now: the setting's on and nothing's open over play.
    pub(super) fn debug_panel_shown(&self) -> bool {
        self.settings.debug_menu && !self.menu_open()
    }

    /// F3 folds the panel; a click on one of its buttons uses it. (Nothing else in play takes
    /// a left click, so the panel needn't hide it from anything.)
    pub(super) fn debug_panel_input(&mut self, inp: &Input) {
        // teleporting lasts as long as the chart it opened stays open
        if !self.settings.debug_menu || self.overlay != Overlay::Map {
            self.dbg.teleport = false;
        }
        if !self.settings.debug_menu {
            return;
        }
        if self.overlay == Overlay::None && inp.pressed(Key::F3) {
            self.dbg.folded = !self.dbg.folded;
        }
        if !self.debug_panel_shown() {
            self.dbg.hover = None;
            return;
        }
        let (buttons, _, _) = self.debug_layout();
        let ptr = inp.pointer_at(SCREEN_W, SCREEN_H);
        self.dbg.hover = ptr.and_then(|(mx, my)| buttons.iter().find(|b| mx >= b.x && mx < b.x + b.w && my >= b.y && my < b.y + ROW_H - 1).map(|b| b.tool));
        if inp.button_pressed(MouseButton::Left) {
            if let Some(t) = self.dbg.hover {
                self.debug_tool(t);
            }
        }
    }

    /// Do what a panel button says.
    pub(super) fn debug_tool(&mut self, t: Tool) {
        let say = |g: &mut Game, r: Result<String, String>| match r {
            Ok(m) if !m.is_empty() => g.say(m, MsgKind::Info),
            Ok(_) => {}
            Err(e) => g.say(e, MsgKind::Warn),
        };
        match t {
            Tool::Fold => self.dbg.folded = !self.dbg.folded,
            Tool::Hour(h) => {
                self.world.skip_to_hour(h);
                self.say(format!("The clock winds on to {}.", crate::clock::watch_name(h).to_lowercase()), MsgKind::Info);
            }
            Tool::PlusHour => {
                let h = (self.world.hour() + 1.0).rem_euclid(24.0);
                self.world.skip_to_hour(h);
            }
            Tool::Summon(m) => self.debug_summon(m),
            Tool::Banish(m) => {
                let gone = (m.def().summon.banish)(&mut self.world);
                if !gone {
                    self.say("It isn't up.", MsgKind::Info);
                }
            }
            Tool::Pirates => {
                let r = self.world.debug_pirates_near_you();
                say(self, r);
            }
            Tool::Privateer { hunt } => {
                let r = self.world.debug_privateer_near_you(hunt);
                say(self, r);
            }
            Tool::Teleport => {
                self.dbg.teleport = !self.dbg.teleport;
                if self.dbg.teleport {
                    self.overlay = Overlay::Map;
                }
            }
            Tool::God => {
                self.world.god_mode = !self.world.god_mode;
                let m = if self.world.god_mode { "God mode: nothing can hurt you or your ship." } else { "God mode off: you're mortal again." };
                self.say(m, MsgKind::Info);
            }
            Tool::Resupply => {
                let r = self.world.debug_resupply();
                say(self, r);
            }
            Tool::PrevGoods => self.dbg.goods = (self.dbg.goods + crate::items::ALL_ITEMS.len() - 1) % crate::items::ALL_ITEMS.len(),
            Tool::NextGoods => self.dbg.goods = (self.dbg.goods + 1) % crate::items::ALL_ITEMS.len(),
            Tool::GiveGoods => {
                let item = crate::items::ALL_ITEMS[self.dbg.goods % crate::items::ALL_ITEMS.len()];
                let r = self.world.debug_give(item, GOODS_LOT);
                say(self, r);
            }
            Tool::PrevGear => self.dbg.gear = (self.dbg.gear + crate::debug_tools::PACK_GEAR.len() - 1) % crate::debug_tools::PACK_GEAR.len(),
            Tool::NextGear => self.dbg.gear = (self.dbg.gear + 1) % crate::debug_tools::PACK_GEAR.len(),
            Tool::GiveGear => {
                let thing = crate::debug_tools::PACK_GEAR[self.dbg.gear % crate::debug_tools::PACK_GEAR.len()];
                let r = self.world.debug_give_pack(thing);
                say(self, r);
            }
            Tool::RevealChart => self.dbg.reveal = !self.dbg.reveal,
            Tool::Weather(d) => self.weather_action(d),
        }
        self.drain_events();
    }

    /// Call a monster up to come for you, doing whatever it takes: the night ones get the clock
    /// wound on to dark, the serpent gets calm water, and none of them mind how deep it is.
    fn debug_summon(&mut self, m: Beast) {
        if self.beast_up(m) {
            self.say("It's already up.", MsgKind::Warn);
            return;
        }
        let pid = self.world.player;
        let how = m.def().summon;
        if how.ashore {
            if !(how.call)(&mut self.world, pid) {
                self.say(how.refused, MsgKind::Warn);
            }
            return;
        }
        if self.world.pstate != PlayerState::Sailing || self.world.player_ship().is_none() {
            self.say("Put to sea first: it comes for your ship.", MsgKind::Warn);
            return;
        }
        if how.night && !self.world.is_night() {
            self.world.skip_to_hour(23.5);
            self.say("Night falls (it only comes in the dark).", MsgKind::Info);
        }
        if how.calm {
            let at = self.world.player_ship().map(|s| s.center()).unwrap();
            if self.world.in_storm(at) || self.world.sea.force_at(at) > 3.0 {
                self.weather_action(Weather::Calm);
            }
        }
        if !(how.call)(&mut self.world, pid) {
            self.say(how.refused, MsgKind::Warn);
            return;
        }
        let here = self.world.player_ship().map(|s| self.world.zone_at(s.center()));
        if matches!(here, Some(Zone::Harbor | Zone::Crown)) && how.shuns_crown {
            self.say("You're in Crown waters: it'll turn back. Teleport out to the Deep to fight it.", MsgKind::Warn);
        }
    }

    /// A click on the chart while teleporting: your ship goes there. True if it was taken.
    pub(super) fn debug_teleport_click(&mut self, at: sg_engine::math::Vec2) -> bool {
        if !(self.settings.debug_menu && self.dbg.teleport) {
            return false;
        }
        self.dbg.teleport = false;
        match self.world.debug_teleport(at) {
            Ok(m) => {
                self.say(m, MsgKind::Good);
                self.overlay = Overlay::None;
            }
            Err(e) => self.say(e, MsgKind::Warn),
        }
        self.drain_events();
        self.walk_sync();
        self.deck_sync();
        true
    }

    /// Draw the panel (when it shows).
    pub(super) fn draw_debug_panel(&self, cv: &mut Canvas) {
        if !self.debug_panel_shown() {
            return;
        }
        let (x0, y0) = self.debug_panel_origin();
        let (buttons, lines, h) = self.debug_layout();
        crate::render::hud::panel_a(cv, x0, y0, PANEL_W, h, 0.9);
        for l in &lines {
            cv.text_sh(l.x, l.y, &l.text, l.color);
        }
        for b in &buttons {
            let lit = self.dbg.hover == Some(b.tool);
            let bg = match b.on {
                Some(true) => 0x2f5a2a,
                _ if lit => 0x5a4a22,
                _ => 0x2a2620,
            };
            cv.blend_rect(b.x, b.y, b.w, ROW_H - 1, bg, 0.95);
            cv.fill_rect(b.x, b.y + ROW_H - 2, b.w, 1, if lit { GOLD } else { 0x4a4232 });
            let col = match b.on {
                Some(true) => GREEN,
                _ if lit => GOLD,
                _ => INK,
            };
            cv.text(b.x + 3, b.y + 2, &b.label, col);
        }
    }

    /// The chart's teleport banner.
    pub(super) fn draw_teleport_hint(&self, cv: &mut Canvas) {
        if self.settings.debug_menu && self.dbg.teleport && self.overlay == Overlay::Map {
            let t = "TELEPORT: click anywhere on the chart to put your ship there   [M] cancel";
            let w = font::width(t) + 12;
            cv.blend_rect(SCREEN_W / 2 - w / 2, 4, w, 13, 0x3a1010, 0.9);
            cv.text_center(SCREEN_W / 2, 7, t, GOLD);
        }
    }
}

impl Game {
    /// The chart shows everything: the debug menu is on and its chart toggle is too.
    pub(super) fn chart_reveals(&self) -> bool {
        self.settings.debug_menu && self.dbg.reveal
    }

    /// On the chart: where the monsters are, and a name tag on every pirate band's flagship.
    /// `to` turns a world point into a point on the chart.
    pub(super) fn draw_chart_debug(&self, cv: &mut Canvas, to: &dyn Fn(sg_engine::Vec2) -> (i32, i32)) {
        let w = &self.world;
        let marks: Vec<(sg_engine::Vec2, &str, Color)> = w.monsters_up().map(|(d, p)| (p, d.chart_tag, d.chart_color)).collect();
        // name tags that would land on one another step down a line, or are left off
        let mut taken: Vec<(i32, i32, i32)> = Vec::new();
        let mut tag = |cv: &mut Canvas, x: i32, y: i32, t: &str, c: Color, shadow: bool| {
            let tw = font::width(t);
            for k in 0..3 {
                let yy = y + k * 8;
                if taken.iter().any(|&(ax, ay, aw)| x < ax + aw && ax < x + tw && (yy - ay).abs() < 8) {
                    continue;
                }
                taken.push((x, yy, tw));
                if shadow {
                    cv.text_sh(x, yy, t, c);
                } else {
                    cv.text(x, yy, t, c);
                }
                return;
            }
        };
        for (at, name, col) in &marks {
            let (x, y) = to(*at);
            // a diamond, so it can't be taken for a ship
            for d in 0..4 {
                cv.fill_rect(x - d, y - 3 + d, 1 + 2 * d, 1, *col);
                cv.fill_rect(x - d, y + 3 - d, 1 + 2 * d, 1, *col);
            }
            tag(cv, x + 5, y - 3, name, *col, true);
        }
        // every privateer company's ships, named in its colours
        for s in w.ships.iter().filter(|s| s.alive && s.faction == crate::ship::Faction::Hunter && s.company != 0) {
            let Some(co) = w.crown.company(s.company) else { continue };
            let (x, y) = to(s.center());
            cv.fill_rect(x - 1, y - 1, 3, 3, co.color);
            tag(cv, x + 4, y - 3, &co.name, co.color | 0x404040, false);
        }
        for b in &w.bands {
            let Some(s) = b.members.first().and_then(|m| w.ship(m.ship)) else { continue };
            if !s.alive {
                continue;
            }
            let (x, y) = to(s.center());
            tag(cv, x + 4, y - 3, &b.name, 0xff9a8a, false);
        }
        // a key, in the side panel's gap above its notes (out past the chart's own clip)
        let (cx, cy, size) = Self::chart_rect();
        crate::render::hud::clip(cv, cx - 10, cy - 26, size + 200, size + 40);
        let (kx, mut ky) = (cx + size + 12, cy + size - 118);
        cv.text_sh(kx, ky, "DEBUG: all shown, <> monster", 0xff9a8a);
        ky += 10;
        for (col, what) in [(RED, "pirates"), (0xffffff, "merchants"), (GOLD, "Crown, hunters"), (0x9ab0ff, "privateers (named)"), (CYAN, "you, your fleet")] {
            cv.fill_rect(kx, ky + 2, 3, 3, col);
            cv.text(kx + 6, ky, what, DIM);
            ky += 9;
        }
    }
}

impl Game {
    /// The middle of the debug panel's button with this label, in HUD pixels, if it's showing
    /// (for tests and screenshot scripts, which click it).
    pub fn debug_button_at(&self, label: &str) -> Option<(i32, i32)> {
        if !self.debug_panel_shown() {
            return None;
        }
        let (buttons, _, _) = self.debug_layout();
        buttons.iter().find(|b| b.label == label).map(|b| (b.x + b.w / 2, b.y + ROW_H / 2))
    }
}
