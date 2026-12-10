//! Full-screen and overlay panels: title, map, captain's log, help, the pack, crafting and the shipwright's window ashore.

use super::*;

impl Game {
    pub(super) fn draw_title(&mut self, cv: &mut Canvas) {
        cv.blend_rect(0, 0, SCREEN_W, SCREEN_H, 0x06101a, 0.55);
        let t = self.title_t;
        let title = "SALTGRAVE";
        let tw = font::width(title) * 5;
        cv.text_sh_scaled(SCREEN_W / 2 - tw / 2, 70, title, mix(GOLD, 0xffffff, 0.15 + 0.1 * (t * 2.0).sin()), 5);
        cv.text_center(SCREEN_W / 2, 118, "a pirate sandbox  ·  vertical slice demo", INK);
        let lines = [
            "Your captain is permanent. Your ship and cargo are not.",
            "Crown waters are safe. The Deep is not. There is no money — only goods.",
            "",
            "Four Crown hubs sit safe at the heart of the world. Around them, the Deep:",
            "raid, salvage, claim islands, and build bigger hulls from what you find out there.",
        ];
        for (k, l) in lines.iter().enumerate() {
            cv.text_center(SCREEN_W / 2, 150 + k as i32 * 11, l, if k < 2 { 0xd8d0bc } else { DIM });
        }
        let save = self.continue_save();
        if (t * 2.0).sin() > -0.3 {
            cv.text_center(SCREEN_W / 2, 236, if save.is_some() { "Press [Enter] to continue" } else { "Press [Enter] to set sail" }, GOLD);
        }
        if let Some((_, info)) = &save {
            cv.text_center(SCREEN_W / 2, 214, &format!("{}  ·  {}  ·  level {}", info.when, info.place, info.level), INK);
            cv.text_center(SCREEN_W / 2, 264, "[N] start a new game", DIM);
        }
        cv.text_center(SCREEN_W / 2, 252, "[H] controls at any time", DIM);
        cv.text_center(SCREEN_W / 2, SCREEN_H - 14, "Rust · custom software renderer · 0.6s server ticks", 0x5a6a72);
    }

    /// Where the chart sits on the HUD screen: (left, top, size). (Public for tests and
    /// screenshot scripts that click on it.)
    pub fn chart_rect() -> (i32, i32, i32) {
        let size = 300;
        (SCREEN_W / 2 - size / 2 - 90, SCREEN_H / 2 - size / 2 + 8, size)
    }

