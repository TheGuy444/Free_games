//! Docked at a hub or cove: the dock menus' input (storage, barter board, shipwright, refits, modals).

use super::*;

impl Game {
    pub(super) fn modal_input(&mut self, inp: &Input) {
        match self.world.pstate.clone() {
            PlayerState::Captive { .. } => {
                if inp.pressed(Key::Y) {
                    self.world.pay_ransom();
                } else if inp.pressed(Key::N) {
                    self.world.walk_the_plank();
                    self.ui = DockUi { tab: 3, ..Default::default() };
                }
            }
            PlayerState::Captor { .. } => {
                if inp.pressed(Key::R) {
                    self.world.resolve_prisoner(true);
                } else if inp.pressed(Key::K) || inp.pressed(Key::Escape) {
                    self.world.resolve_prisoner(false);
                }
            }
            _ => {}
        }
        self.drain_events();
    }

    pub(super) fn note(&mut self, s: impl Into<String>, ok: bool) {
        self.ui.note = Some((s.into(), ok));
    }

    pub(super) fn dock_input(&mut self, inp: &Input, site: DockSite) {
        let shift = inp.down(Key::Shift);
        let n = if shift { 10 } else { 1 };
        let tabs = match site {
            DockSite::Hub(_) => 8,
            DockSite::Cove(_) => 5,
        };
        // forms capture input first
        if self.ui.form.is_some() {
            self.form_input(inp);
            return;
        }
        if self.walker.is_some() && inp.pressed(Key::Escape) {
            // back out of the store onto the street
            self.store_open = false;
            return;
        }
        if inp.pressed(Key::Escape) {
            if self.world.player == 0 {
                self.note("You need a ship — claim the free cutter at the Shipwright", false);
                self.ui.tab = 3;
            } else {
                self.world.undock();
                self.say("You cast off", MsgKind::Info);
            }
            return;
        }
        if matches!(site, DockSite::Cove(_)) && inp.pressed(Key::O) {
            let m = self.world.crew_order_toggle();
            self.note(m, true);
            self.drain_events();
            return;
        }
        for (k, key) in [Key::K1, Key::K2, Key::K3, Key::K4, Key::K5, Key::K6, Key::K7, Key::K8].iter().enumerate() {
            if inp.pressed(*key) && k < tabs {
                self.ui.tab = k;
                self.ui.sel = 0;
                self.ui.note = None;
            }
        }
        if inp.pressed(Key::Q) {
            self.ui.tab = (self.ui.tab + tabs - 1) % tabs;
            self.ui.sel = 0;
        }
        if inp.pressed(Key::E) {
            self.ui.tab = (self.ui.tab + 1) % tabs;
            self.ui.sel = 0;
        }
        let rows = self.dock_rows(site);
        if rows > 0 {
            if inp.pressed_rep(Key::Up) || inp.pressed_rep(Key::W) {
                self.ui.sel = (self.ui.sel + rows - 1) % rows;
            }
            if inp.pressed_rep(Key::Down) || inp.pressed_rep(Key::S) {
                self.ui.sel = (self.ui.sel + 1) % rows;
            }
            self.ui.sel = self.ui.sel.min(rows - 1);
        }
        let cove = match site {
            DockSite::Cove(i) => Some(i),
            _ => None,
        };
        let storage_tab = self.ui.tab == 0;
        if storage_tab && self.world.player != 0 {
            let item = ALL_ITEMS[self.ui.sel.min(ITEM_COUNT - 1)];
            if inp.pressed_rep(Key::Left) || inp.pressed_rep(Key::A) {
                let m = self.world.transfer(item, n, true, cove);
                if m == 0 {
                    self.note("Nothing to move, or the hold is full", false);
                } else {
                    self.sound.cue(crate::audio::Cue::PickUp(crate::audio::Pick::Item), None);
                }
            }
            if (inp.pressed_rep(Key::Right) || inp.pressed_rep(Key::D)) && self.world.transfer(item, n, false, cove) > 0 {
                self.sound.cue(crate::audio::Cue::PickUp(crate::audio::Pick::Item), None);
            }
            if inp.pressed(Key::R) {
                self.restock(cove);
            }
            if inp.pressed(Key::X) {
                self.deposit_cargo(cove);
            }
        }
        let enter = inp.pressed(Key::Enter) || inp.pressed(Key::Space);
        match (site, self.ui.tab) {
            (DockSite::Hub(h), 1) => {
                if inp.pressed(Key::N) {
                    self.ui.form = Some(OfferForm { give: 0, give_qty: 10, want: 6, want_qty: 2, lots: 1, field: 0 });
                }
                let offers = self.sorted_offers();
                if let Some(&id) = offers.get(self.ui.sel) {
                    if enter {
                        let lots = if shift { 999 } else { 1 };
                        let now = self.world.tick;
                        let w = &mut self.world;
                        match w.boards[h].fill(id, lots, &mut w.captain.storage[h], &mut w.rng, now) {
                            Ok(r) => {
                                let t = format!(
                                    "Traded {} {} for {} {} (Crown kept {})",
                                    r.paid,
                                    r.paid_item.name(),
                                    r.received,
                                    r.received_item.name(),
                                    r.tax_taken
                                );
                                // at the dockside store, what you buy goes straight into the hold
                                let t = if self.walker.is_some() && self.world.player != 0 {
                                    let n = self.world.transfer(r.received_item, r.received, true, None);
                                    format!("{} — {} loaded into the hold", t, n)
                                } else {
                                    t
                                };
                                self.note(t.clone(), true);
                                self.say(t, MsgKind::Good);
                                self.world.complete(5);
                                self.drain_events();
                            }
                            Err(e) => self.note(e, false),
                        }
                    }
                    if inp.pressed(Key::X) {
                        let w = &mut self.world;
                        if w.boards[h].cancel(id, &mut w.captain.storage[h]) {
                            self.note("Offer cancelled; escrow returned to storage", true);
                        }
                    }
                }
            }
            (DockSite::Hub(_), 2) => {
                if enter {
                    let times = if shift { 5 } else { 1 };
                    let hulls = yard_hulls(IslandKind::Hub);
                    let r = if self.ui.sel < RECIPES.len() {
                        self.world.craft(self.ui.sel, times)
                    } else {
                        self.world.build_ship(hulls[(self.ui.sel - RECIPES.len()).min(hulls.len() - 1)], None)
                    };
                    match r {
                        Ok(m) => {
                            self.note(m.clone(), true);
                            self.say(m, MsgKind::Good);
                        }
                        Err(e) => self.note(e, false),
                    }
                    self.drain_events();
                }
            }
            (DockSite::Hub(_), 3) => {
                if enter {
                    self.shipwright_action();
                }
            }
            (DockSite::Hub(h), 5) => {
                if enter {
                    match self.world.buy_ware(h, self.ui.sel.min(crate::gear::WARES.len() - 1)) {
                        Ok(m) => {
                            self.note(m.clone(), true);
                            self.say(m, MsgKind::Good);
                        }
                        Err(e) => self.note(e, false),
                    }
                }
            }
            (DockSite::Hub(h), 7) => {
                // Crown orders: [Enter] fill one; the companies below: [X] declare war, or buy peace
                let orders = self.world.order_board(h);
                let companies: Vec<u32> = self.world.crown.companies.iter().map(|c| c.id).collect();
                let sel = self.ui.sel;
                let result = if enter && sel < orders.len() {
                    Some(self.world.deliver_order(orders[sel].id))
                } else if inp.pressed(Key::X) && sel >= orders.len() {
                    companies.get(sel - orders.len()).map(|&c| {
                        if self.world.crown.at_war_with_you(c) {
                            self.world.make_peace_with_company(c)
                        } else {
                            self.world.declare_war_on_company(c)
                        }
                    })
                } else {
                    None
                };
                match result {
                    Some(Ok(m)) => {
                        self.note(m, true);
                        self.drain_events();
                    }
                    Some(Err(e)) => self.note(e, false),
                    None => {}
                }
            }
            (DockSite::Hub(h), 6) => {
                if enter {
                    let rows = self.world.bounty_board(h);
                    if let Some(r) = rows.get(self.ui.sel) {
                        match self.world.post_bounty(r.island) {
                            Ok(m) => {
                                self.note(m.clone(), true);
                                self.drain_events();
                            }
                            Err(e) => self.note(e, false),
                        }
                    }
                }
            }
            (DockSite::Hub(_), 4) => {
                if enter {
                    match self.world.courier_out() {
                        Ok(()) => {
                            self.drain_events();
                        }
                        Err(e) => self.note(e, false),
                    }
                }
            }
            (DockSite::Cove(ci), 1) => {
                if enter {
                    let hulls = yard_hulls(self.world.terrain.islands[ci].kind);
                    let r = if self.ui.sel < hulls.len() { self.world.build_ship(hulls[self.ui.sel], Some(ci)) } else { Ok(self.world.repair(Some(ci))) };
                    match r {
                        Ok(m) => self.note(m, true),
                        Err(e) => self.note(e, false),
                    }
                    self.drain_events();
                }
            }
            (DockSite::Cove(ci), 2) => {
                let sel = self.ui.sel;
                let turn = if inp.pressed_rep(Key::Right) || inp.pressed_rep(Key::D) {
                    1
                } else if inp.pressed_rep(Key::Left) || inp.pressed_rep(Key::A) {
                    3
                } else {
                    0
                };
                let r = if enter {
                    Some(self.world.work_field(ci, sel))
                } else if turn > 0 {
                    let cur = self.world.holding(ci).and_then(|h| h.fields.get(sel)).map(|f| f.crop);
                    cur.map(|c| {
                        let k = crate::holdings::ALL_CROPS.iter().position(|&x| x == c).unwrap_or(0);
                        self.world.set_crop(ci, sel, crate::holdings::ALL_CROPS[(k + turn) % 4])
                    })
                } else {
                    None
                };
                match r {
                    Some(Ok(m)) => self.note(m, true),
                    Some(Err(e)) => self.note(e, false),
                    None => {}
                }
                self.drain_events();
            }
            (DockSite::Cove(ci), 3) => {
                if enter {
                    let refits = crate::holdings::ALL_REFITS.len();
                    let res = match crate::upgrades::ALL_UPGRADES.get(self.ui.sel.saturating_sub(refits)) {
                        Some(&u) if self.ui.sel >= refits => self.world.fit_upgrade(u),
                        _ => self.world.refit(ci, crate::holdings::ALL_REFITS[self.ui.sel.min(refits - 1)]),
                    };
                    match res {
                        Ok(m) => {
                            self.note(m.clone(), true);
                            self.say(m, MsgKind::Good);
                        }
                        Err(e) => self.note(e, false),
                    }
                    self.drain_events();
                }
            }
            (DockSite::Cove(ci), 4) => {
                if enter {
                    let d = if self.ui.sel == 0 { crate::holdings::Defence::Stockade } else { crate::holdings::Defence::Battery };
                    match self.world.build_defence(ci, d) {
                        Ok(m) => {
                            self.note(m.clone(), true);
                            self.say(m, MsgKind::Good);
                        }
                        Err(e) => self.note(e, false),
                    }
                    self.drain_events();
                }
            }
            _ => {}
        }
    }

