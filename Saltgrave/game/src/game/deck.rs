//! At sea away from the wheel: walking the deck, the chart table, the anchor, going over the
//! side and climbing back aboard (the rules are in `voyage.rs`; the deck grid in `deck.rs`).

use super::*;
use crate::deck::{self, DeckWalker, Spot};
use crate::voyage::Station;
use sg_engine::math::{v2, Vec2};

/// How fast the chart's cursor moves, in world units a second.
const CURSOR_SPEED: f32 = 140.0;

impl Game {
    /// [Y] at the helm: leave the wheel and walk the deck.
    pub(super) fn leave_helm(&mut self) {
        match self.world.leave_helm() {
            Ok(m) => {
                self.say(m, MsgKind::Info);
                self.deck_sync();
            }
            Err(e) => self.say(e, MsgKind::Warn),
        }
    }

    /// Back to the wheel (from the deck or the water).
    pub(super) fn take_helm(&mut self) {
        self.world.take_helm();
        self.deck = None;
        self.walker = None;
        self.renderer.walk = None;
        let m = self.renderer.mode;
        self.renderer.set_mode(m);
    }

    /// [K]: let go the anchor or weigh it.
    pub(super) fn anchor_toggle(&mut self) {
        match self.world.toggle_anchor() {
            Ok(m) => self.say(m, MsgKind::Info),
            Err(e) => self.say(e, MsgKind::Warn),
        }
        self.drain_events();
    }

    /// Open the chart to plot a course, the cursor on the ship (or the course already set).
    pub(super) fn open_plot(&mut self) {
        let Some(s) = self.world.player_ship() else { return };
        if s.is_longboat() {
            self.say("A longboat has no mate to sail her: row her yourself", MsgKind::Warn);
            return;
        }
        self.plot_cursor = self.world.voyage.course.as_ref().map(|c| c.dest.at).unwrap_or(s.center());
        self.plot_pick = None;
        self.overlay = Overlay::Plot;
    }

    /// Keys while the chart is open to plot a course.
    pub(super) fn plot_input(&mut self, inp: &Input, dt: f32) {
        if inp.pressed(Key::Escape) || inp.pressed(Key::N) || inp.pressed(Key::M) {
            self.overlay = Overlay::None;
            return;
        }
        let mut d = v2(0.0, 0.0);
        if inp.down(Key::Left) || inp.down(Key::A) {
            d.x -= 1.0;
        }
        if inp.down(Key::Right) || inp.down(Key::D) {
            d.x += 1.0;
        }
        if inp.down(Key::Up) || inp.down(Key::W) {
            d.y -= 1.0;
        }
        if inp.down(Key::Down) || inp.down(Key::S) {
            d.y += 1.0;
        }
        if d.len_sq() > 0.0 {
            let k = if inp.down(Key::Shift) { 3.0 } else { 1.0 };
            let m = MAP as f32 - 1.0;
            let p = self.plot_cursor + d.norm() * CURSOR_SPEED * k * dt;
            self.plot_cursor = v2(p.x.clamp(0.0, m), p.y.clamp(0.0, m));
            self.plot_pick = None;
        }
        // Q / E: step through the ports and islands, nearest first
        if inp.pressed_rep(Key::Q) || inp.pressed_rep(Key::E) {
            let list = self.world.destinations();
            if !list.is_empty() {
                let n = list.len();
                let k = match (self.plot_pick, inp.pressed_rep(Key::E)) {
                    (None, true) => 0,
                    (None, false) => n - 1,
                    (Some(k), true) => (k + 1) % n,
                    (Some(k), false) => (k + n - 1) % n,
                };
                self.plot_pick = Some(k);
                self.plot_cursor = list[k].at;
            }
        }
        if inp.pressed(Key::X) || inp.pressed(Key::Backspace) {
            if self.world.voyage.course.is_some() {
                self.world.clear_course("Course cleared. The mate holds her as she goes.");
                self.drain_events();
            }
            return;
        }
        // the mouse: the cursor follows the pointer over the chart, and a click sets the course
        if let Some(at) = Self::chart_point(inp) {
            if inp.button_pressed(MouseButton::Left) {
                self.plot_cursor = at;
                self.plot_pick = None;
                self.plot_commit();
                return;
            }
            if inp.pointer_moved() {
                self.plot_cursor = at;
                self.plot_pick = None;
            }
        }
        if inp.pressed(Key::Enter) {
            self.plot_commit();
        }
    }