    pub(super) fn draw_map(&self, cv: &mut Canvas) {
        use crate::render::chart::{self, ChartOpts};
        let w = &self.world;
        let (x, y, size) = Self::chart_rect();
        let scale = size as f32 / MAP as f32;
        let close = if self.overlay == Overlay::Plot { "[N] close" } else { "[M] close" };
        let title = if self.overlay == Overlay::Plot { "CHART A COURSE  (north up)" } else { "CHART OF THE KNOWN SEAS  (north up)" };
        hud::window(cv, x - 10, y - 26, size + 200, size + 40, title, close);
        hud::unclip(cv);
        {
            let mut cache = self.chart.borrow_mut();
            if cache.as_ref().map(|c| c.0 != w.open_wave).unwrap_or(true) {
                let mut img = Canvas::new(size, size);
                chart::draw(
                    &mut img,
                    &w.terrain.atlas,
                    0,
                    0,
                    size,
                    &ChartOpts { open_wave: w.open_wave, coastlines: true, labels: false, currents: true, you: None },
                );
                *cache = Some((w.open_wave, img));
            }
            let img = &cache.as_ref().unwrap().1;
            for py in 0..size {
                for px in 0..size {
                    cv.put(x + px, y + py, img.px[(py * size + px) as usize]);
                }
            }
        }
        let to = |p: sg_engine::Vec2| (x + (p.x * scale) as i32, y + (p.y * scale) as i32);
        // names on the chart stay on the chart
        cv.text_clip = Some((x, y, size, size));
        // live overlays: roving fog, the storm, owners
        for f in w.fog.iter().filter(|f| f.wave.is_none()) {
            let (fx, fy) = to(f.pos);
            cv.circle(fx as f32, fy as f32, f.r * scale, 0xc8d2d8, 0.3);
        }
        let (sx, sy) = to(w.storm.pos);
        cv.circle(sx as f32, sy as f32, w.storm.r * scale, 0x1a2228, 0.45);
        // fog of war: open-water islands you've never sailed to are unexplored haze on your chart
        for (k, isl) in w.terrain.islands.iter().enumerate() {
            if w.logged(k) || !w.charted(k) || !(isl.kind.claimable() || isl.kind == IslandKind::Starter) {
                continue;
            }
            let (ix, iy) = to(isl.center);
            cv.circle(ix as f32, iy as f32, (isl.radius * scale + 3.0).max(4.5), 0x9aa6ae, 0.55);
        }
        // pirate holds in your log, and the bounties on them
        for b in w.bands.iter().filter(|b| b.settled && w.logged(b.home)) {
            let isl = &w.terrain.islands[b.home];
            let (ix, iy) = to(isl.center);
            let r = (isl.radius * scale + 3.5).max(5.0);
            cv.ellipse_outline(ix as f32, iy as f32, r, r, b.color | 0x202020, 1.0);
            if w.outpost.bounty_on(b.id).is_some() {
                cv.fill_rect(ix - 1, iy - r as i32 - 4, 3, 3, GOLD);
            }
        }
        for (k, isl) in w.terrain.islands.iter().enumerate() {
            if !w.logged(k) {
                continue;
            }
            let (ix, iy) = to(isl.center);
            let r = (isl.radius * scale + 2.5).max(4.0);
            match isl.owner {
                Owner::Player if w.afterlife.contested(k) => {
                    // struck colours: a white ring and the time left to get back there
                    cv.ellipse_outline(ix as f32, iy as f32, r, r, crate::respawn::CONTESTED_COLOR, 1.0);
                    if let Some(c) = w.afterlife.contest(k) {
                        let left = (c.left(w.tick) as f32 * TICK_SECS) as u32;
                        cv.text_sh(ix - 12, iy + r as i32 + 2, &format!("{}:{:02}", left / 60, left % 60), RED);
                    }
                }
                Owner::Player => cv.ellipse_outline(ix as f32, iy as f32, r, r, CYAN, 1.0),
                Owner::Npc(k) => cv.ellipse_outline(ix as f32, iy as f32, r, r, NPC_CREWS[k as usize].1 | 0x303030, 1.0),
                _ => {}
            }
        }
        for (k, c) in w.terrain.atlas.crowns.iter().enumerate() {
            let (hx, hy) = to(c.hub);
            let t = c.name();
            cv.text_sh(hx - font::width(t) / 2, hy - 12, t, crate::atlas::CROWNS[k].color);
        }
        // your lost ships, wherever they're sailing now (`respawn.rs`)
        for (name, _, at) in w.lost_ships() {
            let (lx, ly) = to(at);
            cv.ellipse_outline(lx as f32, ly as f32, 3.0, 3.0, GOLD, 1.0);
            cv.text_sh(lx + 5, ly - 4, &name, GOLD);
        }
        for wr in &w.wrecks {
            let (wx, wy) = to(wr.pos);
            cv.text(wx - 2, wy - 3, "x", 0xd0b080);
        }
        for sp in w.fishery.spots.iter().filter(|s| s.live()) {
            let (fx, fy) = to(sp.pos);
            cv.text(fx - 2, fy - 3, "v", 0xf4f4f0);
        }
        // the debug menu shows every ship, seen or not, and the monsters (`draw_chart_debug`)
        let reveal = self.chart_reveals();
        for s in &w.ships {
            if !s.alive || !(reveal || w.visible(s)) {
                continue;
            }
            let (sx, sy) = to(s.center());
            let col = match s.faction {
                Faction::Player => CYAN,
                Faction::Pirate => RED,
                Faction::Merchant => 0xffffff,
                Faction::Crown | Faction::Hunter => GOLD,
            };
            cv.fill_rect(sx - 1, sy - 1, 3, 3, col);
        }
        if reveal {
            self.draw_chart_debug(cv, &to);
        }
        if let (Some(p), Some(c)) = (w.player_ship(), &w.voyage.course) {
            // the course the mate is sailing
            let (ax, ay) = to(p.center());
            let (bx, by) = to(c.dest.at);
            cv.line(ax, ay, bx, by, CYAN);
            cv.ellipse_outline(bx as f32, by as f32, 3.0, 3.0, CYAN, 1.0);
        }
        if let Some(p) = w.player_ship() {
            let (px, py) = to(p.center());
            cv.ellipse_outline(px as f32, py as f32, 5.0, 5.0, 0xffffff, 1.0);
            let vr = w.vision() * scale;
            cv.ellipse_outline(px as f32, py as f32, vr, vr, 0x9ad0e0, 0.4);
        }
        // close to a Crown hub: a plan of its harbor, with where everything is
        self.draw_harbor_plan(cv, x, y, size);
        // side panel: where you are, and what's nearby
        hud::clip(cv, x - 10, y - 26, size + 200, size + 40);
        let lx = x + size + 12;
        let mut ly = y + 2;
        let at = &w.terrain.atlas;
        if let Some(p) = w.player_ship() {
            let c = p.center();
            let band = at.band_at(c);
            cv.text_sh(lx, ly, band.name(), INK);
            ly += 10;
            cv.text(lx, ly, &w.coords(c), 0x9ad0e0);
            ly += 10;
            if let Some(r) = at.region_at(c) {
                cv.text(lx, ly, &at.regions[r].name, 0xc8d8e8);
                ly += 10;
                cv.text(lx, ly, at.regions[r].arch().name, DIM);
                ly += 10;
            }
            ly += 4;
            let mut near: Vec<(f32, usize)> = w
                .terrain
                .islands
                .iter()
                .enumerate()
                .filter(|(_, i)| i.kind.claimable() || i.kind == IslandKind::Starter)
                .map(|(k, i)| (i.center.dist(c), k))
                .collect();
            near.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            cv.text(lx, ly, "Nearest islands", GOLD);
            ly += 11;
            for &(_, k) in near.iter().take(6) {
                let isl = &w.terrain.islands[k];
                let hold = w.bands.iter().find(|b| b.settled && b.home == k);
                let (col, tag) = match isl.owner {
                    _ if w.charted(k) && !w.logged(k) => (DIM, "unexplored".to_string()),
                    _ if hold.is_some() => (RED, hold.unwrap().name.clone()),
                    Owner::Player if w.afterlife.contested(k) => (RED, "yours, contested".to_string()),
                    Owner::Player => (CYAN, "yours".to_string()),
                    Owner::Npc(n) => (RED, NPC_CREWS[n as usize].0.to_string()),
                    _ if !w.charted(k) => (DIM, format!("fog, wave {}", isl.wave + 1)),
                    _ => (INK, isl.kind.name().to_string()),
                };
                cv.text(lx, ly, &isl.name, col);
                ly += 9;
                let goods = if w.logged(k) { isl.deposits.iter().map(|d| d.item.short()).collect::<Vec<_>>().join(", ") } else { "?".into() };
                cv.text(lx + 6, ly, &format!("{} · {}", tag, goods), DIM);
                ly += 11;
            }
        }
        if self.overlay == Overlay::Map && w.pstate == PlayerState::Sailing && w.voyage.station != crate::voyage::Station::Overboard {
            cv.text(lx, y + size - 54, "Click the sea to sail", GOLD);
        }
        let known = (0..w.terrain.islands.len()).filter(|&k| w.terrain.islands[k].kind.claimable() && w.logged(k)).count();
        let all = w.terrain.islands.iter().filter(|i| i.kind.claimable()).count();
        cv.text(lx, y + size - 40, &format!("In your log: {} of {}", known, all), INK);
        let wv = at.spec.waves;
        cv.text(lx, y + size - 30, &format!("Waves open: {} of {}", w.open_wave + 1, wv), INK);
        if w.open_wave + 1 < wv {
            cv.text(
                lx,
                y + size - 20,
                &format!("Fog lifts in {}:{:02}", (w.wave_timer as f32 * TICK_SECS) as u32 / 60, (w.wave_timer as f32 * TICK_SECS) as u32 % 60),
                DIM,
            );
        }
        cv.text(x, y + size + 3, "gold: Reef Line  blue: lanes  arrows: currents  rings: Fringe / Wilds", DIM);
    }

