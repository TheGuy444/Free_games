//! Drawing the dock menus: storage, the barter board, workbench, general store, shipwright, courier, shipyard, fields, refits and defences.

use super::*;

/// Where the dock and store window sits: (x, y, w, h).
const DOCK_RECT: (i32, i32, i32, i32) = (40, 18, 560, 324);

impl Game {
    pub(super) fn draw_dock(&self, cv: &mut Canvas, site: DockSite) {
        let (x, y, w, h) = DOCK_RECT;
        let title = match site {
            DockSite::Hub(hh) if self.walker.is_some() => {
                let c = &self.world.terrain.atlas.crowns[hh];
                format!("CROWN STORE · {} · goods load straight into your hold", c.name())
            }
            DockSite::Hub(hh) => {
                let c = &self.world.terrain.atlas.crowns[hh];
                format!("{} · Crown hub of the {}", c.name().to_uppercase(), c.spec().character)
            }
            DockSite::Cove(i) => format!("{} · your cove", self.world.terrain.islands[i].name),
        };
        hud::window(cv, x, y, w, h, &title, if self.walker.is_some() { "[Esc] back outside" } else { "[Esc] cast off" });
        let tabs: &[&str] = match site {
            DockSite::Hub(_) => &["1 Storage", "2 Barter", "3 Workbench", "4 Shipwright", "5 Courier", "6 General", "7 Bounties", "8 Orders"],
            DockSite::Cove(_) => &["1 Warehouse", "2 Shipyard", "3 Fields", "4 Refits", "5 Defences"],
        };
        // the tabs share the width out evenly, the spare room padding each
        let room = w - 20;
        let text_w: i32 = tabs.iter().map(|t| font::width(t)).sum();
        let gap = 3;
        let pad = ((room - text_w - gap * (tabs.len() as i32 - 1)) / tabs.len() as i32).clamp(4, 16);
        let mut tx = x + 10;
        for (k, t) in tabs.iter().enumerate() {
            let tw = font::width(t) + pad;
            let sel = k == self.ui.tab;
            cv.fill_rect(tx, y + 23, tw, 12, if sel { 0x5a4a22 } else { 0x1a2430 });
            if sel {
                cv.fill_rect(tx, y + 34, tw, 1, GOLD);
            }
            cv.text(tx + pad / 2, y + 26, t, if sel { GOLD } else { DIM });
            tx += tw + gap;
        }
        if tx + 6 + font::width("Q/E tabs") < x + w - 10 {
            cv.text(tx + 6, y + 26, "Q/E tabs", 0x5a6a72);
        }
        let (bx, by) = (x + 10, y + 40);
        match (site, self.ui.tab) {
            (_, 0) => self.draw_storage(cv, bx, by, site),
            (DockSite::Hub(_), 1) => self.draw_board(cv, bx, by),
            (DockSite::Hub(_), 2) => self.draw_workbench(cv, bx, by),
            (DockSite::Hub(_), 3) => self.draw_shipwright(cv, bx, by),
            (DockSite::Hub(_), 4) => self.draw_courier(cv, bx, by),
            (DockSite::Hub(h), 5) => self.draw_general(cv, bx, by, h),
            (DockSite::Hub(h), 6) => self.draw_bounties(cv, bx, by, h),
            (DockSite::Hub(h), 7) => self.draw_orders(cv, bx, by, h),
            (DockSite::Cove(i), 1) => self.draw_shipyard(cv, bx, by, i),
            (DockSite::Cove(i), 2) => self.draw_fields(cv, bx, by, i),
            (DockSite::Cove(i), 3) => self.draw_refits(cv, bx, by, i),
            (DockSite::Cove(i), 4) => self.draw_defences(cv, bx, by, i),
            _ => {}
        }
        // the foot of the window: the last thing that happened, and the harbor master's clock
        // on a big hull, side by side
        let harbor = self.world.player_ship().filter(|s| s.spec().deep && matches!(site, DockSite::Hub(_))).map(|_| {
            let left = crate::world::BIG_HULL_DOCK_LIMIT.saturating_sub(self.world.dock_ticks);
            format!("Harbor master: big hull out in {}s", (left as f32 * TICK_SECS) as u32)
        });
        if self.ui.note.is_some() || harbor.is_some() {
            cv.blend_rect(x + 6, y + h - 18, w - 12, 12, 0x0c1620, 0.95);
            cv.fill_rect(x + 6, y + h - 19, w - 12, 1, 0x3a3226);
        }
        let hw = harbor.as_ref().map(|t| font::width(t) + 16).unwrap_or(0);
        if let Some(t) = &harbor {
            cv.text(x + w - 10 - font::width(t), y + h - 15, t, 0xffb070);
        }
        if let Some((n, ok)) = &self.ui.note {
            cv.text(x + 10, y + h - 15, &hud::fit_px(n, w - 20 - hw), if *ok { GREEN } else { 0xffb070 });
        }
    }

