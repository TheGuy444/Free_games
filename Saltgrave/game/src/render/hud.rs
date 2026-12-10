//! Heads-up display: ship status, zone banner, compass and wind, minimap, messages, plates.

use super::{ship_pose, ShipPose, SCREEN_H, SCREEN_W};
use crate::sea::{beaufort_name, sea_name, METRES};
use crate::ship::{Faction, Ship, Side};
use crate::terrain::{Owner, MAP, NPC_CREWS};
use crate::world::{World, Zone, COURIER_HOLD_CAP, TICK_SECS};
use sg_engine::font;
use sg_engine::gfx::{mix, shade, Color};
use sg_engine::math::{angle_vec, smoothstep, v2, Camera, Vec2};
use sg_engine::Canvas;

pub const GOLD: Color = 0xf3c75a;
pub const INK: Color = 0xe8e2d0;
pub const DIM: Color = 0x9a9484;
pub const RED: Color = 0xff6a5a;
pub const GREEN: Color = 0x8ae08a;
pub const CYAN: Color = 0x7fd8f0;

pub fn panel(cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    panel_a(cv, x, y, w, h, 0.84);
}

pub fn panel_a(cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, a: f32) {
    cv.blend_rect(x, y, w, h, 0x0c1620, a);
    cv.rect(x, y, w, h, 0x7a6438);
    cv.rect(x + 1, y + 1, w - 2, h - 2, 0x2a2418);
}

/// The dark veil over the game behind a full-screen menu, so only the menu reads.
pub fn backdrop(cv: &mut Canvas) {
    cv.blend_rect(0, 0, SCREEN_W, SCREEN_H, 0x05090c, 0.62);
}

/// A menu window, the same everywhere: the framed panel, its title in gold at the top left,
/// the key that closes it dimmed at the top right, and a rule under them. Text drawn after
/// this is kept inside the frame (`unclip` when the window is done).
pub fn window(cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, title: &str, hint: &str) {
    cv.text_clip = None;
    panel_a(cv, x, y, w, h, 0.95);
    let hw = if hint.is_empty() { 0 } else { font::width(hint) + 12 };
    cv.text(x + w - 10 - font::width(hint), y + 8, hint, DIM);
    cv.text_sh(x + 10, y + 8, &fit_px(title, w - 20 - hw), GOLD);
    rule(cv, x + 6, y + 19, w - 12);
    clip(cv, x, y, w, h);
}

/// A thin divider across a panel.
pub fn rule(cv: &mut Canvas, x: i32, y: i32, w: i32) {
    cv.fill_rect(x, y, w, 1, 0x3a3226);
}

/// Keep text inside the frame of the panel at (x, y, w, h).
pub fn clip(cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    cv.text_clip = Some((x + 3, y + 2, w - 6, h - 4));
}

pub fn unclip(cv: &mut Canvas) {
    cv.text_clip = None;
}

/// `s` cut to fit `px` pixels of text, ending in ".." if it had to be cut.
pub fn fit_px(s: &str, px: i32) -> String {
    let n = (px.max(0) / font::ADVANCE) as usize;
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n.saturating_sub(2)).collect();
        t.push_str("..");
        t
    }
}

/// `s` broken into lines that fit `px` pixels of text, at spaces.
pub fn wrap_px(s: &str, px: i32) -> Vec<String> {
    wrap(s, (px.max(font::ADVANCE) / font::ADVANCE) as usize)
}

pub fn bar(cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, frac: f32, col: Color) {
    cv.fill_rect(x, y, w, h, 0x1a1a1a);
    let fw = ((w as f32) * frac.clamp(0.0, 1.0)).round() as i32;
    cv.fill_rect(x, y, fw, h, col);
    cv.fill_rect(x, y, fw, 1, shade(col, 1.25));
}