    /// The hub you're at or near (docked, ashore or within sight of it), if any: its harbor
    /// plan goes in the chart's corner.
    pub fn plan_hub(&self) -> Option<usize> {
        let w = &self.world;
        if let PlayerState::Docked(DockSite::Hub(h)) = w.pstate {
            return Some(h);
        }
        if let Some(wk) = self.walker.as_ref().filter(|wk| wk.at_hub) {
            return Some(wk.hub);
        }
        let c = w.player_ship()?.center();
        let k = w.terrain.nearest_hub(c);
        let isl = &w.terrain.islands[w.terrain.hubs[k]];
        (isl.center.dist(c) < isl.radius + HARBOR_PLAN_RANGE).then_some(k)
    }

    /// A plan of the hub's island in the chart's bottom-left corner: the store, the dock, the
    /// market, the shipyard and the workshops, each in its sign's color, and you.
    fn draw_harbor_plan(&self, cv: &mut Canvas, x: i32, y: i32, size: i32) {
        let Some(k) = self.plan_hub() else { return };
        let w = &self.world;
        let Some(town) = w.terrain.towns.get(k) else { return };
        let isl = &w.terrain.islands[w.terrain.hubs[k]];
        let n = HARBOR_PLAN_PX;
        let (px, py) = (x + 4, y + size - n - 4);
        // round the town: every place on it, with a little of the land and water about
        let h = &w.terrain.harbors[k];
        let mid = town.places.iter().fold(sg_engine::Vec2::ZERO, |a, p| a + p.1) * (1.0 / town.places.len().max(1) as f32);
        let half = town.places.iter().map(|p| (p.1 - mid).x.abs().max((p.1 - mid).y.abs())).fold(0.0f32, f32::max) * 1.2 + 1.5;
        let half = half.min(isl.radius * 1.2);
        let upp = half * 2.0 / n as f32;
        let to = |p: sg_engine::Vec2| (px + ((p.x - mid.x + half) / upp) as i32, py + ((p.y - mid.y + half) / upp) as i32);
        cv.fill_rect(px - 2, py - 13, n + 4, n + 15, 0x10161c);
        for j in 0..n {
            for i in 0..n {
                let p = mid + sg_engine::math::v2(i as f32 * upp - half, j as f32 * upp - half);
                let g = w.terrain.height_at(p);
                let c = if g < -0.02 {
                    0x24445a
                } else if g < 0.0 {
                    0x3a6a80
                } else if g < 0.1 {
                    0xd8c48a
                } else {
                    crate::render::zone_ground(&w.terrain, p, 0x6f9a48)
                };
                cv.put(px + i, py + j, c);
            }
        }
        let inside = |q: (i32, i32)| q.0 >= px && q.1 >= py && q.0 < px + n && q.1 < py + n;
        // the pier, and your berth alongside it
        let (a, b) = (to(h.pier.0), to(h.pier.1));
        cv.line(a.0, a.1, b.0, b.1, 0x8a6a48);
        // the places, each with its name; the workshops share one
        let mut taken: Vec<(i32, i32, i32)> = Vec::new();
        let mut shops: Vec<(i32, i32)> = Vec::new();
        for &(place, at) in &town.places {
            let q = to(at);
            if !inside(q) {
                continue;
            }
            cv.fill_rect(q.0 - 2, q.1 - 2, 5, 5, 0x1a1410);
            cv.fill_rect(q.0 - 1, q.1 - 1, 3, 3, place.color());
            if matches!(place, crate::cove::Place::Workshop(_)) {
                shops.push(q);
                continue;
            }
            plan_label(cv, &mut taken, q, place.name(), place.color());
        }
        if !shops.is_empty() {
            let c = (shops.iter().map(|q| q.0).sum::<i32>() / shops.len() as i32, shops.iter().map(|q| q.1).sum::<i32>() / shops.len() as i32);
            plan_label(cv, &mut taken, c, "Workshops", crate::cove::Place::Workshop(crate::crafting::Station::Smith).color());
        }
        // you: on foot, or your ship
        let you = self.walker.as_ref().filter(|wk| wk.at_hub && wk.hub == k).map(|wk| wk.pos).or_else(|| w.player_ship().map(|s| s.center()));
        if let Some(q) = you.map(to).filter(|&q| inside(q)) {
            cv.ellipse_outline(q.0 as f32, q.1 as f32, 3.0, 3.0, 0xffffff, 1.0);
        }
        cv.text_sh(px, py - 11, &format!("{} harbor", w.terrain.hub_name(k)), GOLD);
    }

