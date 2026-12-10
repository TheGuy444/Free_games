//! The left and middle of the inventory screen (K ashore, or E at a station): the captain and
//! what they wear on the left, the pack's slots and the tools at hand in the middle. The
//! crafting column on the right is the craft menu (`craft_menu.rs`).
//!
//! Nothing here is saved or changes the world, except a click on the head slot, which puts the
//! Cyclops-eye headdress on or takes it off (the same as V).

use super::*;
use crate::crafting::{Armor, Station, STATIONS};
use crate::forage::Pack;

// --- the three columns (screen pixels), shared by drawing and clicking
pub(super) const TOP: i32 = 8;
pub(super) const COL_H: i32 = 330;
pub(super) const LX: i32 = 6;
pub(super) const LW: i32 = 150;
pub(super) const MX: i32 = LX + LW + 6;
pub(super) const MW: i32 = 206;
pub(super) const RX: i32 = MX + MW + 6;
pub(super) const RW: i32 = SCREEN_W - 6 - RX;

// --- the left column: the figure, the stats beside it, the worn slots under it
const FIG_X: i32 = LX + 8;
const FIG_Y: i32 = TOP + 24;
const FIG_W: i32 = 66;
const FIG_H: i32 = 118;
const EQ_Y: i32 = FIG_Y + FIG_H + 18;
const EQ_SZ: i32 = 30;
const EQ_GAP: i32 = 5;
pub(super) const EQ_SLOTS: usize = 4;

// --- the middle column: the pack grid, then the tools at hand along the bottom
const GRID_COLS: i32 = 8;
const CELL: i32 = 23;
const GRID_X: i32 = MX + (MW - GRID_COLS * CELL) / 2;
const GRID_Y: i32 = TOP + 36;
const HOT_N: usize = 7;
const HOT_CELL: i32 = 26;
const HOT_X: i32 = MX + (MW - HOT_N as i32 * HOT_CELL) / 2;
const HOT_Y: i32 = TOP + COL_H - 42;

fn in_rect(p: (i32, i32), x: i32, y: i32, w: i32, h: i32) -> bool {
    p.0 >= x && p.0 < x + w && p.1 >= y && p.1 < y + h
}

/// The worn slot `k`'s square.
fn eq_rect(k: usize) -> (i32, i32) {
    let row_w = EQ_SLOTS as i32 * EQ_SZ + (EQ_SLOTS as i32 - 1) * EQ_GAP;
    (LX + (LW - row_w) / 2 + k as i32 * (EQ_SZ + EQ_GAP), EQ_Y)
}

/// The worn slot under the pointer, if any (0 head, 1 body, 2 back, 3 quiver).
pub(super) fn equip_at(p: (i32, i32)) -> Option<usize> {
    (0..EQ_SLOTS).find(|&k| {
        let (x, y) = eq_rect(k);
        in_rect(p, x, y, EQ_SZ, EQ_SZ)
    })
}

fn grid_cell(k: usize) -> (i32, i32) {
    (GRID_X + (k as i32 % GRID_COLS) * CELL, GRID_Y + (k as i32 / GRID_COLS) * CELL)
}

fn hot_cell(k: usize) -> (i32, i32) {
    (HOT_X + k as i32 * HOT_CELL, HOT_Y)
}