pub fn ship_plate(cv: &mut Canvas, iso: &Camera, s: &Ship, pose: ShipPose, w: &World, taken: &mut Vec<(i32, i32, i32, i32)>) {
    if s.id == w.player || s.faction == Faction::Crown && s.ttl.unwrap_or(0) < 10 {
        return;
    }
    let Some(p) = w.player_ship() else { return };
    let d = p.center().dist(pose.pos);
    if d > 13.0 {
        return;
    }
    let top_z = s.spec().freeboard + s.spec().rig_h + 0.5;
    if iso.depth(sg_engine::Vec3::from2(pose.pos, top_z)) < iso.near {
        return;
    }
    let top = iso.to_screen(pose.pos, top_z);
    let (label, col) = if s.derelict && s.faction == Faction::Player {
        (format!("prize: {}", s.name), CYAN)
    } else if s.is_longboat() {
        (format!("Capt. {} (longboat)", s.captain), if s.faction == Faction::Player { CYAN } else { 0xffd0a0 })
    } else {
        let c = match s.faction {
            Faction::Pirate => RED,
            Faction::Merchant => 0xf0f0e0,
            Faction::Crown | Faction::Hunter => GOLD,
            Faction::Player => CYAN,
        };
        match w.band(s.band) {
            Some(b) if s.faction == Faction::Pirate => (format!("{}: {} {}", b.name, s.spec().name, s.name), c),
            _ => (format!("{} {}", s.spec().name, s.name), c),
        }
    };
    let alpha_far = 1.0 - smoothstep(9.0, 13.0, d);
    if alpha_far < 0.2 {
        return;
    }
    let tw = font::width(&label);
    let x = top.x as i32 - tw / 2;
    let mut y = top.y as i32 - 14;
    let overlaps = |y: i32, taken: &Vec<(i32, i32, i32, i32)>| taken.iter().any(|&(ax, ay, aw, ah)| x < ax + aw && ax < x + tw && y < ay + ah && ay < y + 18);
    let mut guard = 0;
    while overlaps(y, taken) && guard < 6 {
        y -= 11;
        guard += 1;
    }
    taken.push((x, y, tw, 18));
    cv.text_sh(x, y, &label, col);
    let recently_hit = w.tick.saturating_sub(s.last_hit_tick) < 40 && s.last_hit_tick > 0;
    if (recently_hit || (d < 9.0 && s.faction == Faction::Pirate)) && !s.is_longboat() {
        let bw = 30;
        let bx = top.x as i32 - bw / 2;
        bar(cv, bx, y + 9, bw, 2, s.hull_ratio(), 0xd04a3a);
        bar(cv, bx, y + 12, bw, 2, s.sail_ratio(), 0xe8e4d8);
        bar(cv, bx, y + 15, bw, 2, s.crew_ratio(), 0xe0b040);
    }
}

/// Your consorts and the raids on your coves, under the shipmates panel.
fn fleet_panel(cv: &mut Canvas, w: &World, y: i32) {
    let fleet = w.consorts();
    let raids = &w.estate.raids;
    if fleet.is_empty() && raids.is_empty() {
        return;
    }
    let x = 6;
    let h = 15 + fleet.len() as i32 * 9 + raids.len() as i32 * 9;
    panel(cv, x, y, 178, h);
    let order = match w.estate.order {
        crate::holdings::FleetOrder::Follow => "following".to_string(),
        crate::holdings::FleetOrder::Guard(i) => format!("guarding {}", w.terrain.islands[i].name),
    };
    cv.text_sh(x + 6, y + 4, "FLEET", GOLD);
    cv.text(x + 40, y + 4, &format!("{}/{} · {} [V]", fleet.len() + 1, crate::holdings::FLEET_MAX, order), DIM);
    let mut yy = y + 14;
    for s in &fleet {
        let name: String = s.name.chars().take(11).collect();
        cv.text(x + 6, yy, &name, INK);
        bar(cv, x + 70, yy + 1, 40, 2, s.hull_ratio(), 0xd04a3a);
        bar(cv, x + 70, yy + 4, 40, 2, s.crew_ratio(), 0xe0b040);
        let food: u32 = crate::crew::FOODS.iter().map(|f| s.hold.get(f.0)).sum();
        cv.text(x + 116, yy, &format!("{} food", food), if !s.fed || food == 0 { RED } else { DIM });
        yy += 9;
    }
    for r in raids {
        let isl = &w.terrain.islands[r.island].name;
        let t = if r.landed.is_some() { format!("RAID ASHORE: {}", isl) } else { format!("raiders bound for {}", isl) };
        cv.text(x + 6, yy, &t, RED);
        yy += 9;
    }
}

pub struct HudInfo<'a> {
    pub messages: &'a [(String, u32, f32)],
    pub prompts: &'a [String],
    /// A full-screen menu is open over the HUD: the log, the orders bar and the key strip
    /// step aside (they'd only show through it), and the rest is veiled.
    pub modal: bool,
}

pub fn draw(cv: &mut Canvas, w: &World, iso: &Camera, alpha: f32, minimap: &[Color], info: &HudInfo, time: f32) {
    ship_panel(cv, w);
    sea_panel(cv, w, alpha);
    let guns = w.player_ship().map(|s| !s.is_longboat() && s.spec().guns > 0).unwrap_or(false);
    let cy = 96 + if guns { 62 } else { 30 } + 4;
    super::crew::hud(cv, w, cy);
    let mates_h = if w.crew.mates.is_empty() || w.crew.mutiny.is_some() || w.deck_fight().is_some() { 0 } else { 15 + w.crew.mates.len() as i32 * 9 + 4 };
    fleet_panel(cv, w, cy + mates_h);
    zone_banner(cv, w, time);
    compass(cv, w, iso);
    mini(cv, w, iso, alpha, minimap);
    offscreen(cv, w, iso, alpha);
    status_corner(cv, w);
    if info.modal {
        backdrop(cv);
        return;
    }
    // the key strip along the bottom takes one or two rows; the log and the orders bar sit
    // over it
    let lift = (prompt_rows(info.prompts).len() as i32 - 1).max(0) * 10;
    let stations = w.monster_on(w.player);
    messages(cv, info.messages, stations, lift);
    if w.at_helm() {
        orders(cv, w, lift);
    }
    prompts(cv, info.prompts);
}