    pub(super) fn draw_captain(&self, cv: &mut Canvas) {
        let w = &self.world;
        let (x, y, ww, h) = (40, 18, 560, 322);
        hud::window(cv, x, y, ww, h, &format!("CAPTAIN'S LOG · level {} · skills total {}", w.level(), w.captain.skills.total()), "[Tab] close");
        cv.text(x + 10, y + 25, "Skills are trained by doing and never lost.", DIM);
        for (k, s) in ALL_SKILLS.iter().enumerate() {
            let col = k / 7;
            let row = k % 7;
            let xx = x + 10 + col as i32 * 170;
            let yy = y + 40 + row as i32 * 18;
            let lv = w.captain.skills.level(*s);
            cv.text(xx, yy, s.name(), INK);
            cv.text(xx + 124, yy, &format!("{:>2}", lv), GOLD);
            bar(cv, xx, yy + 9, 136, 3, w.captain.skills.progress(*s), 0x6aa0d0);
        }
        // the right-hand column flows down, and stops short of the objectives
        let ox = x + 352;
        let ow = x + ww - 10 - ox;
        let stop = y + 166;
        let mut oy = y + 40;
        let line = |cv: &mut Canvas, oy: &mut i32, t: &str, c: Color| {
            if *oy + 7 <= stop {
                cv.text(ox, *oy, &hud::fit_px(t, ow), c);
            }
            *oy += 10;
        };
        cv.text_sh(ox, oy, "Charms & tattoos", GOLD);
        oy += 12;
        let charms = &w.captain.charms;
        if charms.is_empty() {
            line(cv, &mut oy, "none (lost to the plank)", DIM);
        }
        for c in charms.iter().take(4) {
            line(cv, &mut oy, &format!("{} — {}", c.name(), c.desc()), INK);
        }
        if charms.len() > 4 {
            line(cv, &mut oy, &format!("+{} more", charms.len() - 4), DIM);
        }
        oy += 6;
        cv.text_sh(ox, oy, "Record", GOLD);
        oy += 12;
        line(cv, &mut oy, &format!("Ships sunk {}   ships lost {}", w.captain.ships_sunk, w.captain.ships_lost), INK);
        line(cv, &mut oy, &format!("Coves held {}", w.coves.len()), INK);
        let g = w.gun_stats;
        if g[0] > 0 {
            let pct = |n: u32| 100.0 * n as f32 / g[0] as f32;
            line(cv, &mut oy, &format!("Shot fired {}   hit {:.0}%", g[0], pct(g[1])), INK);
            line(cv, &mut oy, &format!("short {:.0}%  over {:.0}%  wide {:.0}%", pct(g[2]), pct(g[3]), pct(g[4])), DIM);
        }
        // what death cost you, and what's still out there to take back (`respawn.rs`)
        let lost = w.lost_ships();
        let more = |n: usize| if n > 1 { format!(" (+{} more)", n - 1) } else { String::new() };
        if let Some((name, _, _)) = lost.first() {
            line(cv, &mut oy, &format!("Taken: the {}{}", name, more(lost.len())), GOLD);
        }
        if let Some(c) = w.afterlife.contests.first() {
            let left = (c.left(w.tick) as f32 * TICK_SECS) as u32;
            let n = w.afterlife.contests.len();
            line(cv, &mut oy, &format!("Contested: {} {}:{:02}{}", w.terrain.islands[c.island].name, left / 60, left % 60, more(n)), RED);
        }
        hud::rule(cv, x + 6, y + 172, ww - 12);
        cv.text_sh(x + 10, y + 180, "Demo objectives — the core loop", GOLD);
        for (k, o) in OBJECTIVES.iter().enumerate() {
            let col = k / 5;
            let row = k % 5;
            let done = w.captain.objectives[k];
            let xx = x + 10 + col as i32 * 270;
            let yy = y + 194 + row as i32 * 12;
            cv.text(xx, yy, if done { "■" } else { "□" }, if done { GREEN } else { DIM });
            cv.text(xx + 10, yy, o, if done { GREEN } else { INK });
        }
        let tax: u32 = w.boards.iter().map(|b| b.crown_tax.0.iter().sum::<u32>()).sum();
        cv.text(x + 10, y + h - 14, &format!("Crown exchange tax collected so far (in kind): {} goods", tax), 0x5a6a72);
    }