    /// Set the course for wherever the chart's cursor is (Enter, or a click on the chart).
    pub(super) fn plot_commit(&mut self) {
        let Some(dest) = self.plot_dest() else {
            self.say("There's no water she can reach there", MsgKind::Warn);
            return;
        };
        match self.world.set_course(dest) {
            Ok(m) => {
                self.overlay = Overlay::None;
                self.say(m, MsgKind::Good);
            }
            Err(e) => self.say(e, MsgKind::Warn),
        }
        self.drain_events();
    }

    /// The spot on the sea under the pointer, if it's over the chart.
    pub(super) fn chart_point(inp: &Input) -> Option<Vec2> {
        let (mx, my) = inp.pointer_at(SCREEN_W, SCREEN_H)?;
        let (x, y, size) = Self::chart_rect();
        if mx < x || my < y || mx >= x + size || my >= y + size {
            return None;
        }
        let scale = MAP as f32 / size as f32;
        Some(v2((mx - x) as f32 * scale, (my - y) as f32 * scale))
    }

    /// A click on the chart of the known seas (M): at sea and aboard, chart a course there.
    pub(super) fn map_click(&mut self, inp: &Input) {
        if !inp.button_pressed(MouseButton::Left) {
            return;
        }
        let Some(at) = Self::chart_point(inp) else { return };
        if self.debug_teleport_click(at) {
            return;
        }
        if self.world.pstate != PlayerState::Sailing {
            self.say("You can chart a course once you're at sea", MsgKind::Info);
            return;
        }
        if self.world.voyage.station == Station::Overboard {
            self.say("Get back aboard before you chart a course", MsgKind::Warn);
            return;
        }
        self.open_plot();
        if self.overlay != Overlay::Plot {
            return;
        }
        self.plot_cursor = at;
        self.plot_commit();
    }

    /// Where the chart's cursor is pointing: a picked place, or whatever is under it.
    pub(super) fn plot_dest(&self) -> Option<crate::voyage::Destination> {
        if let Some(k) = self.plot_pick {
            if let Some(d) = self.world.destinations().into_iter().nth(k) {
                return Some(d);
            }
        }
        self.world.destination_at(self.plot_cursor)
    }

    /// Keep the deck walker in step with where the world says the captain is.
    pub(super) fn deck_sync(&mut self) {
        let at_sea = self.world.pstate == PlayerState::Sailing;
        let station = self.world.voyage.station;
        let pid = self.world.player;
        if !at_sea || station != Station::Deck || self.deck.as_ref().is_some_and(|d| d.ship != pid) {
            if self.deck.take().is_some() && self.walker.is_none() {
                self.renderer.walk = None;
                let m = self.renderer.mode;
                self.renderer.set_mode(m);
            }
        }
        if at_sea && station == Station::Deck && self.deck.is_none() {
            if let Some(s) = self.world.player_ship() {
                // a step forward of the wheel, looking where the camera looked
                let (hu, hv) = deck::helm_uv(s.kind);
                let dw = DeckWalker::at(s, hu + crate::walk::STEP, hv, 0.0);
                self.renderer.walk_yaw = self.renderer.yaw;
                self.renderer.deck_pitch = 0.18;
                self.deck = Some(dw);
                self.walk_route.clear();
            }
        }
        // in the water: the swimmer is the walker; if they're not, they're hauled aboard
        if at_sea && station == Station::Overboard && !self.walker.as_ref().is_some_and(|w| w.open_sea) {
            self.world.climb_aboard();
            self.deck_sync();
        }
        if at_sea && station != Station::Overboard && self.walker.as_ref().is_some_and(|w| w.open_sea) {
            self.walker = None;
            if self.deck.is_none() {
                self.renderer.walk = None;
            }
        }
    }

    /// What E does where you stand on deck: (prompt, spot).
    pub(super) fn deck_action(&self) -> Option<(String, Spot)> {
        let dw = self.deck.as_ref()?;
        let s = self.world.ship(dw.ship)?;
        let spot = dw.spot(s.kind)?;
        let anchored = self.world.at_anchor(s.id);
        let t = match spot {
            Spot::Helm => "[E] Take the wheel".to_string(),
            Spot::Chart => match &self.world.voyage.course {
                Some(c) => format!("[E] The chart table: bound for {}", c.dest.name),
                None => "[E] The chart table: chart a course".to_string(),
            },
            Spot::Capstan if anchored => "[E] Weigh anchor".to_string(),
            Spot::Capstan => "[E] Let go the anchor".to_string(),
            Spot::Rail(_) if anchored => "[E] Go over the side for a swim".to_string(),
            Spot::Rail(_) => "The rail (let go the anchor [K] before you go over the side)".to_string(),
        };
        Some((t, spot))
    }