fn ship_panel(cv: &mut Canvas, w: &World) {
    let Some(s) = w.player_ship() else { return };
    let (x, y) = (6, 6);
    if s.is_longboat() {
        panel(cv, x, y, 178, 34);
        cv.text_sh(x + 6, y + 6, "LONGBOAT", RED);
        cv.text_sh(x + 6, y + 18, "Row [W] for Crown waters", INK);
        return;
    }
    panel(cv, x, y, 178, 86);
    let n = cv.text_sh(x + 6, y + 5, &s.name, GOLD);
    cv.text_sh(x + 10 + n, y + 5, s.spec().name, DIM);
    let rows = [
        ("HULL", s.hull_ratio(), 0xd04a3a, format!("{:.0}", s.hull_hp.max(0.0))),
        ("SAILS", s.sail_ratio(), 0xe8e4d8, format!("{:.0}", s.sails_hp)),
        ("CREW", s.crew_ratio(), 0xe0b040, format!("{:.0}/{:.0}", s.crew, s.spec().crew)),
    ];
    for (k, (l, f, c, v)) in rows.iter().enumerate() {
        let yy = y + 16 + k as i32 * 9;
        cv.text(x + 6, yy, l, DIM);
        bar(cv, x + 42, yy + 1, 82, 5, *f, *c);
        cv.text(x + 130, yy, v, INK);
    }
    let sail_txt = ["furled", "half sail", "full sail"][s.sail as usize];
    let kn = s.speed_now / TICK_SECS * 4.0;
    cv.text_sh(x + 6, y + 44, &format!("{} · {:.1} kn", sail_txt, kn), INK);
    if !s.fed {
        cv.text_sh(x + 120, y + 44, "hungry", RED);
    }
    // ammo
    let mut ax = x + 6;
    for (k, a) in crate::ship::Ammo::all().iter().enumerate() {
        let sel = *a == s.ammo;
        let txt = format!("{}{} {}", k + 1, &a.name()[..1], s.hold.get(a.item()));
        let wdt = font::width(&txt) + 4;
        if sel {
            cv.fill_rect(ax - 2, y + 54, wdt, 10, 0x5a4a22);
        }
        cv.text(ax, y + 56, &txt, if sel { GOLD } else { DIM });
        ax += wdt + 3;
    }
    cv.text(ax + 2, y + 56, &format!("pwd {}", s.hold.get(crate::items::Item::Powder)), DIM);
    // reload
    let rl = w.reload_ticks(s).max(1) as f32;
    for (k, side) in ["PORT", "STBD"].iter().enumerate() {
        let r = s.reload[k] as f32;
        let xx = x + 6 + k as i32 * 86;
        let ready = s.reload[k] == 0;
        cv.text(xx, y + 70, side, if ready { GREEN } else { DIM });
        bar(cv, xx + 28, y + 72, 46, 3, 1.0 - r / rl, if ready { 0x6ad06a } else { 0x9a7a3a });
    }
}