    pub(super) fn shipwright_action(&mut self) {
        let has_real_ship = self.world.player_ship().map(|s| !s.is_longboat()).unwrap_or(false);
        let hangar = self.world.captain.hangar.len();
        let sel = self.ui.sel;
        let r = if !has_real_ship {
            if sel == 0 {
                self.world.claim_free_cutter().map(|_| "A free starter cutter is yours. Nobody is ever stranded.".to_string())
            } else {
                self.world.hangar_swap(sel - 1).map(|_| "You take a ship out of the hangar".to_string())
            }
        } else if sel == 0 {
            Ok(self.world.repair(None))
        } else if sel - 1 < hangar {
            self.world.hangar_swap(sel - 1).map(|_| "Ships swapped".to_string())
        } else if let Some(&u) = crate::upgrades::ALL_UPGRADES.get(sel - 1 - hangar) {
            self.world.fit_upgrade(u)
        } else {
            Err("".to_string())
        };
        match r {
            Ok(m) => self.note(m, true),
            Err(e) if !e.is_empty() => self.note(e, false),
            _ => {}
        }
        self.drain_events();
    }

    pub(super) fn restock(&mut self, cove: Option<usize>) {
        let cap = self.world.player_ship().map(|s| s.haul()).unwrap_or(0) as f32;
        let wants = [
            (Item::Rations, 0.06),
            (Item::Salt, 0.02),
            (Item::Rum, 0.03),
            (Item::Powder, 0.3),
            (Item::RoundShot, 0.18),
            (Item::ChainShot, 0.1),
            (Item::Grape, 0.08),
        ];
        let mut moved = 0;
        for (it, frac) in wants {
            let q = ((cap * frac).round() as u32).max(1);
            let have = self.world.player_ship().map(|s| s.hold.get(it)).unwrap_or(0);
            if have < q {
                moved += self.world.transfer(it, q - have, true, cove);
            }
        }
        self.note(format!("Restocked {} units of supplies and shot", moved), moved > 0);
    }