    pub(super) fn draw_help(&self, cv: &mut Canvas) {
        let (x, y, ww, h) = (16, 10, 608, 340);
        hud::window(cv, x, y, ww, h, "HOW TO SAIL · the keys", "[H] close");
        // left: the keys, at sea then ashore, one line each
        let at_sea = [
            ("A / D", "the wheel (she needs way on to answer)"),
            ("W / S", "more / less sail"),
            ("arrows", "look about · hold RMB: free look"),
            ("I", "spyglass · wheel zooms · Esc lowers"),
            ("Q / E", "fire the port / starboard broadside"),
            ("Space", "fire whichever side bears"),
            ("1 2 3", "round / chain / grape shot"),
            ("B", "board a slowed ship (or cut loose)"),
            ("G", "gather · dive a wreck · fish · anchor"),
            ("R", "at anchor on a shoal: cast / strike"),
            ("P", "plant a flag on an unclaimed islet"),
            ("F", "courier flare (in the Fringe)"),
            ("T U X", "prize: command / plunder / scuttle"),
            ("J  V", "prize joins the fleet · follow / guard"),
            ("Enter", "dock at a Crown hub or your cove"),
            ("N", "chart a course: the mate sails her"),
            ("L", "anchor and row ashore to the island"),
            ("Y  K", "leave the wheel · let go the anchor"),
            ("O", "shipmates: stay / make shot / fields"),
            ("Z  C", "deck zoom · camera mode"),
            ("M  Tab", "chart · captain's log"),
            ("Esc", "pause: settings, save, Crown escort"),
        ];
        let ashore = [
            ("WASD", "walk (Shift runs) · arrows look"),
            ("E", "use what's in front of you"),
            ("K", "craft and the inventory"),
            ("Space", "jump · in the sea: dive / come up"),
            ("V", "the Cyclops-eye headdress on / off"),
        ];
        let mut yy = y + 25;
        cv.text_sh(x + 10, yy, "AT SEA", CYAN);
        yy += 11;
        for (a, b) in at_sea {
            cv.text(x + 12, yy, a, GOLD);
            cv.text(x + 60, yy, b, INK);
            yy += 10;
        }
        yy += 3;
        cv.text_sh(x + 10, yy, "ASHORE AND ON DECK", CYAN);
        yy += 11;
        for (a, b) in ashore {
            cv.text(x + 12, yy, a, GOLD);
            cv.text(x + 60, yy, b, INK);
            yy += 10;
        }
        // right: how the sea works, a heading and a wrapped line or two each
        let rx = x + 300;
        let rw = ww - (rx - x) - 12;
        cv.fill_rect(rx - 10, y + 24, 1, h - 30, 0x3a3226);
        let notes = [
            ("WIND", "sailing into it is slow; a beam or broad reach is fastest, and 'in irons' stalls."),
            ("SEA", "head seas stop small hulls; big ones shoulder on. Reef in a blow or full canvas tears."),
            ("GUNS", "real shot that falls short or over. The roll lays them: fire when PORT/STBD reads ON."),
            ("SHOT", "chain shreds sails, grape kills crew, round sinks."),
            ("BOARD", "a slow ship to take her and her whole hold."),
            ("SINKING", "a quarter of her cargo floats; another quarter waits for divers."),
            ("LOSING HER", "you take to the longboat: ransom, or walk the plank."),
            ("CROWN WATERS", "inside the gold line are safe, except the lanes."),
            ("WEATHER", "fog hides ships; storms tear set canvas; currents are fast lanes."),
            ("SHIPMATES", "eat from the hold. Starve them and they mutiny: [Space] swing, [Shift] guard."),
        ];
        let mut ry = y + 25;
        cv.text_sh(rx, ry, "HOW THE SEA WORKS", CYAN);
        ry += 11;
        for (head, body) in notes {
            let text = format!("{} {}", head, body);
            for (k, line) in hud::wrap_px(&text, rw).into_iter().enumerate() {
                if k == 0 {
                    let n = cv.text(rx, ry, head, GOLD);
                    cv.text(rx + n, ry, &line[head.len()..], INK);
                } else {
                    cv.text(rx + 6, ry, &line, INK);
                }
                ry += 10;
            }
            ry += 1;
        }
        ry += 5;
        cv.text_sh(rx, ry, "GOOD TO KNOW", CYAN);
        ry += 11;
        for l in ["There's no money: goods trade for goods on the barter board.", "Demo timers run fast: courier 4 min, lane flag 30s, skills 3x."] {
            for line in hud::wrap_px(l, rw) {
                cv.text(rx, ry, &line, DIM);
                ry += 10;
            }
        }
    }

    /// Your pack: 20 slots in a 4-wide grid, more rows with a bag, bottom right (OSRS's
    /// inventory). Your level, bag and quiver sit over it.
    /// The Cyclops banner while it's up: its strength, your health, and what it's about to do.
    /// The screen's edges flash red when something it threw lands on you.
    pub(super) fn draw_cyclops(&self, cv: &mut Canvas) {
        use crate::monsters::cyclops::{Act, CYCLOPS_HP, YOU_HP};
        use crate::render::hud::{bar, panel_a, DIM, GOLD, INK, RED};
        let g = &self.world.giants;
        if g.hurt > 0 {
            let a = g.hurt as f32 / 10.0 * 0.35;
            for k in 0..8 {
                let f = a * (1.0 - k as f32 / 8.0);
                cv.blend_rect(0, k * 2, SCREEN_W, 2, 0xa01010, f);
                cv.blend_rect(0, SCREEN_H - 2 - k * 2, SCREEN_W, 2, 0xa01010, f);
                cv.blend_rect(k * 2, 0, 2, SCREEN_H, 0xa01010, f);
                cv.blend_rect(SCREEN_W - 2 - k * 2, 0, 2, SCREEN_H, 0xa01010, f);
            }
        }
        let Some(c) = &g.cyclops else {
            self.draw_beast(cv);
            return;
        };
        if c.dead() {
            return;
        }
        let (w, h) = (250, 40);
        let x = (SCREEN_W - w) / 2;
        let y = if self.world.diver.swimming { 70 } else { 34 };
        panel_a(cv, x, y, w, h, 0.8);
        let warn = matches!(c.act, Act::Windup(_) | Act::Stomp(_));
        let blink = warn && (self.renderer.time * 6.0).fract() < 0.5;
        let tw = cv.text_sh(x + 6, y + 4, "CYCLOPS", RED);
        cv.text(
            x + 6 + tw + 6,
            y + 4,
            c.doing(),
            if blink {
                RED
            } else if warn {
                GOLD
            } else {
                DIM
            },
        );
        bar(cv, x + 6, y + 15, w - 12, 5, (c.hp / CYCLOPS_HP).max(0.0), 0xd04a3a);
        cv.text(x + 6, y + 25, "YOU", INK);
        bar(cv, x + 30, y + 27, w - 36, 5, g.you_hp / YOU_HP, 0x6ad06a);
    }

    /// While a beast is fighting you (and no Cyclops is up): the nearest one's name and
    /// strength, and your health, in the Cyclops's place at the top of the screen.
    fn draw_beast(&self, cv: &mut Canvas) {
        use crate::monsters::cyclops::YOU_HP;
        use crate::render::hud::{bar, panel_a, DIM, INK, RED};
        let w = &self.world;
        let Some(me) = w.land.walker_at else { return };
        let Some(i) = w.land.fighting(w.tick).min_by(|&a, &b| w.land.animals[a].pos.dist(me).total_cmp(&w.land.animals[b].pos.dist(me))) else {
            return;
        };
        let a = &w.land.animals[i];
        let n = w.land.fighting(w.tick).count();
        let (bw, bh) = (220, 40);
        let x = (SCREEN_W - bw) / 2;
        let y = if w.diver.swimming { 70 } else { 34 };
        panel_a(cv, x, y, bw, bh, 0.8);
        let tw = cv.text_sh(x + 6, y + 4, &a.kind.name().to_uppercase(), RED);
        let what = if n > 1 {
            format!("and {} more are on you", n - 1)
        } else if a.snared(w.tick) {
            "snared, and snapping".to_string()
        } else {
            "is fighting you".to_string()
        };
        cv.text(x + 6 + tw + 6, y + 4, &what, DIM);
        bar(cv, x + 6, y + 15, bw - 12, 5, a.hp as f32 / a.kind.hp() as f32, 0xd04a3a);
        cv.text(x + 6, y + 25, "YOU", INK);
        bar(cv, x + 30, y + 27, bw - 36, 5, w.giants.you_hp / YOU_HP, 0x6ad06a);
    }