    pub(super) fn row_bg(cv: &mut Canvas, x: i32, y: i32, w: i32, sel: bool) {
        if sel {
            cv.fill_rect(x - 2, y - 2, w, 11, 0x3a3220);
            cv.text(x - 8, y, "▶", GOLD);
        }
    }

    pub(super) fn draw_storage(&self, cv: &mut Canvas, x: i32, y: i32, site: DockSite) {
        let w = &self.world;
        let store = match site {
            DockSite::Hub(h) => &w.captain.storage[h],
            DockSite::Cove(i) => match w.coves.iter().find(|c| c.island == i) {
                Some(c) => &c.warehouse,
                None => return,
            },
        };
        let sname = match site {
            DockSite::Hub(_) => "Hub storage (can't be raided)",
            DockSite::Cove(_) => "Warehouse (raiders can sack it)",
        };
        let ship = w.player_ship();
        cv.text(x + 6, y, "Item", DIM);
        cv.text(x + 150, y, "◀ Hold", DIM);
        cv.text(x + 230, y, &format!("{} ▶", sname), DIM);
        cv.text(x + 112, y, "wt", DIM);
        // a window on the list, scrolled to keep the pick in view
        const ROW: i32 = 9;
        let shown = ((DOCK_RECT.1 + DOCK_RECT.3 - 44 - (y + 12)) / ROW).max(4) as usize;
        let top = self.ui.sel.saturating_sub(shown / 2).min(ITEM_COUNT.saturating_sub(shown));
        if top > 0 {
            cv.text(x + 60, y + 4, "^ more", DIM);
        }
        for (row, (k, it)) in ALL_ITEMS.iter().enumerate().skip(top).take(shown).enumerate() {
            let yy = y + 12 + row as i32 * ROW;
            if k == self.ui.sel {
                cv.fill_rect(x + 2, yy - 1, 300, 9, 0x3a3220);
                cv.text(x - 4, yy, "▶", GOLD);
            }
            cv.fill_rect(x + 6, yy, 6, 6, it.color());
            cv.text(x + 16, yy, it.name(), INK);
            cv.text(x + 112, yy, &format!("{:>2}", it.weight()), DIM);
            let hq = ship.map(|s| s.hold.get(*it)).unwrap_or(0);
            cv.text(x + 160, yy, &format!("{:>4}", hq), if hq > 0 { INK } else { 0x4a4a4a });
            let sq = store.get(*it);
            cv.text(x + 240, yy, &format!("{:>4}", sq), if sq > 0 { INK } else { 0x4a4a4a });
        }
        if top + shown < ITEM_COUNT {
            cv.text(x + 16, y + 12 + shown as i32 * ROW, &format!("v {} more", ITEM_COUNT - top - shown), DIM);
        }
        let yy = y + 12 + shown as i32 * ROW + 11;
        if let Some(s) = ship {
            let load = s.hold.load();
            cv.text(
                x + 6,
                yy,
                &format!("Hold {}/{} wt · courier carries {} wt max", load, s.haul(), crate::world::COURIER_HOLD_CAP),
                if load > crate::world::COURIER_HOLD_CAP { 0xffb070 } else { DIM },
            );
        }
        cv.text(x + 6, yy + 11, "←/→ move 1 (Shift 10)   [R] restock supplies & shot   [X] unload cargo", DIM);
        cv.text(x + 340, y + 12, "Crew upkeep each voyage:", DIM);
        cv.text(x + 340, y + 23, "1 ration per 4 crew", INK);
        cv.text(x + 340, y + 34, "1 rum per 8 crew", INK);
        cv.text(x + 340, y + 45, "(fish can replace rations)", DIM);
        for (k, l) in ["Food spoils: fish fast,", "rations slowly. 1 salt", &format!("keeps {} food: buy it on", crate::items::SALT_KEEPS), "the barter board."]
            .iter()
            .enumerate()
        {
            cv.text(x + 340, y + 62 + k as i32 * 11, l, DIM);
        }
        if let Some(s) = ship {
            let food = s.hold.get(Item::Fish) + s.hold.get(Item::Rations);
            let kept = s.hold.salt_cover().min(food);
            cv.text(x + 340, y + 110, &format!("Hold: {}/{} food salted", kept, food), if kept < food { 0xffb070 } else { 0x8fd08a });
        }
    }