/// Sea state and the gun gauge: how the wind and waves are running, how the ship is
/// rolling right now, and whether each broadside would go long, short or on if fired now.
fn sea_panel(cv: &mut Canvas, w: &World, alpha: f32) {
    let Some(s) = w.player_ship() else { return };
    let (x, y) = (6, 96);
    let c = s.center();
    let f = w.sea.force_at(c);
    let (sw, ch) = w.sea.heights_at(c);
    let total = (sw * sw + ch * ch).sqrt();
    let guns = !s.is_longboat() && s.spec().guns > 0;
    panel(cv, x, y, 178, if guns { 62 } else { 30 });
    // wind: force and name, with the hour at the right (gold by day, pale blue by night)
    let hour = w.hour_at(alpha);
    let clock = crate::clock::hhmm(hour);
    let ccol = if w.night_k() > 0.5 { 0x9ab8e8 } else { GOLD };
    let clock_x = x + 172 - font::width(&clock);
    cv.text(clock_x, y + 5, &clock, ccol);
    let n = cv.text_sh(x + 6, y + 5, &format!("F{:.0}", f), CYAN);
    cv.text(x + 10 + n, y + 5, &fit_px(beaufort_name(f), clock_x - 6 - (x + 10 + n)), INK);
    // the gust meter under the clock
    let gust = w.sea.gust01(c);
    let gcol = if gust > 0.65 {
        0xffc070
    } else if gust < 0.35 {
        DIM
    } else {
        CYAN
    };
    bar(cv, x + 146, y + 18, 26, 3, gust, gcol);
    // sea: state, height, and whether it's confused
    let cross = w.sea.swells[1].h > w.sea.swells[0].h * 0.35 && w.sea.swells[1].h > 0.03;
    let sea_col = match sea_name(total) {
        "rough" | "very rough" | "high" => RED,
        "moderate" => 0xffc070,
        _ => INK,
    };
    let n = cv.text(x + 6, y + 16, &format!("{} sea {:.1}m", sea_name(total), total * METRES), sea_col);
    let room = x + 142 - (x + 12 + n);
    if cross {
        cv.text(x + 12 + n, y + 16, &fit_px("cross swell", room), 0xffc070);
    } else if w.sea.opposition_at(c) > 0.3 {
        cv.text(x + 12 + n, y + 16, &fit_px("wind v tide", room), 0xffc070);
    }
    if !guns {
        return;
    }
    // roll gauge: a hull cross-section, seen from astern, heeling live against the horizon
    let sea_now = w.sea.frame_at_tick(w.tick, alpha);
    let (pc, pa) = s.pose(alpha);
    let mo = sea_now.motion(s.kind, pc, angle_vec(pa), s.sail);
    let (gx, gy) = (x + 22, y + 44);
    cv.fill_rect(gx - 16, gy + 3, 33, 6, 0x1d4a6a);
    cv.line(gx - 16, gy + 3, gx + 16, gy + 3, 0x5a9ac0);
    let rot = |px: f32, py: f32| {
        let (sn, cs) = mo.roll.sin_cos();
        v2(gx as f32 + px * cs - py * sn, gy as f32 + px * sn + py * cs)
    };
    let hull = [rot(-8.0, -2.0), rot(8.0, -2.0), rot(5.0, 4.0), rot(-5.0, 4.0)];
    cv.poly(&hull, 0x8a6a42, 1.0);
    cv.thick_line(rot(0.0, -2.0), rot(0.0, -13.0), 1.5, 0xd8c8a0, 1.0);
    cv.text(gx - 16, gy - 16, "P", DIM);
    cv.text(gx + 12, gy - 16, "S", DIM);
    // per-side lamps: how a broadside fired now would fly
    for (k, side) in [Side::Port, Side::Starboard].into_iter().enumerate() {
        let e = w.next_lay_error(s, side).to_degrees();
        let yy = y + 33 + k as i32 * 13;
        let xx = x + 46;
        cv.text(xx, yy, if k == 0 { "PORT" } else { "STBD" }, DIM);
        let deg = |v: f32| if v.abs() >= 9.95 { format!("{:.0}°", v.abs()) } else { format!("{:.1}°", v.abs()) };
        let (txt, col) = if e.abs() < 1.0 {
            ("ON".to_string(), GREEN)
        } else if e > 0.0 {
            (format!("LONG {}", deg(e)), if e < 2.5 { 0xffc070 } else { RED })
        } else {
            (format!("SHORT {}", deg(e)), if e > -2.5 { 0xffc070 } else { RED })
        };
        // level meter: the green notch is on target
        let mx = xx + 27;
        cv.fill_rect(mx, yy + 2, 31, 3, 0x1a1a1a);
        cv.fill_rect(mx + 12, yy + 1, 7, 5, 0x2f5a2f);
        let pos = (e / 5.0).clamp(-1.0, 1.0) * 15.0;
        cv.fill_rect(mx + 15 + pos as i32 - 1, yy, 3, 7, col);
        cv.text(mx + 35, yy, &txt, col);
    }
}