    /// The breath gauge while you're in the water: a row of bubbles that pop as it runs down,
    /// red when your lungs are burning.
    pub(super) fn draw_breath(&self, cv: &mut Canvas) {
        use crate::render::hud::{bar, panel_a, CYAN, DIM, INK, RED};
        let d = &self.world.diver;
        let max = self.world.breath_max().max(1);
        let frac = d.breath as f32 / max as f32;
        let (w, h) = (176, 30);
        let (x, y) = ((SCREEN_W - w) / 2, 34);
        panel_a(cv, x, y, w, h, 0.78);
        let low = d.breath <= crate::diving::BREATH_WARN;
        let blink = low && (self.renderer.time * 6.0).fract() < 0.5;
        let title = if d.under { "BREATH" } else { "BREATH (at the surface)" };
        cv.text(x + 6, y + 4, title, if blink { RED } else { INK });
        cv.text(x + w - 30, y + 4, &format!("{:.0}s", d.breath as f32 * crate::world::TICK_SECS), if low { RED } else { DIM });
        let col = if low { RED } else { CYAN };
        bar(cv, x + 6, y + 15, w - 12, 4, frac, col);
        // bubbles, one per tenth of your lungs
        for k in 0..10 {
            let full = frac * 10.0 - k as f32;
            let bx = x + 12 + k * 16;
            if full > 0.0 {
                let r = 2.0 + 1.6 * full.min(1.0);
                cv.circle(bx as f32, (y + 25) as f32, r, col, 0.9);
                cv.circle(bx as f32 - 1.0, (y + 24) as f32, r * 0.35, 0xffffff, 0.8);
            } else {
                cv.circle(bx as f32, (y + 25) as f32, 1.2, 0x3a5868, 0.8);
            }
        }
        if d.hurt > 0 {
            let a = d.hurt as f32 / 8.0 * 0.25;
            for k in 0..6 {
                cv.blend_rect(0, k * 2, SCREEN_W, 2, 0xa01010, a * (1.0 - k as f32 / 6.0));
                cv.blend_rect(0, SCREEN_H - 2 - k * 2, SCREEN_W, 2, 0xa01010, a * (1.0 - k as f32 / 6.0));
            }
        }
    }

    pub(super) fn draw_pack(&self, cv: &mut Canvas) {
        use crate::render::hud::{panel_a, DIM, INK};
        let pack = &self.world.captain.pack;
        let slots = pack.slot_limit() as i32;
        let (cols, sz) = (4, 15);
        let rows = (slots + cols - 1) / cols;
        let w = cols * sz + 18;
        // a line for the armor you wear, if any
        let worn = if pack.armor.is_some() { 10 } else { 0 };
        let h = rows * sz + 42 + worn;
        let x = SCREEN_W - w - 6;
        let y = SCREEN_H - h - 22;
        panel_a(cv, x, y, w, h, 0.82);
        cv.text(x + 4, y + 3, "PACK", INK);
        let (load, cap) = (pack.load(), pack.capacity());
        cv.text(x + 30, y + 3, &format!("{}/{}wt", load, cap), if load >= cap { 0xffb070 } else { DIM });
        let bag = pack.bag.map(|b| b.name().split(' ').next().unwrap_or("").to_lowercase()).unwrap_or("no bag".into());
        cv.text(x + 4, y + 13, &format!("Lv{} {}", self.world.level(), bag), GOLD);
        cv.text(x + 4, y + 23, &format!("{} arrows", pack.quiver), if pack.quiver > 0 { INK } else { DIM });
        if let Some(a) = pack.armor {
            // the suit you wear, on its own line ("bronze", "mail", "deep plate")
            cv.text(x + 4, y + 33, &a.name().to_lowercase().replace(" armor", "").replace("-iron", ""), GOLD);
        }
        let y = y + 22 + worn;
        for k in 0..slots as usize {
            let (cx, cy) = (x + 9 + (k as i32 % cols) * sz, y + 14 + (k as i32 / cols) * sz);
            cv.rect(cx, cy, sz - 1, sz - 1, 0x3a362e);
            if let Some(t) = pack.slots.get(k) {
                Self::draw_thing(cv, *t, cx, cy);
                // the use bar along the bottom of anything that wears (`tools::TOOLS`)
                if let Some(left) = pack.slot_wear(k) {
                    Self::draw_wear(cv, cx + 1, cy + sz - 4, sz - 3, left);
                }
            }
        }
    }