    pub(super) fn draw_board(&self, cv: &mut Canvas, x: i32, y: i32) {
        let w = &self.world;
        if let Some(f) = &self.ui.form {
            cv.text_sh(x + 6, y, "POST AN OFFER — goods go into escrow from your storage", GOLD);
            let fields = [
                format!("You give:   {}", ALL_ITEMS[f.give].name()),
                format!("  per lot:  {}", f.give_qty),
                format!("You want:   {}", ALL_ITEMS[f.want].name()),
                format!("  per lot:  {}", f.want_qty),
                format!("Lots:       {}", f.lots),
            ];
            for (k, l) in fields.iter().enumerate() {
                let yy = y + 16 + k as i32 * 13;
                Self::row_bg(cv, x + 12, yy, 260, k == f.field);
                cv.text(x + 14, yy, l, INK);
            }
            let give = ALL_ITEMS[f.give];
            let want = ALL_ITEMS[f.want];
            cv.text(
                x + 14,
                y + 90,
                &format!("Escrow: {} {} (you have {})", f.give_qty * f.lots, give.name(), w.captain.storage[w.docked_hub()].get(give)),
                DIM,
            );
            cv.text(x + 14, y + 101, "↑/↓ field  ←/→ change (Shift 10)  [Enter] post  [Esc] back", DIM);
            self.draw_history(cv, x + 290, y + 16, give, want);
            return;
        }
        cv.text(x + 6, y, "Offers (item for item; whole or partial lots; ~1% Crown tax in kind each side)", DIM);
        let offers = self.sorted_offers();
        let max_rows = 15;
        let start = self.ui.sel.saturating_sub(max_rows - 1);
        for (row, id) in offers.iter().enumerate().skip(start).take(max_rows) {
            let o = w.boards[w.docked_hub()].offers.iter().find(|o| o.id == *id).unwrap();
            let yy = y + 12 + (row - start) as i32 * 11;
            Self::row_bg(cv, x + 4, yy, 312, row == self.ui.sel);
            let mine = o.poster == Poster::Player;
            let who = match &o.poster {
                Poster::Npc(n) => n.clone(),
                Poster::Player => "YOU".into(),
            };
            cv.text(x + 6, yy, &format!("{:<12}", &who[..who.len().min(12)]), if mine { CYAN } else { DIM });
            let t = format!("{} {} for {} {}", o.give_lot, o.give.name(), o.want_lot, o.want.name());
            cv.fill_rect(x + 82, yy, 5, 5, o.give.color());
            cv.text(x + 90, yy, &t, INK);
            cv.text(x + 284, yy, &format!("x{}", o.lots), DIM);
        }
        if offers.is_empty() {
            cv.text(x + 6, y + 14, "No offers right now.", DIM);
        }
        cv.text(x + 6, y + 12 + max_rows as i32 * 11 + 6, "[Enter] fill 1 lot  Shift+[Enter] all you can  [N] new offer  [X] cancel yours", DIM);
        if let Some(o) = offers.get(self.ui.sel).and_then(|id| w.boards[w.docked_hub()].offers.iter().find(|o| o.id == *id)) {
            let px = x + 326;
            cv.text_sh(px, y + 12, "Selected", GOLD);
            if o.poster == Poster::Player {
                cv.text(px, y + 24, "Your offer, in escrow.", CYAN);
            } else {
                cv.text(px, y + 24, &format!("You pay {} {}", o.want_lot, o.want.name()), INK);
                cv.text(px, y + 35, &format!("You get {} {}", o.give_lot, o.give.name()), INK);
                let have = w.captain.storage[w.docked_hub()].get(o.want);
                let can = (have / o.want_lot).min(o.lots);
                cv.text(px, y + 46, &format!("In storage: {} → {} lot(s)", have, can), if can > 0 { GREEN } else { 0xffb070 });
            }
            self.draw_history(cv, px, y + 64, o.give, o.want);
        }
    }

    pub(super) fn draw_history(&self, cv: &mut Canvas, x: i32, y: i32, a: Item, b: Item) {
        cv.text_sh(x, y, "Recent trades, this pair", GOLD);
        let h = self.world.boards[self.world.docked_hub()].history_for(a, b, 7);
        if h.is_empty() {
            cv.text(x, y + 12, "none yet", DIM);
        }
        for (k, t) in h.iter().enumerate() {
            let ago = ((self.world.tick.saturating_sub(t.tick)) as f32 * TICK_SECS / 60.0) as u32;
            cv.text(x, y + 12 + k as i32 * 10, &format!("{} {} for {} {}", t.a_qty, t.a.short(), t.b_qty, t.b.short()), INK);
            cv.text(x + 150, y + 12 + k as i32 * 10, &format!("{}m", ago), DIM);
        }
        cv.text(x, y + 88, "The board never shows a price.", 0x5a6a72);
        cv.text(x, y + 98, "Whatever you all trade in is money.", 0x5a6a72);
    }