fn zone_banner(cv: &mut Canvas, w: &World, time: f32) {
    let Some(s) = w.player_ship() else { return };
    let z = w.zone_at(s.center());
    let (txt, col) = if s.cover > 0 {
        (format!("COURIER COVER · {}s", (s.cover as f32 * TICK_SECS) as u32), CYAN)
    } else {
        match z {
            Zone::Harbor => {
                let h = w.harbor_at(s.center()).unwrap_or(0);
                (format!("{} HARBOR · safe at the dock", w.terrain.hub_name(h).to_uppercase()), GOLD)
            }
            Zone::Crown if s.lane_flag > 0 => (format!("CROWN WATERS · still flagged {}s", (s.lane_flag as f32 * TICK_SECS) as u32), 0xffa040),
            Zone::Crown => ("CROWN WATERS · no PvP".to_string(), GOLD),
            Zone::Lane => ("SHIPPING LANE · open PvP".to_string(), 0xffa040),
            Zone::Deep => {
                let at = &w.terrain.atlas;
                let c = s.center();
                let region = at.region_at(c).map(|r| at.regions[r].name.to_uppercase()).unwrap_or_default();
                let band = match at.band_at(c) {
                    crate::atlas::Band::Fringe => "FRINGE",
                    crate::atlas::Band::Reaches => "REACHES",
                    crate::atlas::Band::Wilds => "WILDS",
                    crate::atlas::Band::Wall => "STORM WALL",
                    crate::atlas::Band::Crown => "DEEP",
                };
                (format!("{} · {} · anything goes", region, band), RED)
            }
        }
    };
    let tw = font::width(&txt);
    let x = SCREEN_W / 2 - tw / 2;
    cv.blend_rect(x - 8, 4, tw + 16, 13, 0x0c1620, 0.75);
    cv.text_sh(x, 7, &txt, col);
    if w.fog_at(s.center()) > 0.5 {
        cv.text_center(SCREEN_W / 2, 20, "in fog — vision cut", 0xc8d2d8);
    } else if w.in_storm(s.center()) {
        let c = if (time * 4.0).sin() > 0.0 { RED } else { 0xffb0a0 };
        cv.text_center(SCREEN_W / 2, 20, "STORM — rigging and hull taking damage", c);
    }
}

fn compass(cv: &mut Canvas, w: &World, iso: &Camera) {
    let (cx, cy, r) = (SCREEN_W as f32 - 50.0, 34.0, 24.0);
    cv.circle(cx, cy, r + 2.0, 0x0c1620, 0.8);
    cv.ellipse_outline(cx, cy, r, r, 0x7a6438, 1.0);
    // the compass turns with the camera: the way you're looking is up
    let dir_of = |v: Vec2| iso.compass_dir(v);
    for (lbl, v, c) in [("N", v2(0.0, -1.0), GOLD), ("E", v2(1.0, 0.0), DIM), ("S", v2(0.0, 1.0), DIM), ("W", v2(-1.0, 0.0), DIM)] {
        let d = dir_of(v);
        let p = v2(cx, cy) + d * (r - 6.0);
        cv.text((p.x - 2.0) as i32, (p.y - 3.0) as i32, lbl, c);
    }
    // swell: the direction each wave train is rolling toward (dashed), the old one fainter
    for (k, sw) in w.sea.swells.iter().enumerate() {
        if sw.h < 0.02 {
            continue;
        }
        let d = dir_of(angle_vec(sw.angle));
        let a = if k == 0 { 0.9 } else { 0.45 };
        for j in 0..4 {
            let t0 = -14.0 + j as f32 * 7.5;
            let p0 = v2(cx, cy) + d * t0 + d.perp() * 2.5;
            let p1 = v2(cx, cy) + d * (t0 + 4.5) + d.perp() * 2.5;
            cv.thick_line(p0, p1, 1.0, 0xf2f6f0, a);
        }
        let tip = v2(cx, cy) + d * 18.0 + d.perp() * 2.5;
        cv.tri(tip + d * 2.0, tip - d * 2.0 + d.perp() * 2.5, tip - d * 2.0 - d.perp() * 2.5, 0xf2f6f0, a);
    }
    // wind arrow (blowing toward)
    let wd = dir_of(w.sea.wind.vec());
    let tail = v2(cx, cy) - wd * 13.0;
    let head = v2(cx, cy) + wd * 13.0;
    cv.thick_line(tail, head, 2.0, CYAN, 1.0);
    let side = wd.perp() * 4.0;
    cv.tri(head + wd * 3.0, head - wd * 3.0 + side, head - wd * 3.0 - side, CYAN, 1.0);
    // heading tick
    if let Some(s) = w.player_ship() {
        let hd = dir_of(w.bow(s));
        let a = v2(cx, cy) + hd * (r - 1.0);
        let b = v2(cx, cy) + hd * (r + 4.0);
        cv.thick_line(a, b, 2.0, 0xffffff, 1.0);
        let pf = if s.free { w.wind_factor_at(s.heading) } else { w.wind_factor(s.facing) };
        // points of sail by the angle off the wind (on any heading, not just the eight)
        let off = if s.free {
            crate::ship::wrap(s.heading - w.sea.wind.angle()).abs() / std::f32::consts::FRAC_PI_4
        } else {
            sg_engine::math::Dir8::steps_between(s.facing, w.sea.wind) as f32
        };
        let label = match off.round() as i32 {
            0 => "running",
            1 => "broad reach",
            2 => "beam reach",
            3 => "close-hauled",
            _ => "IN IRONS",
        };
        let col = if pf < 0.2 {
            RED
        } else if pf < 0.6 {
            0xffc070
        } else {
            GREEN
        };
        cv.text_center(cx as i32 - 10, (cy + r + 5.0) as i32, label, col);
    }
    let from = w.sea.wind.rot(4).name();
    let f = w.player_ship().map(|s| w.sea.force_at(s.center())).unwrap_or(w.sea.force);
    let wt = format!("wind {} F{:.0} {:.0}kn", from, f, w.sea.knots(f));
    let tw = font::width(&wt);
    cv.text_sh(SCREEN_W - 6 - tw, (cy + r + 15.0) as i32, &wt, CYAN);
}