    pub(super) fn deposit_cargo(&mut self, cove: Option<usize>) {
        let keep = [Item::Rations, Item::Salt, Item::Rum, Item::Powder, Item::RoundShot, Item::ChainShot, Item::Grape];
        let mut moved = 0;
        for it in ALL_ITEMS {
            if keep.contains(&it) {
                continue;
            }
            moved += self.world.transfer(it, 9999, false, cove);
        }
        self.note(format!("Unloaded {} units of cargo into storage", moved), moved > 0);
    }

    pub(super) fn form_input(&mut self, inp: &Input) {
        let shift = inp.down(Key::Shift);
        let step = if shift { 10 } else { 1 };
        let Some(f) = self.ui.form.as_mut() else { return };
        if inp.pressed(Key::Escape) {
            self.ui.form = None;
            return;
        }
        if inp.pressed_rep(Key::Up) || inp.pressed_rep(Key::W) {
            f.field = (f.field + 4) % 5;
        }
        if inp.pressed_rep(Key::Down) || inp.pressed_rep(Key::S) {
            f.field = (f.field + 1) % 5;
        }
        let d: i32 = if inp.pressed_rep(Key::Left) || inp.pressed_rep(Key::A) {
            -1
        } else if inp.pressed_rep(Key::Right) || inp.pressed_rep(Key::D) {
            1
        } else {
            0
        };
        if d != 0 {
            let adj = |v: u32, d: i32, s: u32| (v as i32 + d * s as i32).clamp(1, 500) as u32;
            match f.field {
                0 => f.give = (f.give as i32 + d).rem_euclid(ITEM_COUNT as i32) as usize,
                1 => f.give_qty = adj(f.give_qty, d, step),
                2 => f.want = (f.want as i32 + d).rem_euclid(ITEM_COUNT as i32) as usize,
                3 => f.want_qty = adj(f.want_qty, d, step),
                _ => f.lots = adj(f.lots, d, step).min(50),
            }
        }
        if inp.pressed(Key::Enter) {
            let f = f.clone();
            let now = self.world.tick;
            let w = &mut self.world;
            let h = w.docked_hub();
            match w.boards[h].post(&mut w.captain.storage[h], ALL_ITEMS[f.give], f.give_qty, ALL_ITEMS[f.want], f.want_qty, f.lots, now) {
                Ok(()) => {
                    self.ui.form = None;
                    self.note("Offer posted. Your goods are in escrow until someone fills it.", true);
                    self.world.complete(5);
                    self.drain_events();
                }
                Err(e) => self.note(e, false),
            }
        }
    }