    pub(super) fn draw_workbench(&self, cv: &mut Canvas, x: i32, y: i32) {
        let st = &self.world.captain.storage[self.world.docked_hub()];
        cv.text(x + 6, y, "Public starter workbench — uses goods in this hub's storage", DIM);
        for (k, r) in RECIPES.iter().enumerate() {
            let yy = y + 14 + k as i32 * 13;
            Self::row_bg(cv, x + 4, yy, 490, k == self.ui.sel);
            let ok = st.has_all(r.cost);
            cv.text(x + 6, yy, r.name, if ok { INK } else { DIM });
            cv.text(x + 130, yy, &format!("→ {} {}", r.out.1, r.out.0.name()), INK);
            cv.text(x + 250, yy, &crate::items::cost_str(r.cost), if ok { GREEN } else { 0x8a6a5a });
        }
        let mut yy = y + 14 + RECIPES.len() as i32 * 13 + 4;
        for (j, hk) in yard_hulls(IslandKind::Hub).iter().enumerate() {
            let k = RECIPES.len() + j;
            Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == k);
            let cost = build_cost(*hk);
            let ok = st.has_all(&cost);
            cv.text(x + 6, yy, &format!("Build a {}", hk.spec().name), if ok { GOLD } else { DIM });
            cv.text(x + 130, yy, &crate::items::cost_str(&cost), if ok { GREEN } else { 0x8a6a5a });
            yy += 13;
        }
        cv.text(x + 6, yy + 3, "Starter benches build up to a Sloop. Bigger hulls need a cove's yard in the Deep:", DIM);
        cv.text(x + 6, yy + 14, "Islet: Brigantine · Isle: Frigate · Stronghold: Galleon.  [Enter] make  Shift: x5", DIM);
    }

    /// The Crown general store: tools, weapons, arrows and salt, paid for in goods from
    /// storage (and the hold), delivered to your pack.
    pub(super) fn draw_general(&self, cv: &mut Canvas, x: i32, y: i32, hub: usize) {
        let st = &self.world.captain.storage[hub];
        let hold = self.world.moored(hub).map(|s| s.hold.clone()).unwrap_or_default();
        cv.text(x + 6, y, "Crown general store: goods from storage or your hold, delivered to your pack", DIM);
        for (k, wr) in crate::gear::WARES.iter().enumerate() {
            let yy = y + 14 + k as i32 * 13;
            Self::row_bg(cv, x + 4, yy, 490, k == self.ui.sel);
            let locked = self.world.level() < wr.level;
            let out = self.world.store_can_make(hub, &crate::privateers::ware_draw(wr.make)).is_err();
            let ok = !locked && !out && wr.cost.iter().all(|&(i, n)| st.get(i) + hold.get(i) >= n);
            cv.text(x + 6, yy, wr.name, if ok { INK } else { DIM });
            if out {
                cv.text(x + 170, yy, "out of stock: the Crown's posted for more (tab 8)", RED);
            } else if locked {
                cv.text(x + 170, yy, &format!("captain's level {}", wr.level), 0x8a6a5a);
            } else {
                cv.text(x + 170, yy, &crate::items::cost_str(wr.cost), if ok { GREEN } else { 0x8a6a5a });
            }
        }
        let pack = &self.world.captain.pack;
        let yy = y + 18 + crate::gear::WARES.len() as i32 * 13;
        cv.text(
            x + 6,
            yy,
            &format!(
                "Captain's level {} · {} · pack {}/{} slots, {}/{} wt · {} arrows",
                self.world.level(),
                pack.bag.map(|b| b.name()).unwrap_or("no bag"),
                pack.slots.len(),
                pack.slot_limit(),
                pack.load(),
                pack.capacity(),
                pack.quiver
            ),
            INK,
        );
        cv.text(x + 6, yy + 12, "Bags aren't sold: make them yourself [K] ashore, grass satchel up to the kraken bag.", DIM);
        cv.text(x + 6, yy + 24, "Salt meat by hand: 3 meat + 1 salt = 3 salted meat that keeps.  [Enter] buy", DIM);
    }

    pub(super) fn draw_shipwright(&self, cv: &mut Canvas, x: i32, y: i32) {
        let w = &self.world;
        let has_real = w.player_ship().map(|s| !s.is_longboat()).unwrap_or(false);
        let mut yy = y + 12;
        if !has_real {
            Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == 0);
            cv.text(x + 6, yy, "Claim the free starter cutter", GOLD);
            cv.text(x + 200, yy, "(always available — nobody is ever stranded)", DIM);
        } else {
            let (wood, rope) = w.repair_cost();
            Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == 0);
            cv.text(x + 6, yy, "Repair", INK);
            let col = if wood + rope == 0 { DIM } else { INK };
            cv.text(x + 70, yy, &format!("needs {} timber (pine/hardwood), {} hemp/cotton", wood, rope), col);
        }
        yy += 16;
        cv.text(x + 6, yy, "Hangar (ships laid up at a Crown hub are safe)", DIM);
        yy += 12;
        if w.captain.hangar.is_empty() {
            cv.text(x + 12, yy, "empty", 0x4a4a4a);
        }
        for (k, s) in w.captain.hangar.iter().enumerate() {
            Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == k + 1);
            let here = s.hub == w.docked_hub();
            let at = if here { "[Enter] swap".to_string() } else { format!("laid up at {}", w.terrain.hub_name(s.hub)) };
            cv.text(x + 12, yy, &format!("{} {} — hold {} · {}", s.kind.spec().name, s.name, s.hold.load(), at), if here { INK } else { DIM });
            yy += 11;
        }
        if has_real {
            yy = self.draw_upgrades(cv, x, yy + 6, 1 + w.captain.hangar.len());
        }
        if let Some(s) = w.player_ship() {
            let yy = (y + 120).max(yy + 4);
            cv.text_sh(x + 6, yy, &format!("Sailing: {} {}", s.spec().name, s.name), GOLD);
            let sp = s.spec();
            cv.text(
                x + 6,
                yy + 12,
                &format!(
                    "Hull {:.0}/{:.0}  Sails {:.0}/{:.0}  Crew {:.0}  Guns {}/side  Hold {}",
                    s.hull_hp, sp.hull, s.sails_hp, sp.sails, sp.crew, sp.guns, sp.hold
                ),
                INK,
            );
            cv.text(x + 6, yy + 24, "NPC deckhands sign on free in port; you pay them in rations and rum.", DIM);
        }
    }

    /// The Crown bounty outpost: the pirate holds you've logged, and the bounties on them.
    pub(super) fn draw_bounties(&self, cv: &mut Canvas, x: i32, y: i32, h: usize) {
        let w = &self.world;
        cv.text(x + 6, y, "CROWN BOUNTY OUTPOST: post a bounty and Crown privateers hunt the band.", INK);
        cv.text(x + 6, y + 11, "Only islands in your log have coordinates. Stakes come from this hub's storage.", DIM);
        cv.text(x + 6, y + 22, "Purse paid here when the band is finished: all of it if you finish them, half otherwise.", DIM);
        let rows = w.bounty_board(h);
        let mut yy = y + 38;
        if rows.is_empty() {
            cv.text(x + 6, yy, "No pirate holds in your log. Sail out and find one: they're logged as you pass.", 0xffb070);
            yy += 12;
        }
        for (k, r) in rows.iter().enumerate().take(8) {
            let sel = k == self.ui.sel;
            Self::row_bg(cv, x + 6, yy, 490, sel);
            let isl = &w.terrain.islands[r.island].name;
            cv.text(x + 8, yy, &format!("{}  {}", isl, r.coords), if sel { GOLD } else { INK });
            let fleet = format!("{} · {} ship{} · {}", r.band_name, r.ships, if r.ships == 1 { "" } else { "s" }, r.flagship.spec().name);
            cv.text(x + 260, yy, &fleet, RED);
            yy += 10;
            let status = match (r.bounty, r.hunters_afloat) {
                (Some(_), n) if n > 0 => format!("bounty open · {} privateer{} out", n, if n == 1 { "" } else { "s" }),
                (Some(_), _) => format!("bounty open, privateers lost · [Enter] re-hire for {}", cost_short(&r.stake)),
                (None, _) => format!("[Enter] post for {}", cost_short(&r.stake)),
            };
            cv.text(x + 18, yy, &status, if r.bounty.is_some() { GREEN } else { DIM });
            cv.text(x + 260, yy, &format!("purse {}", cost_short(&r.purse)), 0xd8c27a);
            yy += 13;
        }
        let unknown = w.unlogged_holds();
        let foot = y + 196;
        if unknown > 0 {
            cv.text(x + 6, foot, &format!("Word is of {} more pirate hold{} you have no coordinates for.", unknown, if unknown == 1 { "" } else { "s" }), DIM);
        }
        if let Some(s) = w.outpost.settled.last() {
            let who = if s.by_you { "you claimed" } else { "informant's share" };
            cv.text(
                x + 6,
                foot + 11,
                &format!("Last paid: {} at {} ({}): {}", s.band_name, w.terrain.islands[s.island].name, who, cost_short(&s.paid)),
                0x9ad0a0,
            );
        }
    }

    /// The Crown orders board: the store's stock, what the Crown is short of and pays over the
    /// odds for, and the privateer companies that fetch it (and whether you're at war with them).
    pub(super) fn draw_orders(&self, cv: &mut Canvas, x: i32, y: i32, h: usize) {
        let w = &self.world;
        cv.text(x + 6, y, "CROWN STORE & ORDERS: what the store holds, and what it's short of.", INK);
        // the stock, two lines of it: red under the order line
        let stock = w.store_stock(h);
        let low = w.crown.cfg.low;
        let (mut sx, mut sy) = (x + 6, y + 12);
        for (item, have, par) in &stock {
            let t = format!("{} {}/{}", item.short(), have, par);
            let tw = font::width(&t) + 8;
            if sx + tw > x + 496 {
                sx = x + 6;
                sy += 10;
            }
            let c = if (*have as f32) < *par as f32 * low {
                RED
            } else if have < par {
                0xd8c27a
            } else {
                DIM
            };
            cv.text(sx, sy, &t, c);
            sx += tw;
        }
        let mut yy = sy + 14;
        let orders = w.order_board(h);
        if orders.is_empty() {
            cv.text(x + 6, yy, "No Crown orders open here: the store's well stocked.", DIM);
            yy += 12;
        }
        for (k, o) in orders.iter().enumerate().take(7) {
            let sel = k == self.ui.sel;
            Self::row_bg(cv, x + 6, yy, 490, sel);
            cv.text(x + 8, yy, &format!("Wanted: {} {}", o.left, o.item.name().to_lowercase()), if sel { GOLD } else { INK });
            cv.text(x + 170, yy, &format!("pays {}", cost_short(&o.pay)), 0xd8c27a);
            let who = match &o.runner {
                Some((ship, co)) => format!("the {} ({}) is fetching it", ship, co),
                None => "[Enter] fill it from storage or your hold".into(),
            };
            cv.text(x + 300, yy, &who, if o.runner.is_some() { DIM } else { GREEN });
            yy += 11;
        }
        yy += 4;
        cv.text(x + 6, yy, "PRIVATEER COMPANIES  [X] declare war on one, or pay for peace", INK);
        yy += 11;
        for (k, c) in w.crown.companies.iter().enumerate() {
            let sel = self.ui.sel == orders.len() + k;
            Self::row_bg(cv, x + 6, yy, 490, sel);
            let afloat = c.afloat();
            let build = c.build.as_ref().map(|b| format!(" · {} on the slip", b.kind.spec().name)).unwrap_or_default();
            cv.text(x + 8, yy, &format!("{} ({})", c.name, w.terrain.hub_name(c.hub)), if sel { GOLD } else { INK });
            cv.text(x + 230, yy, &format!("{} ships, {} at sea{}", c.fleet.len(), afloat, build), DIM);
            yy += 10;
            let mut wars: Vec<String> = c.wars.iter().filter_map(|x| w.band(x.band).map(|b| b.name.clone())).collect();
            if c.at_war_with_you {
                wars.insert(0, "YOU".into());
            }
            let line = if wars.is_empty() { "at peace".to_string() } else { format!("at war with {}", wars.join(", ")) };
            cv.text(
                x + 18,
                yy,
                &line,
                if c.at_war_with_you {
                    RED
                } else if wars.is_empty() {
                    DIM
                } else {
                    0xffb070
                },
            );
            yy += 11;
        }
    }

    pub(super) fn draw_courier(&self, cv: &mut Canvas, x: i32, y: i32) {
        let w = &self.world;
        let lines = [
            "The courier fleet carries you and your ship across the border.",
            "· One trip per 4 hours per captain, either direction (demo: 4 minutes).",
            "· Outbound: dropped at a random point in the Deep. ~60s of cover.",
            "· Inbound: fire a flare [F] near Crown waters; an escort picks you up.",
            "· Light holds only (a Schooner's hold). Never for deep hulls.",
        ];
        for (k, l) in lines.iter().enumerate() {
            cv.text(x + 6, y + k as i32 * 11, l, if k == 0 { INK } else { DIM });
        }
        let yy = y + 70;
        match w.courier_check() {
            Ok(()) => {
                cv.fill_rect(x + 4, yy - 3, 240, 13, 0x3a3220);
                cv.text_sh(x + 10, yy, "[Enter] Depart with the courier", GOLD);
            }
            Err(e) => {
                cv.text(x + 10, yy, &e, 0xffb070);
            }
        }
        cv.text(x + 6, yy + 24, "Or sail out yourself down either lane: open PvP the whole way to the Reef Line.", DIM);
    }

    pub(super) fn draw_shipyard(&self, cv: &mut Canvas, x: i32, y: i32, island: usize) {
        let w = &self.world;
        let cove = w.coves.iter().find(|c| c.island == island);
        let tier = w.terrain.islands[island].kind;
        let hulls = yard_hulls(tier);
        let mut yy = y + 12;
        for (k, hk) in hulls.iter().enumerate() {
            let cost = build_cost(*hk);
            let ok = cove.map(|c| c.warehouse.has_all(&cost)).unwrap_or(false);
            Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == k);
            cv.text(x + 6, yy, &format!("Build a {}", hk.spec().name), if ok { GOLD } else { DIM });
            cv.text(x + 16, yy + 10, &crate::items::cost_short(&cost), if ok { GREEN } else { 0x8a6a5a });
            yy += 24;
        }
        Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == hulls.len());
        let (wood, rope) = w.repair_cost();
        cv.text(x + 6, yy, "Careening beach: repair", INK);
        cv.text(x + 160, yy, &format!("{} timber, {} sailcloth/rope from the warehouse", wood, rope), DIM);
        let cap = hulls.last().map(|h| h.spec().name).unwrap_or("-");
        let lines = [
            format!("{} yards build hulls up to a {}. Materials come from the warehouse.", tier.name(), cap),
            "Frigates need ironwood; Galleons ironwood, deep-vein iron and silk canvas.".to_string(),
            "Your old ship stays moored here as a prize you own — and can lose.".to_string(),
        ];
        for (k, l) in lines.iter().enumerate() {
            cv.text(x + 6, yy + 20 + k as i32 * 11, l, DIM);
        }
    }

    pub(super) fn draw_fields(&self, cv: &mut Canvas, x: i32, y: i32, island: usize) {
        use crate::holdings::ALL_CROPS;
        let w = &self.world;
        let Some(h) = w.holding(island) else { return };
        let isl = &w.terrain.islands[island];
        let now = w.tick;
        cv.text(x + 6, y, &format!("{}: {}", isl.name, w.terrain.describe_land(island)), DIM);
        let mut yy = y + 14;
        for (k, f) in h.fields.iter().enumerate() {
            Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == k);
            cv.fill_rect(x + 6, yy, 6, 6, f.crop.color());
            let state = match f.growth(now) {
                None => format!("fallow · [Enter] sow ({} {} seed)", crate::holdings::SEED, f.crop.item().short().to_lowercase()),
                Some(g) if g >= 1.0 && f.rotting(now) => "RIPE and rotting! [Enter] harvest what's left".to_string(),
                Some(g) if g >= 1.0 => "ripe · [Enter] harvest".to_string(),
                Some(g) => format!("growing {:>3}%", (g * 100.0) as i32),
            };
            cv.text(x + 16, yy, &format!("Field {} · {}", k + 1, f.crop.name()), INK);
            cv.text(x + 150, yy, &state, if f.ripe(now) { GOLD } else { DIM });
            if let Some(g) = f.growth(now) {
                bar(cv, x + 16, yy + 9, 120, 3, g, if f.rotting(now) { 0x9a6a3a } else { 0x7ac04a });
            }
            yy += 18;
        }
        yy += 6;
        cv.text(x + 6, yy, &format!("How each crop does here, soil {:.1} (←/→ change a fallow field's crop):", w.field_fertility(island)), DIM);
        for (k, c) in ALL_CROPS.iter().enumerate() {
            let (t, n) = w.crop_terms(island, *c);
            let xx = x + 6 + k as i32 * 122;
            cv.fill_rect(xx, yy + 12, 6, 6, c.color());
            cv.text(xx + 9, yy + 12, &format!("{} ~{} in {}m", c.item().short(), n, (t as f32 * TICK_SECS / 60.0).round() as i32), INK);
        }
        let lines = [
            "Seed comes from the warehouse or your hold; harvests go to the warehouse.",
            "Grain feeds the crew and bakes into rations; hemp makes rope, cotton",
            "sailcloth, cane rum. [O] Hands farming: faster growth, they harvest and re-sow.",
            "Raiders take ripe crops and trample the rest. A ripe field left too long rots.",
        ];
        for (k, l) in lines.iter().enumerate() {
            cv.text(x + 6, yy + 30 + k as i32 * 11, l, DIM);
        }
    }

    /// The guns and plate rows (`upgrades`), the first at selection `first`. Returns the next y.
    fn draw_upgrades(&self, cv: &mut Canvas, x: i32, mut yy: i32, first: usize) -> i32 {
        use crate::upgrades::{upgrade_cost, ALL_UPGRADES};
        let w = &self.world;
        let Some(s) = w.player_ship() else { return yy };
        for (k, u) in ALL_UPGRADES.iter().enumerate() {
            let now = u.tier(s);
            let next = upgrade_cost(s, *u);
            let ok = next.as_ref().map(|(_, c)| w.upgrade_affordable(c)).unwrap_or(false);
            Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == first + k);
            cv.text(x + 6, yy, &format!("{}: {}", u.name(), u.tier_name(now)), if ok { GOLD } else { INK });
            match next {
                Some((t, c)) => {
                    cv.text(x + 160, yy, &format!("next {}: {}", u.tier_name(t).to_lowercase(), u.what(t)), DIM);
                    cv.text(x + 16, yy + 10, &crate::items::cost_short(&c), if ok { GREEN } else { 0x8a6a5a });
                }
                None => {
                    cv.text(x + 16, yy + 10, "the best there is", GREEN);
                }
            }
            yy += 24;
        }
        yy
    }

    pub(super) fn draw_refits(&self, cv: &mut Canvas, x: i32, y: i32, island: usize) {
        use crate::holdings::{refit_cost, ALL_REFITS, MAX_REFIT};
        let w = &self.world;
        let Some(s) = w.player_ship() else { return };
        cv.text(x + 6, y, &format!("Refit the {} ({}): your own shipwrights, your own materials", s.name, s.spec().name), DIM);
        let mut yy = y + 14;
        for (k, r) in ALL_REFITS.iter().enumerate() {
            let lvl = s.refits[r.idx()];
            let cost = refit_cost(s, *r);
            let ok = cost.as_ref().map(|c| w.cove_has(island, c)).unwrap_or(false);
            Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == k);
            cv.text(x + 6, yy, &format!("{} {}/{}", r.name(), lvl, MAX_REFIT), if ok { GOLD } else { INK });
            cv.text(x + 160, yy, r.what(), DIM);
            match cost {
                Some(c) => cv.text(x + 16, yy + 10, &crate::items::cost_short(&c), if ok { GREEN } else { 0x8a6a5a }),
                None => cv.text(x + 16, yy + 10, "done", GREEN),
            };
            yy += 24;
        }
        yy = self.draw_upgrades(cv, x, yy, ALL_REFITS.len());
        let lines = [
            format!("Hull {:.0}/{:.0} · haul {} wt · reloads {} ticks", s.hull_hp, s.max_hull(), s.haul(), w.reload_ticks(s)),
            "Materials come out of the warehouse first, then your hold. Bigger hulls take more.".to_string(),
            "Refits stay with the ship: in your hangar, your fleet, or if she's taken.".to_string(),
        ];
        for (k, l) in lines.iter().enumerate() {
            cv.text(x + 6, yy + 6 + k as i32 * 11, l, DIM);
        }
    }

    pub(super) fn draw_defences(&self, cv: &mut Canvas, x: i32, y: i32, island: usize) {
        use crate::holdings::{defence_cost, loot_factor, Defence};
        let w = &self.world;
        let Some(h) = w.holding(island) else { return };
        cv.text(
            x + 6,
            y,
            &format!("Raided {} time{} · pirate bands patrolling nearby come for your cove", h.raided, if h.raided == 1 { "" } else { "s" }),
            DIM,
        );
        let mut yy = y + 14;
        let rows = [
            (Defence::Stockade, format!("Stockade {}/2", h.stockade), "raiders take less, and take longer ashore"),
            (Defence::Battery, format!("Shore battery {}", if h.battery { "built" } else { "" }), "fires on raiders ashore (1 powder a shot)"),
        ];
        for (k, (d, name, what)) in rows.iter().enumerate() {
            let cost = defence_cost(*d, h);
            let ok = cost.as_ref().map(|c| w.cove_has(island, c)).unwrap_or(false);
            Self::row_bg(cv, x + 4, yy, 490, self.ui.sel == k);
            cv.text(x + 6, yy, name, if ok { GOLD } else { INK });
            cv.text(x + 160, yy, what, DIM);
            match cost {
                Some(c) => cv.text(x + 16, yy + 10, &crate::items::cost_short(&c), if ok { GREEN } else { 0x8a6a5a }),
                None => cv.text(x + 16, yy + 10, "done", GREEN),
            };
            yy += 24;
        }
        let share = (w.estate.cfg.loot_share * loot_factor(h.stockade) * 100.0) as i32;
        let raid = w.estate.raids.iter().find(|r| r.island == island);
        let status = match raid {
            Some(r) if r.landed.is_some() => format!("RAIDERS ASHORE from the {}! Drive them off!", w.ship(r.ship).map(|s| s.name.as_str()).unwrap_or("?")),
            Some(r) => format!("The {} is standing in to raid you!", w.ship(r.ship).map(|s| s.name.as_str()).unwrap_or("?")),
            None => "No raiders in sight.".to_string(),
        };
        let lines = [
            status,
            format!("A raid takes {}% of the warehouse, ripe crops and any ship of yours here.", share),
            "Drive them off: be at the dock, keep a consort on guard [V], or hole them.".to_string(),
            "Too late? The loot is in the raider's hold: run her down, board or sink her.".to_string(),
        ];
        for (k, l) in lines.iter().enumerate() {
            cv.text(x + 6, yy + 6 + k as i32 * 11, l, if k == 0 && raid.is_some() { RED } else { DIM });
        }
    }

    pub(super) fn draw_modal(&self, cv: &mut Canvas) {
        let w = &self.world;
        match &w.pstate {
            PlayerState::Captive { captor, ransom } => {
                let (x, y, ww, h) = (90, 96, 460, 144);
                hud::window(cv, x, y, ww, h, "CAUGHT IN YOUR LONGBOAT", "");
                let c = w.ship(*captor);
                let who = c.map(|c| format!("Captain {} of the {}", c.captain, c.name)).unwrap_or("Pirates".into());
                cv.text(x + 10, y + 26, &format!("{} holds you at sword-point.", who), INK);
                let afford = !ransom.is_empty() && w.captain.storage[w.captain.home].has_all(&ransom.iter().collect::<Vec<_>>());
                let home = w.terrain.hub_name(w.captain.home);
                let rs = ransom.iter().map(|(i, q)| format!("{} {}", q, i.name())).collect::<Vec<_>>().join(", ");
                cv.text(x + 10, y + 46, &format!("Ransom demanded (from your {} storage, via hub escrow):", home), DIM);
                cv.text(x + 18, y + 58, if rs.is_empty() { "— you have nothing worth taking —" } else { &rs }, GOLD);
                cv.text(x + 10, y + 80, "[Y] Pay — they let you go; you keep your charms and tattoos", if afford { INK } else { 0x5a5a5a });
                cv.text(x + 10, y + 92, &format!("[N] Walk the plank — respawn in {}, lose charms and tattoos", home), INK);
                let charms = w.captain.charms.iter().map(|c| c.name()).collect::<Vec<_>>().join(", ");
                cv.text(x + 10, y + 116, &format!("At stake: {}", if charms.is_empty() { "nothing".into() } else { charms }), DIM);
            }
            PlayerState::Captor { prisoner } => {
                let (x, y, ww, h) = (110, 110, 420, 100);
                hud::window(cv, x, y, ww, h, "A CAPTAIN AT YOUR MERCY", "");
                let cap = w.ship(*prisoner).map(|s| s.captain.clone()).unwrap_or_default();
                cv.text(x + 10, y + 28, &format!("Captain {} sits in the bilge of their longboat.", cap), INK);
                cv.text(x + 10, y + 46, &format!("[R] Ransom — goods sent to your {} storage by escrow", w.terrain.hub_name(w.captain.home)), INK);
                cv.text(x + 10, y + 58, "[K] Walk the plank — they lose their charms", INK);
            }
            _ => {}
        }
    }
}