fn mini(cv: &mut Canvas, w: &World, iso: &Camera, alpha: f32, minimap: &[Color]) {
    let (cx, cy, r) = (SCREEN_W - 50, 124, 38);
    let center = w.player_ship().map(|s| ship_pose(s, alpha).pos).unwrap_or(v2(30.0, 30.0));
    let scale = 0.8; // pixels per tile
    cv.circle(cx as f32, cy as f32, r as f32 + 2.0, 0x7a6438, 1.0);
    // turns with the camera (OSRS): the way you're looking is up
    let fwd = v2(iso.yaw.sin(), -iso.yaw.cos());
    let right = v2(iso.yaw.cos(), iso.yaw.sin());
    for my in -r..=r {
        for mx in -r..=r {
            if mx * mx + my * my > r * r {
                continue;
            }
            let wpt = center + right * (mx as f32 / scale) - fwd * (my as f32 / scale);
            let (wx, wy) = (wpt.x, wpt.y);
            let (tx, ty) = (wx as i32, wy as i32);
            let c = if tx >= 0 && ty >= 0 && tx < MAP && ty < MAP { minimap[(ty * MAP + tx) as usize] } else { 0x0b1a28 };
            cv.put(cx + mx, cy + my, c);
        }
    }
    let to_mini = |p: Vec2| {
        let d = p - center;
        v2(cx as f32 + d.dot(right) * scale, cy as f32 - d.dot(fwd) * scale)
    };
    let inside = |q: Vec2| (q.x - cx as f32).powi(2) + (q.y - cy as f32).powi(2) < (r * r) as f32;
    for wr in &w.wrecks {
        let q = to_mini(wr.pos);
        if inside(q) {
            cv.put(q.x as i32, q.y as i32, 0xc0a070);
        }
    }
    // shoals: a little white gull
    for sp in w.fishery.spots.iter().filter(|s| s.live()) {
        let q = to_mini(sp.pos);
        if inside(q) {
            let (x, y) = (q.x as i32, q.y as i32);
            for (dx, dy) in [(-2, -1), (-1, 0), (0, 1), (1, 0), (2, -1)] {
                cv.put(x + dx, y + dy, 0xf4f4f0);
            }
        }
    }
    for (k, isl) in w.terrain.islands.iter().enumerate() {
        let col = match isl.owner {
            // contested while you're dead (`respawn.rs`): it blinks white
            Owner::Player if w.afterlife.contested(k) => {
                if (w.tick / 3).is_multiple_of(2) {
                    crate::respawn::CONTESTED_COLOR
                } else {
                    Faction::Player.color()
                }
            }
            Owner::Player => Faction::Player.color(),
            Owner::Npc(k) => NPC_CREWS[k as usize].1 | 0x202020,
            _ => continue,
        };
        let q = to_mini(isl.center);
        if inside(q) {
            cv.fill_rect(q.x as i32 - 1, q.y as i32 - 1, 3, 3, col);
        }
    }
    // storm
    let q = to_mini(w.storm.pos);
    if inside(q) {
        cv.circle(q.x, q.y, w.storm.r * scale * 0.7, 0x404850, 0.5);
    }
    for s in &w.ships {
        if !s.alive || !w.visible(s) || s.id == w.player {
            continue;
        }
        let q = to_mini(s.center());
        if !inside(q) {
            continue;
        }
        let col = match s.faction {
            Faction::Pirate => 0xff4a3a,
            Faction::Merchant => 0xffffff,
            Faction::Crown | Faction::Hunter => GOLD,
            Faction::Player => CYAN,
        };
        cv.fill_rect(q.x as i32 - 1, q.y as i32 - 1, 2, 2, col);
    }
    // vision ring
    let vr = w.vision() * scale;
    cv.ellipse_outline(cx as f32, cy as f32, vr, vr, 0x9ad0e0, 0.35);
    // the camera's view
    for side in [-1.0f32, 1.0] {
        let d = v2((side * 0.44).sin(), -(side * 0.44).cos());
        cv.line_a(cx, cy, cx + (d.x * 16.0) as i32, cy + (d.y * 16.0) as i32, 0xffffff, 90);
    }
    // your heading
    if let Some(s) = w.player_ship() {
        let h = iso.compass_dir(w.bow(s));
        cv.thick_line(v2(cx as f32, cy as f32), v2(cx as f32, cy as f32) + h * 6.0, 1.5, 0xffffff, 1.0);
    }
    cv.fill_rect(cx - 1, cy - 1, 3, 3, 0xffffff);
    cv.text_center(cx, cy + r + 4, "[M] map", DIM);
}