    pub(super) fn sorted_offers(&self) -> Vec<u32> {
        let h = self.world.docked_hub();
        let mut v: Vec<&crate::economy::Offer> = self.world.boards[h].offers.iter().collect();
        v.sort_by_key(|o| (o.poster != Poster::Player, o.want as u8, o.give as u8));
        v.iter().map(|o| o.id).collect()
    }

    pub(super) fn dock_rows(&self, site: DockSite) -> usize {
        match (site, self.ui.tab) {
            (_, 0) => ITEM_COUNT,
            (DockSite::Hub(h), 1) => self.world.boards[h].offers.len(),
            (DockSite::Hub(_), 2) => RECIPES.len() + yard_hulls(IslandKind::Hub).len(),
            (DockSite::Hub(_), 3) => 1 + self.world.captain.hangar.len() + crate::upgrades::ALL_UPGRADES.len(),
            (DockSite::Hub(_), 5) => crate::gear::WARES.len(),
            (DockSite::Hub(h), 6) => self.world.bounty_board(h).len(),
            (DockSite::Hub(h), 7) => self.world.order_board(h).len() + self.world.crown.companies.len(),
            (DockSite::Cove(ci), 1) => yard_hulls(self.world.terrain.islands[ci].kind).len() + 1,
            (DockSite::Cove(ci), 2) => self.world.holding(ci).map(|h| h.fields.len()).unwrap_or(0),
            (DockSite::Cove(_), 3) => crate::holdings::ALL_REFITS.len() + crate::upgrades::ALL_UPGRADES.len(),
            (DockSite::Cove(_), 4) => 2,
            _ => 0,
        }
    }
}