    /// Keys while you walk the deck.
    pub(super) fn deck_input(&mut self, inp: &Input) {
        let yaw = self.renderer.walk_yaw;
        let (fwd, right) = (angle_vec(yaw), angle_vec(yaw + std::f32::consts::FRAC_PI_2));
        let mut v = v2(0.0, 0.0);
        if inp.down(Key::W) {
            v += fwd;
        }
        if inp.down(Key::S) {
            v -= fwd;
        }
        if inp.down(Key::D) {
            v += right;
        }
        if inp.down(Key::A) {
            v -= right;
        }
        self.deck_dir = if v.len_sq() > 0.01 { Some(v.norm()) } else { None };
        self.walk_run = inp.down(Key::Shift);
        if inp.pressed(Key::Escape) {
            self.open_pause();
            return;
        }
        if inp.pressed(Key::Space) {
            if let Some(dw) = self.deck.as_mut() {
                dw.jump();
            }
        }
        if inp.pressed(Key::Y) {
            self.take_helm();
            self.say("You take the wheel", MsgKind::Info);
            return;
        }
        if inp.pressed(Key::N) {
            self.open_plot();
            return;
        }
        if inp.pressed(Key::K) {
            self.anchor_toggle();
            return;
        }
        if inp.pressed(Key::O) {
            self.world.crew_order_toggle();
            self.drain_events();
            return;
        }
        if inp.pressed(Key::E) || inp.pressed(Key::Enter) {
            match self.deck_action().map(|a| a.1) {
                Some(Spot::Helm) => {
                    let course = self.world.voyage.course.as_ref().map(|c| c.dest.name.clone());
                    self.take_helm();
                    match course {
                        Some(n) => self.say(format!("You take the wheel. The mate's course for {} stands until you steer", n), MsgKind::Info),
                        None => self.say("You take the wheel", MsgKind::Info),
                    }
                }
                Some(Spot::Chart) => self.open_plot(),
                Some(Spot::Capstan) => self.anchor_toggle(),
                Some(Spot::Rail(side)) => self.go_over_the_side(side),
                None => self.say("Nothing here: the wheel and chart table are aft, the anchor's capstan at the bow, the rails either side", MsgKind::Info),
            }
        }
    }