fn offscreen(cv: &mut Canvas, w: &World, iso: &Camera, alpha: f32) {
    let Some(p) = w.player_ship() else { return };
    for s in &w.ships {
        if !s.alive || s.id == p.id || !w.visible(s) || s.faction == Faction::Crown {
            continue;
        }
        let pos = ship_pose(s, alpha).pos;
        let m = 8.0;
        if iso.visible(sg_engine::Vec3::from2(pos, 0.3), -m, SCREEN_W as f32, SCREEN_H as f32) {
            continue;
        }
        let c = v2(SCREEN_W as f32 / 2.0, SCREEN_H as f32 / 2.0);
        // direction on the compass sense: ahead is up, astern is down
        let d = iso.compass_dir(pos - p.center());
        let ex = (SCREEN_W as f32 / 2.0 - 14.0) / d.x.abs().max(0.001);
        let ey = (SCREEN_H as f32 / 2.0 - 14.0) / d.y.abs().max(0.001);
        let e = c + d * ex.min(ey);
        let col = match s.faction {
            Faction::Pirate => RED,
            Faction::Merchant => 0xf0f0e0,
            _ => CYAN,
        };
        let side = d.perp() * 4.0;
        cv.tri(e + d * 6.0, e + side, e - side, col, 0.9);
    }
}