    /// A thing's little picture, drawn into the 15-pixel square at (`cx`, `cy`): the pack,
    /// the inventory grid and the hotbar all use it.
    pub(super) fn draw_thing(cv: &mut Canvas, t: Thing, cx: i32, cy: i32) {
        match t {
            Thing::Branch => {
                for d in 0..9 {
                    cv.fill_rect(cx + 2 + d, cy + 11 - d, 2, 2, t.color());
                }
            }
            Thing::Stone => cv.circle(cx as f32 + 7.0, cy as f32 + 7.5, 4.5, t.color(), 1.0),
            Thing::Grass => {
                // a twist of twine
                for d in 0..10 {
                    let yy = cy + 3 + d;
                    cv.fill_rect(cx + 5 + ((d / 2) % 2) * 2, yy, 2, 1, t.color());
                    cv.fill_rect(cx + 8 - ((d / 2) % 2) * 2, yy, 2, 1, 0x7a9a40);
                }
            }
            Thing::StoneAxe => {
                for d in 0..10 {
                    cv.fill_rect(cx + 3 + d, cy + 12 - d, 2, 2, 0x8a6238);
                }
                cv.fill_rect(cx + 8, cy + 2, 6, 5, 0x9a968c);
            }
            Thing::Berries | Thing::Produce | Thing::Limes => {
                for (dx, dy) in [(4, 5), (8, 4), (6, 8), (10, 8), (5, 11)] {
                    cv.circle((cx + dx) as f32, (cy + dy) as f32, 2.0, t.color(), 1.0);
                }
            }
            Thing::Meat => {
                cv.circle(cx as f32 + 7.0, cy as f32 + 7.0, 4.5, t.color(), 1.0);
                cv.fill_rect(cx + 9, cy + 9, 4, 2, 0xe8e0d0);
            }
            Thing::Apple | Thing::Coconut => {
                cv.circle(cx as f32 + 7.0, cy as f32 + 8.0, 4.0, t.color(), 1.0);
                cv.fill_rect(cx + 7, cy + 2, 1, 3, 0x5a3a1c);
            }
            Thing::Hide => {
                cv.fill_rect(cx + 3, cy + 3, 9, 9, t.color());
                cv.fill_rect(cx + 2, cy + 2, 2, 2, t.color());
                cv.fill_rect(cx + 11, cy + 11, 2, 2, t.color());
            }
            Thing::SaltedMeat => {
                cv.circle(cx as f32 + 7.0, cy as f32 + 7.0, 4.5, t.color(), 1.0);
                for (dx, dy) in [(5, 5), (8, 7), (6, 9)] {
                    cv.fill_rect(cx + dx, cy + dy, 1, 1, 0xffffff);
                }
            }
            Thing::IronAxe => {
                for d in 0..10 {
                    cv.fill_rect(cx + 3 + d, cy + 12 - d, 2, 2, 0x8a6238);
                }
                cv.fill_rect(cx + 8, cy + 1, 6, 6, 0x8a8f98);
            }
            Thing::Sword => {
                for d in 0..9 {
                    cv.fill_rect(cx + 4 + d, cy + 10 - d, 2, 2, t.color());
                }
                cv.fill_rect(cx + 2, cy + 10, 5, 2, 0x8a6238);
                cv.fill_rect(cx + 3, cy + 8, 2, 5, 0xc0a040);
            }
            Thing::Bow => {
                for d in 0..11 {
                    let bend = [0, 1, 2, 2, 3, 3, 3, 2, 2, 1, 0][d as usize];
                    cv.fill_rect(cx + 4 + bend, cy + 2 + d, 2, 1, t.color());
                }
                cv.fill_rect(cx + 4, cy + 2, 1, 11, 0xe8e0c8);
            }
            Thing::Spear => {
                for d in 0..11 {
                    cv.fill_rect(cx + 2 + d, cy + 13 - d, 1, 1, t.color());
                }
                cv.fill_rect(cx + 12, cy + 1, 2, 3, 0x9a968c);
                cv.fill_rect(cx + 11, cy + 2, 2, 2, 0x9a968c);
            }
            Thing::WoodAxe => {
                for d in 0..10 {
                    cv.fill_rect(cx + 3 + d, cy + 12 - d, 2, 2, 0x8a6238);
                }
                // a split wedge of pale wood for a head
                cv.fill_rect(cx + 9, cy + 2, 4, 5, t.color());
                cv.fill_rect(cx + 8, cy + 3, 1, 3, 0x6a4a28);
            }
            Thing::StonePick | Thing::IronPick | Thing::SteelPick | Thing::WoodPick => {
                for d in 0..10 {
                    cv.fill_rect(cx + 3 + d, cy + 12 - d, 2, 2, 0x8a6238);
                }
                // the head: a point either way across the haft
                for d in 0..4 {
                    cv.fill_rect(cx + 6 + d, cy + 1 + d, 2, 2, t.color());
                    cv.fill_rect(cx + 10 + d, cy + 5 + d, 1, 1, t.color());
                }
            }
            Thing::Leather | Thing::Sealskin => {
                // a cured skin, edges trimmed square, stitched along one side
                cv.fill_rect(cx + 3, cy + 3, 9, 9, t.color());
                for d in 0..4 {
                    cv.fill_rect(cx + 4 + d * 2, cy + 4, 1, 1, 0xd8c8a0);
                }
            }
            Thing::ScaledHide => {
                cv.fill_rect(cx + 3, cy + 3, 9, 9, t.color());
                for (dx, dy) in [(4, 4), (8, 4), (6, 7), (10, 7), (4, 10), (8, 10)] {
                    cv.fill_rect(cx + dx, cy + dy, 2, 2, 0x8a9a5a);
                }
            }
            Thing::Fur => {
                cv.fill_rect(cx + 3, cy + 3, 9, 9, t.color());
                for d in 0..4 {
                    cv.fill_rect(cx + 4 + d * 2, cy + 2, 1, 2, 0xb09070);
                    cv.fill_rect(cx + 4 + d * 2, cy + 11, 1, 2, 0xb09070);
                }
            }
            Thing::Bolas => {
                for (dx, dy) in [(3, 11), (11, 11), (7, 3)] {
                    cv.line(cx + 7, cy + 8, cx + dx, cy + dy, 0x8a6a4a);
                    cv.circle((cx + dx) as f32, (cy + dy) as f32, 2.0, 0x9a968c, 1.0);
                }
            }
            Thing::Wheelbarrow => {
                cv.fill_rect(cx + 2, cy + 4, 9, 5, t.color());
                cv.rect(cx + 2, cy + 4, 9, 5, 0x5a4a2a);
                cv.circle(cx as f32 + 11.0, cy as f32 + 10.5, 2.5, 0x9a968c, 1.0);
                cv.fill_rect(cx + 1, cy + 9, 1, 4, 0x5a4a2a);
            }
            Thing::Spyglass => {
                // a brass tube drawn out in three, lying corner to corner, the lens catching
                // the light at the wide end
                for d in 0..11 {
                    let w = if d < 4 { 3 } else { 2 };
                    let col = if d == 4 || d == 8 { 0x7a5a28 } else { t.color() };
                    cv.fill_rect(cx + 2 + d, cy + 12 - d, w, w, col);
                }
                cv.fill_rect(cx + 2, cy + 11, 3, 3, 0x5a4a2a);
                cv.fill_rect(cx + 12, cy + 2, 1, 1, 0xd8f0ff);
            }
            Thing::Goods(_) => {
                cv.fill_rect(cx + 2, cy + 4, 11, 6, t.color());
                cv.rect(cx + 2, cy + 4, 11, 6, 0x3a2a1a);
            }
        }
    }