    /// Over the rail and into the sea.
    pub(super) fn go_over_the_side(&mut self, side: f32) {
        let Some(dw) = self.deck.as_ref() else { return };
        let Some(s) = self.world.ship(dw.ship) else { return };
        let sea = self.world.sea.frame_at_tick(self.world.tick, 0.0);
        let splash = dw.over_the_side(s, &sea, side);
        let (_, facing) = dw.pose(s, &sea, 1.0);
        // the nearest bit of open water to where you'd land
        let probe = Walker::overboard(&self.world, splash, facing);
        let mut at = None;
        'find: for r in 0..6i32 {
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dy.abs()) != r {
                        continue;
                    }
                    let p = splash + v2(dx as f32, dy as f32) * crate::walk::STEP;
                    if probe.surface(&self.world, &sea, p).is_some() {
                        at = Some(p);
                        break 'find;
                    }
                }
            }
        }
        let Some(at) = at else {
            self.say("No water to jump into on this side", MsgKind::Warn);
            return;
        };
        match self.world.go_overboard(at) {
            Ok(m) => {
                self.say(m, MsgKind::Info);
                self.deck = None;
                let wk = Walker::overboard(&self.world, at, facing);
                self.walker = Some(wk);
                self.walk_route.clear();
                self.renderer.absorb(&[Event::Splash { pos: at }]);
            }
            Err(e) => self.say(e, MsgKind::Warn),
        }
    }

    /// In the sea by her side: up the side and back on deck by the gangway.
    pub(super) fn climb_aboard(&mut self) {
        // swum out from the beach: what you gathered ashore goes into her hold
        let mut stowed = String::new();
        if matches!(self.world.pstate, PlayerState::Ashore(_)) {
            self.stop_shore_work();
            stowed = self.stow_pack();
            self.world.swim_back_aboard();
            self.drain_events();
        }
        self.sfx(crate::audio::Cue::ClimbAboard);
        self.world.climb_aboard();
        self.walker = None;
        self.deck = None;
        if let Some(s) = self.world.player_ship() {
            let (u, v) = deck::boarding_uv(s.kind);
            let dw = DeckWalker::at(s, u, v * 0.6, -std::f32::consts::FRAC_PI_2);
            self.deck = Some(dw);
        }
        self.say(format!("You haul yourself up her side and onto the deck, dripping{}", stowed), MsgKind::Info);
    }

    /// One tick of walking the deck: count the steps you took.
    pub(super) fn deck_tick(&mut self) {
        if let Some(dw) = self.deck.as_mut() {
            dw.tick_free();
        }
    }

    /// A frame of walking the deck, steered by her heading as you see it.
    pub(super) fn deck_glide(&mut self, alpha: f32, dt: f32) {
        let Some(dw) = self.deck.as_mut() else { return };
        let Some(s) = self.world.ship(dw.ship) else { return };
        let sea = self.renderer.sea_frame(&self.world, alpha);
        let (pos, angle) = s.pose(alpha);
        let f = crate::render::models::Frame::of(s, crate::render::ShipPose { pos, angle }, &sea);
        dw.glide(s, crate::walk::heading_of(f.fwd), self.deck_dir, self.walk_run, dt);
    }

    /// Hand the renderer you on deck, so it draws you and frames the camera on you.
    pub(super) fn deck_view(&mut self, alpha: f32, dt: f32) -> bool {
        let Some(dw) = &self.deck else { return false };
        let Some(s) = self.world.ship(dw.ship) else { return false };
        let sea = self.renderer.sea_frame(&self.world, alpha);
        let (pos, facing) = dw.pose(s, &sea, alpha);
        let moving = dw.pace();
        if !dw.hop.airborne() {
            self.walk_phase += dt * super::on_foot::stride_rate(moving);
        }
        self.renderer.walk =
            Some(crate::render::WalkView { pos, facing, phase: self.walk_phase, moving, here: (i32::MIN, i32::MIN), cam_max: 1.4, ..Default::default() });
        true
    }

    /// The prompts along the bottom while you're on deck.
    pub(super) fn deck_prompts(&self) -> Vec<String> {
        let mut v = Vec::new();
        if let Some((t, _)) = self.deck_action() {
            v.push(t);
        }
        if let Some(c) = &self.world.voyage.course {
            v.push(format!("The mate is sailing for {} ({:.1} km)", c.dest.name, self.course_km()));
        } else if self.world.at_anchor(self.world.player) {
            v.push("Riding at anchor".into());
        }
        v.push("WASD walk · Shift run · Space jump · ←→↑↓ look · Y wheel · N chart · K anchor".into());
        v
    }

    /// How far she has still to go on her course, in km.
    pub(super) fn course_km(&self) -> f32 {
        let w = &self.world;
        match (&w.voyage.course, w.player_ship()) {
            (Some(c), Some(s)) => s.center().dist(c.dest.at) * 0.01,
            _ => 0.0,
        }
    }

    /// The chart with the cursor and the course on it.
    pub(super) fn draw_plot(&self, cv: &mut Canvas) {
        self.draw_map(cv);
        let w = &self.world;
        let (x, y, size) = Self::chart_rect();
        let scale = size as f32 / MAP as f32;
        let to = |p: Vec2| (x as f32 + p.x * scale, y as f32 + p.y * scale);
        let dest = self.plot_dest();
        if let (Some(s), Some(d)) = (w.player_ship(), dest.as_ref()) {
            let (ax, ay) = to(s.center());
            let (bx, by) = to(d.at);
            // a dashed line out to where you'd sail
            let n = (((bx - ax).hypot(by - ay)) / 3.0) as i32;
            for k in 0..n {
                if k % 2 == 0 {
                    let t = k as f32 / n.max(1) as f32;
                    cv.put((ax + (bx - ax) * t) as i32, (ay + (by - ay) * t) as i32, GOLD);
                }
            }
        }
        let (cx, cy) = to(self.plot_cursor);
        let (cx, cy) = (cx as i32, cy as i32);
        for k in 3..8 {
            for (dx, dy) in [(k, 0), (-k, 0), (0, k), (0, -k)] {
                cv.put(cx + dx, cy + dy, 0xffffff);
            }
        }
        cv.put(cx, cy, RED);
        // what you'd be setting out for, along the foot of the chart
        let (px, py, pw) = (x + 2, y + size - 36, size - 4);
        cv.blend_rect(px, py, pw, 34, 0x0c1620, 0.85);
        let line = match &dest {
            Some(d) => {
                let km = w.player_ship().map(|s| s.center().dist(d.at) * 0.01).unwrap_or(0.0);
                format!("{}  ({:.1} km)", d.name, km)
            }
            None => "No water she can reach there".to_string(),
        };
        cv.text_sh(px + 4, py + 3, &line, if dest.is_some() { GOLD } else { RED });
        let at = w.coords(self.plot_cursor);
        cv.text(px + pw - 4 - font::width(&at), py + 3, &at, 0x9ad0e0);
        cv.text(px + 4, py + 13, "[Enter]/click: set course · [Q/E] ports", INK);
        let keys = if w.voyage.course.is_some() { "arrows move · Shift faster · [X] clear course" } else { "arrows move · Shift faster" };
        cv.text(px + 4, py + 23, keys, DIM);
    }
}