/// Split a line into rows of at most `cols` characters, at spaces where it can.
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut rows = Vec::new();
    let mut cur = String::new();
    for word in text.split(' ') {
        let need = if cur.is_empty() { word.chars().count() } else { cur.chars().count() + 1 + word.chars().count() };
        if need > cols && !cur.is_empty() {
            rows.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
        while cur.chars().count() > cols {
            let head: String = cur.chars().take(cols).collect();
            let rest: String = cur.chars().skip(cols).collect();
            rows.push(head);
            cur = rest;
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    rows
}

/// The ship's log, framed, in the bottom-left corner: the latest news at the bottom, fading as
/// it ages. With the kraken on you, the bosun's shout closes it.
fn messages(cv: &mut Canvas, msgs: &[(String, u32, f32)], stations: bool, lift: i32) {
    const W: i32 = 262;
    let cols = ((W - 12) / font::ADVANCE) as usize;
    let mut rows: Vec<(String, Color, f32)> = Vec::new();
    for (text, col, age) in msgs.iter().rev().take(6) {
        let a = 1.0 - smoothstep(9.0, 12.0, *age);
        if a <= 0.05 {
            continue;
        }
        for (k, line) in wrap(text, cols).into_iter().enumerate().rev() {
            let l = if k > 0 { format!(" {}", line) } else { line };
            rows.push((l, *col, a));
        }
    }
    rows.truncate(7);
    rows.reverse();
    if rows.is_empty() && !stations {
        return;
    }
    let n = rows.len() as i32 + if stations { 1 } else { 0 };
    let h = n * 10 + 8;
    let (x, bottom) = (4, SCREEN_H - 36 - lift);
    let y = bottom - h;
    let fade = rows.iter().map(|r| r.2).fold(if stations { 1.0 } else { 0.0 }, f32::max);
    cv.blend_rect(x, y, W, h, 0x0c1620, 0.72 * fade);
    cv.rect(x, y, W, h, mix(0x0c1620, 0x7a6438, fade));
    let mut yy = y + 5;
    for (line, col, a) in &rows {
        cv.text_sh(x + 6, yy, line, mix(0x0c1620, *col, *a));
        yy += 10;
    }
    if stations {
        cv.fill_rect(x + 4, yy - 2, W - 8, 1, 0x3a3226);
        cv.text_sh(x + 6, yy + 1, ">", GOLD);
        cv.text_sh(x + 18, yy + 1, "Everyone to stations!", INK);
    }
}

/// The captain's orders, as a bar of keys over the bottom strip (on a ship of your own).
fn orders(cv: &mut Canvas, w: &World, lift: i32) {
    let Some(s) = w.player_ship() else { return };
    if s.is_longboat() || s.sinking.is_some() {
        return;
    }
    let sail = ["FURLED", "HALF SAIL", "FULL SAIL"][s.sail.min(2) as usize];
    let (pr, sr) = (s.reload[0] == 0, s.reload[1] == 0);
    let guns = match (pr, sr) {
        (true, true) => "GUNS READY",
        (true, false) => "PORT READY",
        (false, true) => "STBD READY",
        _ => "RELOADING",
    };
    let shot = format!("{} SHOT", s.ammo.name().to_uppercase());
    let board = w.board_candidate().is_some();
    let items: [(&str, String, bool, Color); 5] = [
        ("W/S", sail.to_string(), true, INK),
        ("Q/E", guns.to_string(), pr || sr, if pr || sr { GREEN } else { DIM }),
        ("1-3", shot, true, INK),
        ("B", "BOARD".into(), board, INK),
        ("TAB", "CAPTAIN".into(), true, INK),
    ];
    let gap = 14;
    let widths: Vec<i32> = items.iter().map(|(k, l, _, _)| font::width(&format!("[{}] {}", k, l))).collect();
    let total: i32 = widths.iter().sum::<i32>() + gap * (items.len() as i32 - 1) + 20;
    let x0 = (SCREEN_W - total) / 2 + 40;
    let y = SCREEN_H - 31 - lift;
    cv.blend_rect(x0, y, total, 15, 0x0c1620, 0.82);
    cv.rect(x0, y, total, 15, 0x7a6438);
    let mut x = x0 + 10;
    for (k, (key, label, on, col)) in items.iter().enumerate() {
        let kt = format!("[{}]", key);
        let kw = cv.text_sh(x, y + 4, &kt, if *on { GOLD } else { 0x6a6050 });
        cv.text_sh(x + kw + 6, y + 4, label, if *on { *col } else { DIM });
        x += widths[k] + gap;
        if k + 1 < items.len() {
            cv.fill_rect(x - gap / 2 - 1, y + 3, 1, 9, 0x3a3226);
        }
    }
}

/// What you can do right here, as a strip along the bottom of the screen (two rows if it
/// won't fit on one).
/// The key strip's prompts laid into rows (two at most) that fit the screen.
fn prompt_rows(prompts: &[String]) -> Vec<String> {
    if prompts.is_empty() {
        return Vec::new();
    }
    let room = SCREEN_W - 16;
    let mut rows: Vec<String> = vec![String::new()];
    for p in prompts {
        let last = rows.last_mut().unwrap();
        let cand = if last.is_empty() { p.clone() } else { format!("{}    {}", last, p) };
        if font::width(&cand) > room && !last.is_empty() {
            rows.push(p.clone());
        } else {
            *last = cand;
        }
    }
    rows.truncate(2);
    rows
}

fn prompts(cv: &mut Canvas, prompts: &[String]) {
    let rows = prompt_rows(prompts);
    if rows.is_empty() {
        return;
    }
    let room = SCREEN_W - 16;
    let n = rows.len() as i32;
    let top = SCREEN_H - 3 - 10 * n;
    cv.blend_rect(0, top - 3, SCREEN_W, SCREEN_H - top + 3, 0x0c1620, 0.85);
    cv.fill_rect(0, top - 3, SCREEN_W, 1, 0x7a6438);
    for (k, line) in rows.iter().enumerate() {
        let y = top + k as i32 * 10;
        let tw = font::width(line);
        let mut cx = if tw < room { SCREEN_W / 2 - tw / 2 } else { 8 };
        let mut in_key = false;
        for ch in line.chars() {
            if ch == '[' {
                in_key = true;
            }
            let col = if in_key { GOLD } else { INK };
            cv.text(cx, y, &ch.to_string(), col);
            if ch == ']' {
                in_key = false;
            }
            cx += font::ADVANCE;
        }
    }
}

fn status_corner(cv: &mut Canvas, w: &World) {
    let x = SCREEN_W - 104;
    let mut lines: Vec<(String, Color)> = Vec::new();
    let cd = w.courier_cooldown();
    lines.push(if cd == 0 {
        ("Courier: ready".to_string(), GREEN)
    } else {
        let s = (cd as f32 * TICK_SECS) as u32;
        (format!("Courier: {}:{:02}", s / 60, s % 60), DIM)
    });
    if let Some(s) = w.player_ship() {
        if !s.is_longboat() {
            let load = s.hold.load();
            let cap = s.haul();
            let col = if load > COURIER_HOLD_CAP { 0xffc070 } else { INK };
            lines.push((format!("Hold {}/{} wt", load, cap), col));
        }
    }
    if let Some(t) = w.flare_wait {
        lines.push((format!("Escort in {:.0}s", t as f32 * TICK_SECS), CYAN));
    }
    // a light backing, so it reads over a bright beach as well as the sea
    let wmax = lines.iter().map(|(t, _)| font::width(t)).max().unwrap_or(0);
    cv.blend_rect(x - 4, 173, wmax + 8, lines.len() as i32 * 10 + 4, 0x0c1620, 0.55);
    for (k, (t, c)) in lines.iter().enumerate() {
        cv.text_sh(x, 176 + k as i32 * 10, t, *c);
    }
}