/// The tools the captain reaches for without being asked: the best of each kind in the pack
/// (the game picks them; this row only shows which). Label, and the thing, if you carry one.
pub(super) fn at_hand(p: &Pack) -> [(&'static str, Option<Thing>); HOT_N] {
    [
        ("Axe", p.axe()),
        ("Pick", p.pick()),
        ("Blade", p.melee().map(|k| k.thing)),
        ("Spear", p.spear().map(|k| k.thing)),
        ("Bow", (p.count(Thing::Bow) > 0).then_some(Thing::Bow)),
        ("Bolas", p.bolas().map(|k| k.thing)),
        ("Barrow", p.has_barrow().then_some(Thing::Wheelbarrow)),
    ]
}

/// The colour a suit of armor shows on the figure.
fn armor_color(a: Armor) -> Color {
    match a {
        Armor::Cloth => 0x8a8272,
        Armor::Hide => 0x8a6844,
        Armor::Fur => 0xa08a6a,
        Armor::Scale => 0x6a7a4a,
        Armor::Bronze => 0xb0803c,
        Armor::Mail => 0x8a9098,
        Armor::Plate => 0xb8c0c8,
        Armor::DeepPlate => 0x4a6a8a,
    }
}

impl Game {
    /// The captain and pack columns (the HUD has already veiled the world behind them).
    pub(super) fn draw_inventory_cols(&self, cv: &mut Canvas, hover: Option<(i32, i32)>) {
        self.draw_captain_col(cv, hover);
        self.draw_pack_col(cv, hover);
    }

    /// Left: the captain, what they wear, and how they stand.
    fn draw_captain_col(&self, cv: &mut Canvas, hover: Option<(i32, i32)>) {
        let w = &self.world;
        let pack = &w.captain.pack;
        hud::panel_a(cv, LX, TOP, LW, COL_H, 0.96);
        let name = if w.captain.name.is_empty() { "CAPTAIN" } else { w.captain.name.as_str() };
        let name: String = name.chars().take(16).collect();
        cv.text(LX + 6, TOP + 6, &name.to_uppercase(), GOLD);
        let lv = format!("lv {}", w.level());
        cv.text(LX + LW - 6 - font::width(&lv), TOP + 6, &lv, INK);

        self.draw_figure(cv, FIG_X, FIG_Y, pack);

        // --- the stats beside the figure, one over the other
        let sx = FIG_X + FIG_W + 6;
        let mut y = FIG_Y + 4;
        let hp = w.giants.you_hp;
        let max_hp = crate::monsters::cyclops::YOU_HP;
        let stat = |cv: &mut Canvas, y: &mut i32, label: &str, val: String, frac: Option<(f32, Color)>, col: Color| {
            cv.text(sx, *y, label, DIM);
            cv.text(LX + LW - 6 - font::width(&val), *y, &val, col);
            *y += 9;
            if let Some((f, c)) = frac {
                bar(cv, sx, *y, LX + LW - 6 - sx, 3, f, c);
                *y += 7;
            } else {
                *y += 3;
            }
        };
        stat(cv, &mut y, "Health", format!("{:.0}", hp), Some((hp / max_hp, 0x6ad06a)), if hp < max_hp * 0.3 { RED } else { INK });
        let (load, cap) = (pack.load(), pack.capacity());
        stat(
            cv,
            &mut y,
            "Load",
            format!("{}/{}", load, cap),
            Some((load as f32 / cap.max(1) as f32, if load >= cap { 0xe08a4a } else { 0xc0a050 })),
            if load >= cap { 0xffb070 } else { INK },
        );
        let slots = format!("{}/{}", pack.slots.len(), pack.slot_limit());
        stat(cv, &mut y, "Slots", slots, None, if pack.full() { 0xffb070 } else { INK });
        stat(cv, &mut y, "Guard", pack.armor.map(|a| a.guard()).unwrap_or(0).to_string(), None, INK);
        let breath = format!("{:.0}s", w.breath_max() as f32 * TICK_SECS);
        stat(cv, &mut y, "Breath", breath, None, CYAN);
        stat(cv, &mut y, "Arrows", pack.quiver.to_string(), None, if pack.quiver > 0 { INK } else { DIM });
        // the spyglass: the free one shows plain, each upgrade in gold
        let glass = format!("x{:.1}", w.glass_reach());
        stat(cv, &mut y, "Glass", glass, None, if pack.glass > 0 { GOLD } else { INK });

        // --- the worn slots: head, body, back, quiver
        cv.text(LX + 6, EQ_Y - 11, "WORN", DIM);
        let worn: [(&str, Option<String>, bool); EQ_SLOTS] = [
            (
                "Head",
                pack.headdress.then(|| {
                    if pack.headdress_on {
                        "Cyclops-eye headdress (on)".to_string()
                    } else {
                        "Cyclops-eye headdress (off) · click to wear".to_string()
                    }
                }),
                pack.headdress && pack.headdress_on,
            ),
            ("Body", pack.armor.map(|a| format!("{} · guard {} · {}wt", a.name(), a.guard(), a.def().weight)), pack.armor.is_some()),
            ("Back", pack.bag.map(|b| format!("{} · +{} slots, +{}wt", b.name(), b.slots(), b.carry())), pack.bag.is_some()),
            ("Quiver", (pack.quiver > 0).then(|| format!("{} arrows", pack.quiver)), pack.quiver > 0),
        ];
        let hovered = hover.and_then(equip_at);
        for (k, (label, what, on)) in worn.iter().enumerate() {
            let (x, y) = eq_rect(k);
            let hot = hovered == Some(k);
            cv.fill_rect(x, y, EQ_SZ, EQ_SZ, if *on { 0x1e2a22 } else { 0x121a20 });
            cv.rect(
                x,
                y,
                EQ_SZ,
                EQ_SZ,
                if hot {
                    GOLD
                } else if what.is_some() {
                    0x6a7a5a
                } else {
                    0x3a3428
                },
            );
            self.draw_worn_icon(cv, k, x + EQ_SZ / 2, y + EQ_SZ / 2, pack);
            cv.text(x + (EQ_SZ - font::width(label)) / 2, y + EQ_SZ + 3, label, if hot { GOLD } else { DIM });
        }

        // --- the station skills, since this is where you make things
        let mut y = EQ_Y + EQ_SZ + 18;
        cv.text(LX + 6, y, "CRAFT SKILLS", DIM);
        y += 11;
        for d in STATIONS.iter() {
            let Some(sk) = d.skill else { continue };
            let lv = w.captain.skills.level(sk);
            cv.text(LX + 6, y, sk.name(), INK);
            let l = lv.to_string();
            cv.text(LX + LW - 6 - font::width(&l), y, &l, GOLD);
            bar(cv, LX + 6, y + 8, LW - 12, 2, w.captain.skills.progress(sk), 0x6aa0d0);
            y += 14;
        }

        // --- what the pointer is over, at the foot of the column
        if let Some(k) = hovered {
            let (label, what, _) = &worn[k];
            let text = what.clone().unwrap_or_else(|| format!("{}: nothing worn", label));
            let mut yy = TOP + COL_H - 24;
            for l in wrap(&text, ((LW - 12) / font::ADVANCE) as usize).into_iter().take(2) {
                cv.text(LX + 6, yy, &l, INK);
                yy += 9;
            }
        }
    }

    /// The captain, standing: skin, clothes or the armor they wear, the bag on their back, and
    /// the Cyclops eye on their brow when they wear the headdress.
    fn draw_figure(&self, cv: &mut Canvas, x: i32, y: i32, pack: &Pack) {
        cv.fill_rect(x, y, FIG_W, FIG_H, 0x0a1218);
        cv.rect(x, y, FIG_W, FIG_H, 0x2a2418);
        let cx = x + FIG_W / 2;
        let skin = 0xc89a74;
        let cloth = pack.armor.map(armor_color).unwrap_or(0x5a6a7a);
        let trim = mix(cloth, 0x000000, 0.35);
        let legs = if pack.armor.is_some() { mix(cloth, 0x000000, 0.2) } else { 0x4a4034 };
        // the bag, behind the shoulders
        if let Some(b) = pack.bag {
            let (bw, bh) = (18 + b.slots() as i32 / 4, 22 + b.slots() as i32 / 2);
            let col = match b {
                crate::gear::Bag::GrassSatchel => 0x8a9a4a,
                crate::gear::Bag::HidePack => 0x7a5a3a,
                crate::gear::Bag::SailclothRucksack => 0xc8c0a8,
                crate::gear::Bag::KrakenBag => 0x7a3a5a,
            };
            cv.fill_rect(cx - bw / 2, y + 28, bw, bh, col);
            cv.rect(cx - bw / 2, y + 28, bw, bh, mix(col, 0x000000, 0.4));
        }
        // legs and boots
        cv.fill_rect(cx - 9, y + 66, 8, 38, legs);
        cv.fill_rect(cx + 1, y + 66, 8, 38, legs);
        cv.fill_rect(cx - 10, y + 102, 9, 6, 0x3a2a1c);
        cv.fill_rect(cx + 1, y + 102, 9, 6, 0x3a2a1c);
        // arms
        cv.fill_rect(cx - 17, y + 30, 6, 30, cloth);
        cv.fill_rect(cx + 11, y + 30, 6, 30, cloth);
        cv.fill_rect(cx - 17, y + 60, 6, 6, skin);
        cv.fill_rect(cx + 11, y + 60, 6, 6, skin);
        // body and belt
        cv.fill_rect(cx - 11, y + 28, 22, 40, cloth);
        cv.rect(cx - 11, y + 28, 22, 40, trim);
        cv.fill_rect(cx - 11, y + 62, 22, 3, 0x3a2a1c);
        if matches!(pack.armor, Some(Armor::Mail | Armor::Scale | Armor::Bronze)) {
            for r in 0..6 {
                for c in 0..5 {
                    cv.fill_rect(cx - 9 + c * 4 + (r % 2) * 2, y + 31 + r * 5, 2, 2, trim);
                }
            }
        }
        if matches!(pack.armor, Some(Armor::Plate | Armor::DeepPlate)) {
            cv.fill_rect(cx - 8, y + 32, 16, 2, mix(cloth, 0xffffff, 0.4));
            cv.fill_rect(cx - 1, y + 32, 2, 26, mix(cloth, 0xffffff, 0.25));
        }
        // neck and head
        cv.fill_rect(cx - 3, y + 22, 6, 7, skin);
        cv.circle(cx as f32, (y + 14) as f32, 9.0, skin, 1.0);
        cv.fill_rect(cx - 9, y + 4, 18, 5, 0x3a2a1c);
        cv.fill_rect(cx - 4, y + 13, 2, 2, 0x1a1410);
        cv.fill_rect(cx + 2, y + 13, 2, 2, 0x1a1410);
        if pack.headdress && pack.headdress_on {
            cv.fill_rect(cx - 10, y + 3, 20, 4, 0x6a4a2a);
            cv.circle(cx as f32, (y + 3) as f32, 4.5, 0xe8e0c0, 1.0);
            cv.circle(cx as f32, (y + 3) as f32, 2.2, 0xc04a2a, 1.0);
            cv.circle(cx as f32, (y + 3) as f32, 0.9, 0x100808, 1.0);
        }
        // the blade at the hip, if they carry one
        if let Some(k) = pack.melee() {
            Self::draw_thing(cv, k.thing, cx + 14, y + 56);
        }
    }

    /// The picture in worn slot `k`, centered on (`cx`, `cy`).
    fn draw_worn_icon(&self, cv: &mut Canvas, k: usize, cx: i32, cy: i32, pack: &Pack) {
        match k {
            0 if pack.headdress => {
                cv.fill_rect(cx - 9, cy, 18, 4, 0x6a4a2a);
                cv.circle(cx as f32, cy as f32, 6.0, 0xe8e0c0, if pack.headdress_on { 1.0 } else { 0.5 });
                cv.circle(cx as f32, cy as f32, 3.0, 0xc04a2a, if pack.headdress_on { 1.0 } else { 0.5 });
            }
            1 => {
                if let Some(a) = pack.armor {
                    let c = armor_color(a);
                    cv.fill_rect(cx - 8, cy - 8, 16, 16, c);
                    cv.fill_rect(cx - 11, cy - 8, 4, 10, c);
                    cv.fill_rect(cx + 7, cy - 8, 4, 10, c);
                    cv.fill_rect(cx - 3, cy - 8, 6, 3, 0x0a1218);
                }
            }
            2 => {
                if let Some(b) = pack.bag {
                    let col = match b {
                        crate::gear::Bag::GrassSatchel => 0x8a9a4a,
                        crate::gear::Bag::HidePack => 0x7a5a3a,
                        crate::gear::Bag::SailclothRucksack => 0xc8c0a8,
                        crate::gear::Bag::KrakenBag => 0x7a3a5a,
                    };
                    cv.fill_rect(cx - 7, cy - 6, 14, 14, col);
                    cv.rect(cx - 7, cy - 6, 14, 14, mix(col, 0x000000, 0.4));
                    cv.fill_rect(cx - 4, cy - 10, 8, 2, mix(col, 0x000000, 0.3));
                }
            }
            3 if pack.quiver > 0 => {
                cv.fill_rect(cx - 3, cy - 6, 6, 14, 0x7a5a3a);
                for d in 0..3 {
                    cv.fill_rect(cx - 3 + d * 2, cy - 10, 1, 5, 0xc8b890);
                }
                let n = pack.quiver.to_string();
                cv.text(cx + 14 - font::width(&n), cy + 6, &n, INK);
            }
            _ => {
                // an empty slot: a faint outline of what goes there
                cv.rect(cx - 5, cy - 5, 10, 10, 0x24303a);
            }
        }
    }

    /// Middle: every slot of the pack, and the tools at hand along the bottom.
    fn draw_pack_col(&self, cv: &mut Canvas, hover: Option<(i32, i32)>) {
        let pack = &self.world.captain.pack;
        hud::panel_a(cv, MX, TOP, MW, COL_H, 0.96);
        cv.text(MX + 6, TOP + 6, "INVENTORY", GOLD);
        let (load, cap) = (pack.load(), pack.capacity());
        let wt = format!("{}/{} wt", load, cap);
        cv.text(MX + MW - 6 - font::width(&wt), TOP + 6, &wt, if load >= cap { 0xffb070 } else { DIM });
        bar(cv, MX + 6, TOP + 17, MW - 12, 3, load as f32 / cap.max(1) as f32, if load >= cap { 0xe08a4a } else { 0xc0a050 });
        let bag = pack.bag.map(|b| b.name().to_string()).unwrap_or_else(|| "No bag".to_string());
        cv.text(MX + 6, TOP + 24, &format!("{} · {}/{} slots", bag, pack.slots.len(), pack.slot_limit()), DIM);

        // --- the slots, in the order they were filled
        let limit = pack.slot_limit();
        let mut hover_what: Option<String> = None;
        for k in 0..limit.max(pack.slots.len()) {
            let (x, y) = grid_cell(k);
            let hot = hover.is_some_and(|p| in_rect(p, x, y, CELL - 1, CELL - 1));
            let t = pack.slots.get(k).copied();
            cv.fill_rect(x, y, CELL - 1, CELL - 1, if t.is_some() { 0x18242c } else { 0x0e161c });
            cv.rect(x, y, CELL - 1, CELL - 1, if hot { GOLD } else { 0x3a362e });
            if let Some(t) = t {
                Self::draw_thing(cv, t, x + 3, y + 3);
                if let Some(left) = pack.slot_wear(k) {
                    Self::draw_wear(cv, x + 2, y + CELL - 5, CELL - 5, left);
                }
                if hot {
                    hover_what = Some(self.thing_line(t, Some(k)));
                }
            }
        }
        // what the pointer's over, or a hint
        let rows = (limit.max(pack.slots.len()) as i32 + GRID_COLS - 1) / GRID_COLS;
        let info_y = GRID_Y + rows * CELL + 6;
        match &hover_what {
            Some(s) => {
                for (i, l) in wrap(s, ((MW - 12) / font::ADVANCE) as usize).into_iter().take(3).enumerate() {
                    cv.text(MX + 6, info_y + i as i32 * 9, &l, INK);
                }
            }
            None if pack.slots.is_empty() => {
                cv.text(MX + 6, info_y, "Your pack is empty: forage, fell and mine.", DIM);
            }
            None => {
                cv.text(MX + 6, info_y, "Point at a slot to see it.", DIM);
            }
        }

        // --- the tools at hand
        cv.text(MX + 6, HOT_Y - 12, "AT HAND", DIM);
        cv.text(MX + MW - 6 - font::width("best of each"), HOT_Y - 12, "best of each", 0x5a6a72);
        let tools = at_hand(pack);
        let mut hot_what: Option<String> = None;
        for (k, (label, t)) in tools.iter().enumerate() {
            let (x, y) = hot_cell(k);
            let hot = hover.is_some_and(|p| in_rect(p, x, y, HOT_CELL - 2, HOT_CELL - 2));
            cv.fill_rect(x, y, HOT_CELL - 2, HOT_CELL - 2, if t.is_some() { 0x1e2a22 } else { 0x0e161c });
            cv.rect(
                x,
                y,
                HOT_CELL - 2,
                HOT_CELL - 2,
                if hot {
                    GOLD
                } else if t.is_some() {
                    0x6a7a5a
                } else {
                    0x3a3428
                },
            );
            match t {
                Some(t) => {
                    Self::draw_thing(cv, *t, x + 4, y + 4);
                    if let (Some(left), Some(max)) = (pack.uses_left(*t), crate::tools::uses(*t)) {
                        Self::draw_wear(cv, x + 2, y + HOT_CELL - 6, HOT_CELL - 6, left as f32 / max as f32);
                    }
                    if *t == Thing::Bow {
                        let n = pack.quiver.to_string();
                        cv.text(x + HOT_CELL - 3 - font::width(&n), y + 1, &n, if pack.quiver > 0 { INK } else { RED });
                    }
                    if hot {
                        hot_what = Some(format!("{}: {}", label, self.thing_line(*t, None)));
                    }
                }
                None => {
                    let c: String = label.chars().take(1).collect();
                    cv.text(x + (HOT_CELL - 2 - font::width(&c)) / 2, y + 8, &c, 0x34404a);
                    if hot {
                        hot_what = Some(format!("{}: none carried", label));
                    }
                }
            }
        }
        let y = HOT_Y + HOT_CELL + 2;
        match hot_what {
            Some(s) => {
                cv.text(MX + 6, y, &fit(&s, ((MW - 12) / font::ADVANCE) as usize), INK);
            }
            None => {
                cv.text(MX + 6, y, "The best of each kind is used", 0x5a6a72);
            }
        }
    }

    /// One line on a thing: its name, weight, and the uses left in it if it wears. `slot`: the
    /// pack slot it's in (only the first of a kind is the one in use).
    fn thing_line(&self, t: Thing, slot: Option<usize>) -> String {
        let pack = &self.world.captain.pack;
        let mut s = format!("{} · {} wt", t.name(), t.weight());
        if let Some(max) = crate::tools::uses(t) {
            let first = slot.is_none_or(|k| pack.slots.iter().position(|&x| x == t) == Some(k));
            let left = if first { pack.uses_left(t).unwrap_or(max) } else { max };
            s.push_str(&format!(" · {}/{} uses{}", left, max, if first { "" } else { " (spare)" }));
        }
        let n = pack.count(t);
        if n > 1 {
            s.push_str(&format!(" · {} carried", n));
        }
        s
    }
}

/// What a station tab tells you about the station: its name, whether you're at one, and your
/// level in its skill. `None` for the everything tab.
pub(super) fn station_line(w: &World, st: Station, in_reach: bool) -> String {
    let def = &STATIONS[st as usize];
    let reach = if st == Station::Hand {
        "anywhere ashore"
    } else if in_reach {
        "in reach"
    } else {
        "walk up to one and press E"
    };
    match def.skill {
        Some(sk) => format!("{}: {} · {} {}", def.name, reach, sk.name(), w.captain.skills.level(sk)),
        None => format!("{}: {}", def.name, reach),
    }
}

/// `s` cut to `n` characters, with "..." if it was longer.
pub(super) fn fit(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n.saturating_sub(3)).collect();
        t.push_str("...");
        t
    }
}

/// `s` broken into lines of at most `n` characters, on spaces.
pub(super) fn wrap(s: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in s.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > n {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}