    /// A tool's use bar: green when fresh, yellow at half, red when it's about to shatter.
    pub(super) fn draw_wear(cv: &mut Canvas, x: i32, y: i32, w: i32, left: f32) {
        let col = if left > 0.5 {
            0x6ac05a
        } else if left > 0.2 {
            0xe0c040
        } else {
            0xe04a3a
        };
        cv.fill_rect(x, y, w, 2, 0x1a1814);
        cv.fill_rect(x, y, ((w as f32 * left).ceil() as i32).clamp(1, w), 2, col);
    }

    /// The shipwright: pick a hull to lay down, or bring materials for the one on the slip.
    pub(super) fn draw_wright(&self, cv: &mut Canvas) {
        use crate::render::hud::{bar, DIM, GOLD, INK};
        let hub = self.walker.as_ref().map(|w| w.hub).unwrap_or(0);
        let (w, h) = (480, 210);
        let (x, y) = ((SCREEN_W - w) / 2, 50);
        crate::render::hud::window(cv, x, y, w, h, &format!("THE SHIPWRIGHT · {} slip", self.world.terrain.hub_name(hub)), "[E/Esc] leave");
        let have = |i: Item| -> u32 {
            let pack = self.world.captain.pack.count(Thing::Goods(i)) as u32;
            let hold = self.world.moored(hub).map(|s| s.hold.get(i)).unwrap_or(0);
            pack + self.world.captain.storage[hub].get(i) + hold
        };
        match self.world.project(hub) {
            None => {
                cv.text(x + 10, y + 26, "\"Bring me the timber and I'll build her. What'll it be?\"", INK);
                for (k, hk) in crate::shipyard::hub_hulls().iter().enumerate() {
                    let yy = y + 44 + k as i32 * 34;
                    if k == self.wright_sel {
                        cv.fill_rect(x + 4, yy - 2, w - 8, 32, 0x2c3a40);
                    }
                    cv.text(x + 10, yy, hk.spec().name, INK);
                    let cost = build_cost(*hk);
                    let parts: Vec<String> = cost.iter().map(|(i, n)| format!("{} {}", n, i.short())).collect();
                    cv.text(x + 80, yy, &parts.join(" · "), DIM);
                    let ready = cost.iter().all(|&(i, n)| have(i) >= n);
                    cv.text(x + 80, yy + 11, if ready { "you have all of it" } else { "materials can come in bit by bit" }, if ready { 0x8fd08a } else { DIM });
                }
                cv.text(x + 10, y + h - 14, "[W/S] choose   [Enter] lay the keel", DIM);
            }
            Some(p) => {
                cv.text(x + 10, y + 26, &format!("The {} {}: {}", p.kind.spec().name, p.name, p.stage()), INK);
                bar(cv, x + 10, y + 38, w - 20, 7, p.progress(), GOLD);
                cv.text(x + 10, y + 52, "Material", DIM);
                cv.text(x + 150, y + 52, "built in", DIM);
                cv.text(x + 260, y + 52, "you have (pack · storage · hold)", DIM);
                for (k, (item, need, got)) in p.bill().into_iter().enumerate() {
                    let yy = y + 64 + k as i32 * 11;
                    let done = got >= need;
                    cv.text(x + 10, yy, item.name(), if done { 0x8fd08a } else { INK });
                    cv.text(x + 150, yy, &format!("{:3} / {}", got.min(need), need), if done { 0x8fd08a } else { INK });
                    cv.text(x + 260, yy, &format!("{}", have(item)), if have(item) > 0 && !done { GOLD } else { DIM });
                }
                cv.text(x + 10, y + h - 14, "[Enter] hand over what you have", DIM);
            }
        }
    }
}

/// The harbor plan's size on the chart, in pixels.
pub const HARBOR_PLAN_PX: i32 = 128;
/// How far off a hub's shore its plan shows on the chart.
const HARBOR_PLAN_RANGE: f32 = 40.0;

/// A place's name on the harbor plan beside its mark, moved down past any name already there.
fn plan_label(cv: &mut Canvas, taken: &mut Vec<(i32, i32, i32)>, q: (i32, i32), t: &str, col: u32) {
    let tw = font::width(t);
    let mut x = q.0 + 4;
    if x + tw > q.0 + 4 + 200 {
        x = q.0 - 4 - tw;
    }
    let mut y = q.1 - 4;
    let mut guard = 0;
    while taken.iter().any(|&(ax, ay, aw)| x < ax + aw && ax < x + tw && (y - ay).abs() < 9) && guard < 6 {
        y += 9;
        guard += 1;
    }
    taken.push((x, y, tw));
    cv.text_sh(x, y, t, col);
}
