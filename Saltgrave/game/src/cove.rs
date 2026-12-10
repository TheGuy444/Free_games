//! Crown Cove: the hubs' waterfront towns in detail, and the shipyard that shows what the
//! Cove's stores really hold.
//!
//! The seed lays out each hub's store, pier and slip (`terrain.rs`); this module adds the rest
//! of the town around them: the yard warehouse, the market (stalls round the square and the
//! well), lamp posts up the street, carts and stacked goods on the quay, townsfolk about their
//! business, and the shipyard: stock bays of timber, rope, sailcloth, iron, tar, powder and
//! victuals beside the slip, a sheerlegs crane, the saw pit, and slips where the Crown's
//! privateers build their own hulls. No houses: a hub is the store, the market, the workshops
//! and the yard. Signs name each [`Place`] where it stands, a fingerpost points the way, and
//! [`Town::places`] is where the chart's harbor plan marks them.
//!
//! None of it is saved: it's laid out again from the seed (after the Crown's workshops, so it
//! keeps clear of them), so old saves get the new town too.
//!
//! The yard reads two hooks, and nothing else, from the simulation:
//! - [`World::cove_stock`]: what the Cove's stores hold of each good, against what they want
//!   to hold. Each stock bay fills and empties with its goods: a bare bay is a shortage.
//! - [`World::cove_hulls`]: privateer hulls under construction at the hub, with how far
//!   along each is. One stands on each privateer slip.

use crate::crafting::{Station, Workshops};
use crate::items::Item;
use crate::ship::HullKind;
use crate::terrain::{PropKind, Terrain};
use crate::world::World;
use sg_engine::math::{hash01, v2, Vec2};

/// A place in a Crown hub that its signs point you to, and the chart marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The Crown store at the pier head: storage, barter, the general store and the rest.
    Store,
    /// The pier, and the berth alongside it where your ship ties up.
    Dock,
    /// The market stalls round the square.
    Market,
    /// The slip and the shipwright, and the yard's stock bays.
    Shipyard,
    /// One of the Crown's workshops by the store.
    Workshop(Station),
}

/// The places a hub's fingerpost has an arm for, in order.
pub const FINGER_ARMS: [Place; 3] = [Place::Market, Place::Dock, Place::Shipyard];

impl Place {
    pub fn name(self) -> &'static str {
        match self {
            Place::Store => "Crown Store",
            Place::Dock => "Dock",
            Place::Market => "Market",
            Place::Shipyard => "Shipyard",
            Place::Workshop(s) => s.name(),
        }
    }
    /// The color its sign is painted, and its mark on the chart.
    pub fn color(self) -> u32 {
        match self {
            Place::Store => 0xf3c75a,
            Place::Dock => 0x6ab0e0,
            Place::Market => 0xe0704a,
            Place::Shipyard => 0xb08850,
            Place::Workshop(_) => 0xb0b8c0,
        }
    }
}

/// What a shipyard stock bay holds, and how it's drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stock {
    /// Pine, hardwood and ironwood: logs and sawn planks stacked on bearers.
    Timber,
    /// Rope and hemp: coils on a rack.
    Cordage,
    /// Canvas, cotton and silk: bolts of sailcloth under a lean-to.
    Sailcloth,
    /// Iron, cannon and shot: bar iron, guns on skids, a shot pyramid.
    Ironwork,
    /// Tar and pitch: black barrels.
    Tar,
    /// Powder: small red-banded kegs behind a low wall.
    Powder,
    /// Rations, fish, salt, rum, grain and sugar: sacks and casks.
    Victuals,
}

pub const ALL_STOCK: [Stock; 7] = [Stock::Timber, Stock::Cordage, Stock::Sailcloth, Stock::Ironwork, Stock::Tar, Stock::Powder, Stock::Victuals];

impl Stock {
    /// The bay a good is stacked in, if it goes in the yard at all.
    pub fn of(i: Item) -> Option<Stock> {
        // (its `bay` in `items::ITEMS`)
        i.def().bay
    }
    pub fn name(self) -> &'static str {
        match self {
            Stock::Timber => "timber",
            Stock::Cordage => "cordage",
            Stock::Sailcloth => "sailcloth",
            Stock::Ironwork => "ironwork",
            Stock::Tar => "tar",
            Stock::Powder => "powder",
            Stock::Victuals => "victuals",
        }
    }
}

/// A piece of a hub town beyond the seed's houses.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PieceKind {
    /// The Crown's yard warehouse: a long timber store with a hoist over its loading door. The
    /// goods stacked at the door follow the Cove's stock as a whole.
    Warehouse { w: f32, d: f32 },
    /// A market stall under a striped awning.
    Stall { awning: u32 },
    /// The town well.
    Well,
    /// A street lamp: lit at night.
    Lamp,
    /// A handcart, loaded or not.
    Cart,
    /// Barrels and crates stacked on the quay.
    Goods,
    /// A bollard on the quay edge.
    Bollard,
    /// A sheerlegs crane over the slip.
    Crane,
    /// The saw pit under an open shed.
    SawPit,
    /// A shipyard stock bay.
    Bay(Stock),
    /// A privateer slip: the `n`th hull of `World::cove_hulls` stands on it.
    Slip(u8),
    /// The stock yard's trodden earth, under its block of bays.
    YardGround,
    /// A painted board on a post, naming the place it stands at.
    Sign(Place),
    /// The fingerpost at the foot of the street: an arm toward each of [`FINGER_ARMS`], at
    /// these headings (radians, as `angle`).
    Fingerpost([f32; 3]),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub pos: Vec2,
    /// Which way it faces (radians, 0 = north, clockwise, as `Dir8::angle`).
    pub angle: f32,
    pub kind: PieceKind,
}

impl Piece {
    /// The round footprint you walk round, if it's solid.
    pub fn solid(&self) -> Option<f32> {
        match self.kind {
            PieceKind::Warehouse { .. }
            | PieceKind::Slip(_)
            | PieceKind::Lamp
            | PieceKind::Sign(_)
            | PieceKind::Fingerpost(_)
            | PieceKind::Bollard
            | PieceKind::Crane
            | PieceKind::YardGround => None,
            PieceKind::Stall { .. } => Some(0.2),
            PieceKind::Well => Some(0.13),
            PieceKind::Cart => Some(0.16),
            PieceKind::Goods => Some(0.13),
            PieceKind::SawPit => Some(0.32),
            PieceKind::Bay(_) => Some(0.45),
        }
    }
    /// A building's footprint you walk round (min, max): the extra houses, and the warehouse
    /// (whose long side runs along the shore).
    pub fn block(&self) -> Option<(Vec2, Vec2)> {
        let (hw, hd) = match self.kind {
            PieceKind::Warehouse { w, d } => {
                let f = sg_engine::math::angle_vec(self.angle);
                if f.x.abs() > f.y.abs() {
                    (d * 0.5, w * 0.5)
                } else {
                    (w * 0.5, d * 0.5)
                }
            }
            _ => return None,
        };
        Some((self.pos - v2(hw + 0.03, hd + 0.03), self.pos + v2(hw + 0.03, hd + 0.03)))
    }
    /// Roughly how much ground it covers (center, radius), for clearing it.
    fn footprint(&self) -> Option<(Vec2, f32)> {
        match self.kind {
            PieceKind::Warehouse { w, d } => Some((self.pos, w.max(d) * 0.6)),
            PieceKind::Crane => Some((self.pos, 0.3)),
            PieceKind::YardGround => Some((self.pos, 2.0)),
            PieceKind::Lamp | PieceKind::Bollard | PieceKind::Sign(_) | PieceKind::Fingerpost(_) => Some((self.pos, 0.05)),
            _ => self.solid().map(|r| (self.pos, r)),
        }
    }
}

/// Someone about the town: they walk to and fro between two spots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Townsfolk {
    pub a: Vec2,
    pub b: Vec2,
    pub coat: u32,
    pub sash: u32,
    /// Seconds for a there-and-back, and where in it they start.
    pub period: f32,
    pub phase: f32,
    /// A yard hand: they stop at each end and work (swing a mallet) rather than idle.
    pub worker: bool,
}

impl Townsfolk {
    /// Where they are at time `t` (seconds), which way they face, and whether they're walking.
    pub fn at(&self, t: f32) -> (Vec2, f32, bool) {
        let u = (t / self.period + self.phase).fract() * 2.0;
        // a pause at each end: walk 0.1..0.9 of each leg
        let (from, to, leg) = if u < 1.0 { (self.a, self.b, u) } else { (self.b, self.a, u - 1.0) };
        let k = ((leg - 0.1) / 0.8).clamp(0.0, 1.0);
        let k = k * k * (3.0 - 2.0 * k);
        let p = from + (to - from) * k;
        let d = to - from;
        let moving = leg > 0.1 && leg < 0.9;
        let face = if moving || !self.worker { d.x.atan2(-d.y) } else { (-d).x.atan2(d.y) };
        (p, face, moving)
    }
}

/// What the yard shows of a hub's Cove: its stock (good, have, target) and privateer hulls.
pub type CoveView = (Vec<(Item, u32, u32)>, Vec<(HullKind, f32)>);

/// One hub's town and yard.
#[derive(Clone, Debug, Default)]
pub struct Town {
    pub pieces: Vec<Piece>,
    pub folk: Vec<Townsfolk>,
    /// Where each of the hub's places is (what its signs point to, and the chart marks).
    pub places: Vec<(Place, Vec2)>,
    /// The seed's trees, bushes and rocks (prop indices) cleared for the town: not drawn, and
    /// not there to chop or break.
    pub cleared: Vec<usize>,
}

impl Terrain {
    /// Whether a prop (a tree, bush or rock) was cleared away for a hub's town.
    pub fn cleared(&self, prop: usize) -> bool {
        self.razed(prop) || self.towns.iter().any(|t| t.cleared.contains(&prop))
    }

    /// Whether a prop is one of the houses an older Crown hub had about its streets (kept in
    /// saves from then): the hubs are down to the store, the market and the yard now, so it's
    /// gone. Not drawn, and nothing to walk round.
    pub fn razed(&self, prop: usize) -> bool {
        let p = &self.props[prop];
        matches!(p.kind, PropKind::House { .. }) && p.island.is_some_and(|i| self.hubs.contains(&i))
    }
}

impl Town {
    /// Round obstacles to walk round: center, radius.
    pub fn rounds(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        let slips = self.pieces.iter().filter(|p| matches!(p.kind, PieceKind::Slip(_)));
        let slip_rounds = slips.flat_map(|p| {
            let av = sg_engine::math::angle_vec(p.angle);
            (-3..=3).map(move |k| (p.pos + av * (k as f32 * 0.42), 0.45))
        });
        self.pieces.iter().filter_map(|p| p.solid().map(|r| (p.pos, r))).chain(slip_rounds)
    }
    pub fn blocks(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        self.pieces.iter().filter_map(|p| p.block())
    }
}

/// Lay out every hub's town round what the seed has already put there.
pub fn lay_out(t: &Terrain, shops: &Workshops) -> Vec<Town> {
    (0..t.harbors.len()).map(|k| lay_out_hub(t, shops, k)).collect()
}

/// Ground being laid out: what's taken, and where's dry and level enough to build.
struct Ground<'a> {
    t: &'a Terrain,
    taken: Vec<(Vec2, f32)>,
}

impl Ground<'_> {
    fn dry(&self, p: Vec2, rad: f32, lo: f32, hi: f32) -> bool {
        [(0.0f32, 0.0f32), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7)].iter().all(|&(a, b)| {
            let g = self.t.height_at(p + v2(a, b) * rad);
            g > lo && g < hi
        })
    }
    fn free(&self, p: Vec2, rad: f32) -> bool {
        self.taken.iter().all(|&(q, rr)| q.dist(p) > rr + rad)
    }
    fn ok(&self, p: Vec2, rad: f32) -> bool {
        self.dry(p, rad, 0.04, 0.65) && self.free(p, rad)
    }
    /// The best spot passing `test` among `origin + ax * a + ay * b` over a grid of (a, b),
    /// nearest `(a0, b0)` first (b counts `bw` times as much as a).
    #[allow(clippy::too_many_arguments)]
    fn search(
        &self,
        origin: Vec2,
        ax: Vec2,
        ay: Vec2,
        a: (f32, f32),
        b: (f32, f32),
        step: f32,
        pref: (f32, f32),
        bw: f32,
        test: impl Fn(&Self, Vec2) -> bool,
    ) -> Option<Vec2> {
        let mut c: Vec<(f32, Vec2)> = Vec::new();
        let mut i = a.0;
        while i <= a.1 + 1e-4 {
            let mut j = b.0;
            while j <= b.1 + 1e-4 {
                c.push(((i - pref.0).abs() + (j - pref.1).abs() * bw, origin + ax * i + ay * j));
                j += step;
            }
            i += step;
        }
        c.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
        c.into_iter().map(|x| x.1).find(|&p| test(self, p))
    }
}

fn lay_out_hub(t: &Terrain, shops: &Workshops, k: usize) -> Town {
    let mut town = Town::default();
    let Some(&isl) = t.hubs.get(k) else { return town };
    let h = &t.harbors[k];
    let hub = t.islands[isl].center;
    let r = t.islands[isl].radius;
    let crown = &t.atlas.crowns[k];
    let out = (crown.bay - hub).norm();
    let square = hub - out * (r * 0.12);
    let d = h.facing.vec(); // seaward
    let inland = -d;
    let av = h.slip_facing.vec(); // along the slip, along the shore
    let seed = k as i32 * 977 + 13;

    // what's already built, as rounds to keep clear of (trees, bushes and rocks are cleared
    // where the town needs the ground)
    let mut g = Ground { t, taken: Vec::new() };
    for p in t.props.iter().filter(|p| p.island == Some(isl)) {
        match p.kind {
            PropKind::House { w, d, .. } | PropKind::Store { w, d, .. } => {
                let (lw, ld) = (w.max(d), w.min(d));
                let ax = if w >= d { v2(1.0, 0.0) } else { v2(0.0, 1.0) };
                let n = (lw / ld).ceil().max(1.0) as i32;
                for j in 0..n {
                    let u = if n == 1 { 0.0 } else { (j as f32 / (n - 1) as f32 - 0.5) * (lw - ld) };
                    g.taken.push((p.pos + ax * u, ld * 0.72 + 0.14));
                }
            }
            PropKind::Lighthouse => g.taken.push((p.pos, 0.7)),
            PropKind::Pier { len, dir } => {
                let pv = dir.vec();
                let mut s = -0.5;
                while s < len {
                    g.taken.push((p.pos + pv * s, h.pier_hw + 0.2));
                    s += 0.3;
                }
            }
            _ => {}
        }
    }
    for s in shops.sites.iter().filter(|s| s.island == isl) {
        g.taken.push((s.pos, 0.6));
    }
    for j in -4..=4 {
        g.taken.push((h.slip + av * (j as f32 * 0.45), 0.55));
    }
    g.taken.push((h.wright, 0.25));
    g.taken.push((h.door, 0.45));
    // keep the street from the store door up to the square open
    let street_len = h.door.dist(square);
    let sdir = (square - h.door).norm();
    // the market: on the square, or as near it as the ground's level enough for stalls (a
    // hub up a hill keeps its market lower down)
    let market = {
        let want = square + out * 1.2;
        let level = |g: &Ground, p: Vec2| g.dry(p, 1.8, 0.04, 0.6) && g.free(p, 0.6);
        if level(&g, want) {
            want
        } else {
            g.search(h.door, sdir, sdir.perp(), (1.5, street_len + 1.5), (-6.0, 6.0), 0.3, (street_len, 0.0), 1.0, level).unwrap_or(want)
        }
    };
    let side = sdir.perp();
    let mut s = 0.0;
    while s < street_len {
        g.taken.push((h.door + sdir * s, 0.3));
        s += 0.3;
    }
    // and the square itself
    g.taken.push((market, 0.55));

    // ---------------------------------------------------------------- the shipyard
    // privateer slips along the shore either side of the Crown's, or further up the yard
    let slip_ok = |g: &Ground, c: Vec2| {
        (-6..=6).all(|j| {
            let p = c + av * (j as f32 * 0.28);
            (0..=1).all(|i| {
                let q = p + inland * (i as f32 * 0.4);
                let h = t.height_at(q);
                h > 0.02 && h < 0.6
            }) && g.free(p, 0.45)
        })
    };
    for n in 0..2u8 {
        let Some(c) = g.search(h.slip, av, inland, (-9.0, 9.0), (-0.4, 3.0), 0.3, (0.0, 0.0), 2.5, |g, p| p.dist(h.slip) > 3.0 && slip_ok(g, p)) else {
            break;
        };
        for j in -4..=4 {
            g.taken.push((c + av * (j as f32 * 0.45), 0.55));
        }
        town.pieces.push(Piece { pos: c, angle: h.slip_facing.angle(), kind: PieceKind::Slip(n) });
        let at = c + d * 0.62 - av * 0.4;
        town.folk.push(Townsfolk {
            a: at,
            b: at + av * 0.9,
            coat: 0x5a4632,
            sash: 0x9a7a4a,
            period: 11.0 + n as f32 * 3.0,
            phase: 0.3 * n as f32,
            worker: true,
        });
    }
    // the sheerlegs over the seaward end of the Crown slip
    let crane = h.slip + av * 1.85 + d * 0.5;
    town.pieces.push(Piece { pos: crane, angle: h.slip_facing.angle(), kind: PieceKind::Crane });
    // stock bays and the saw pit in a yard of their own beside the slips: a block of 2 rows
    // of 4, as near the ways as the ground allows (else wherever each fits)
    let cells = |o: Vec2| -> Vec<Vec2> { (0..8).map(|i| o + av * ((i % 4) as f32 * 1.05 - 1.575) + inland * ((i / 4) as f32 * 1.0)).collect() };
    let block = g.search(h.slip, av, inland, (-10.0, 10.0), (-0.2, 5.0), 0.3, (0.0, 0.5), 2.5, |g, o| cells(o).iter().all(|&c| g.ok(c, 0.46)));
    let mut bays: Vec<Vec2> = Vec::new();
    let mut spots: Vec<Option<Vec2>> = match block {
        Some(o) => cells(o).into_iter().map(Some).collect(),
        None => vec![None; 8],
    };
    // the saw pit at the end of the block, nearest the timber
    let pit = spots.remove(3);
    for (i, stock) in ALL_STOCK.into_iter().enumerate() {
        let at = spots[i].or_else(|| g.search(h.slip, av, inland, (-5.0, 5.0), (1.1, 5.5), 0.35, (0.0, 1.0), 1.2, |g, p| g.ok(p, 0.5)));
        if let Some(p) = at {
            g.taken.push((p, 0.5));
            bays.push(p);
            town.pieces.push(Piece { pos: p, angle: h.slip_facing.angle(), kind: PieceKind::Bay(stock) });
        }
    }
    let pit = pit.or_else(|| g.search(h.slip, av, inland, (-4.5, 4.5), (1.0, 5.0), 0.35, (2.4, 1.2), 1.0, |g, p| g.ok(p, 0.4)));
    if let Some(p) = pit {
        g.taken.push((p, 0.45));
        town.pieces.push(Piece { pos: p, angle: h.slip_facing.angle(), kind: PieceKind::SawPit });
    }
    // the yard's trodden ground under it all
    if let Some(o) = block {
        town.pieces.push(Piece { pos: o + av * 0.0 + inland * 0.5, angle: h.slip_facing.angle(), kind: PieceKind::YardGround });
    }
    // yard hands carrying between the bays and the slip
    for (j, &b) in bays.iter().enumerate().take(3) {
        let to = h.slip + inland * 0.62 + av * (j as f32 * 0.6 - 0.6);
        town.folk.push(Townsfolk {
            a: b + (to - b).norm() * 0.38,
            b: to,
            coat: [0x6a5038, 0x4a5a6a, 0x7a3a2a][j],
            sash: 0xb08850,
            period: 9.0 + j as f32 * 2.3,
            phase: j as f32 * 0.37,
            worker: true,
        });
    }

    // ------------------------------------------------------------- the waterfront
    // the yard warehouse: a long store behind the quay, near the store and the yard
    let (ww, wd) = (1.6, 0.85);
    let ware_ok =
        |g: &Ground, p: Vec2| [-0.5f32, 0.0, 0.5].iter().all(|&a| g.ok(p + av * (a * ww * 0.75), wd * 0.6)) && g.free(p + d * (wd * 0.5 + 0.35), 0.25);
    if let Some(p) = g.search(h.store, av, inland, (-6.0, 6.0), (1.2, 5.5), 0.35, (-2.0, 1.6), 1.0, ware_ok) {
        for a in [-0.5f32, 0.0, 0.5] {
            g.taken.push((p + av * (a * ww * 0.75), wd * 0.6 + 0.05));
        }
        g.taken.push((p + d * (wd * 0.5 + 0.3), 0.3));
        town.pieces.push(Piece { pos: p, angle: h.facing.angle(), kind: PieceKind::Warehouse { w: ww, d: wd } });
    }
    // bollards along the quay either side of the pier root
    let quay = h.pier.0 - d * 0.15;
    for j in [-2.2f32, -1.6, 1.6, 2.2] {
        let p = quay + av * j;
        let gh = t.height_at(p);
        if gh > 0.0 && gh < 0.2 && g.free(p, 0.08) {
            town.pieces.push(Piece { pos: p, angle: 0.0, kind: PieceKind::Bollard });
        }
    }
    // goods stacked on the quay and carts by the store
    let mut placed = 0;
    for (j, &(along, back)) in
        [(-0.95f32, 0.35f32), (0.95, 0.45), (-1.3, 1.0), (1.35, 1.1), (0.0, 2.4), (-2.0, 0.6), (2.0, 0.7), (-2.6, 1.2), (2.6, 1.3)].iter().enumerate()
    {
        let p = h.door + av * along + inland * back;
        if placed >= 6 || !g.dry(p, 0.15, 0.02, 0.65) || !g.free(p, 0.15) {
            continue;
        }
        g.taken.push((p, 0.16));
        let kind = if j % 3 == 1 { PieceKind::Cart } else { PieceKind::Goods };
        town.pieces.push(Piece { pos: p, angle: hash01(seed, j as i32, 3) * std::f32::consts::TAU, kind });
        placed += 1;
    }

    // ---------------------------------------------------------------- the town
    // the market round the square, and the well in the middle of it
    if let Some(p) = g.search(market, out, out.perp(), (-1.5, 1.5), (-1.5, 1.5), 0.25, (0.0, 0.0), 1.0, |g, p| g.ok(p, 0.16)) {
        g.taken.push((p, 0.2));
        town.pieces.push(Piece { pos: p, angle: 0.0, kind: PieceKind::Well });
    }
    let awnings = [0xb83a2e, 0x2e6ab8, 0xd8a020, 0x3a8a4a, 0x8a3a8a];
    let mut stalls = 0;
    for j in 0..24 {
        if stalls >= 5 {
            break;
        }
        let a = j as f32 / 24.0 * std::f32::consts::TAU * 2.0 + hash01(seed, 1, 9) * 3.0;
        let rr = 1.6 + 0.6 * hash01(seed, j, 11) + (j / 12) as f32 * 0.5;
        let p = market + v2(a.cos(), a.sin()) * rr;
        if !g.ok(p, 0.24) {
            continue;
        }
        g.taken.push((p, 0.26));
        let face = (market - p).norm();
        town.pieces.push(Piece { pos: p, angle: face.x.atan2(-face.y), kind: PieceKind::Stall { awning: awnings[stalls % awnings.len()] } });
        stalls += 1;
    }
    // street lamps up the street to the square, and by the pier head
    let mut s = 0.9;
    let mut n = 0;
    while s < street_len - 0.5 {
        let p = h.door + sdir * s + side * (if n % 2 == 0 { 0.42 } else { -0.42 });
        if g.dry(p, 0.05, 0.03, 0.75) && g.free(p, 0.05) {
            town.pieces.push(Piece { pos: p, angle: 0.0, kind: PieceKind::Lamp });
        }
        s += 1.4;
        n += 1;
    }
    for a in [-0.75f32, 0.75] {
        let p = h.pier.0 + av * a - d * 0.1;
        if t.height_at(p) > 0.0 && g.free(p, 0.05) {
            town.pieces.push(Piece { pos: p, angle: 0.0, kind: PieceKind::Lamp });
        }
    }
    // ------------------------------------------------------------------ the signs
    // where everything is, and a painted board at each so you can find it on foot
    town.places.push((Place::Store, h.store));
    town.places.push((Place::Dock, (h.pier.0 + h.pier.1) * 0.5));
    town.places.push((Place::Market, market));
    town.places.push((Place::Shipyard, h.slip));
    for s in shops.sites.iter().filter(|s| s.island == isl && s.crown) {
        town.places.push((Place::Workshop(s.station), s.pos));
    }
    // each board turned to face the street
    let street_mid = h.door + sdir * (street_len * 0.4);
    let sign = |g: &mut Ground, town: &mut Town, place: Place, at: Option<Vec2>| {
        if let Some(p) = at {
            g.taken.push((p, 0.1));
            let to = street_mid - p;
            town.pieces.push(Piece { pos: p, angle: to.x.atan2(-to.y), kind: PieceKind::Sign(place) });
        }
    };
    let sign_ok = |g: &Ground, p: Vec2| g.dry(p, 0.06, 0.03, 0.75) && g.free(p, 0.08);
    // the store's by its door, the dock's at the root of the pier
    let at = g.search(h.door, av, inland, (-1.2, 1.2), (-0.1, 0.8), 0.1, (0.55, 0.1), 1.0, sign_ok);
    sign(&mut g, &mut town, Place::Store, at);
    let at = g.search(h.pier.0, av, inland, (-1.4, 1.4), (-0.2, 0.8), 0.1, (0.0, 0.0), 1.0, sign_ok);
    sign(&mut g, &mut town, Place::Dock, at);
    // the market's at the edge of the square, toward the street
    let edge = market + (h.door - market).norm() * 1.4;
    let at = g.search(edge, sdir, side, (-1.2, 1.2), (-1.2, 1.2), 0.15, (0.0, 0.0), 1.0, sign_ok);
    sign(&mut g, &mut town, Place::Market, at);
    // the yard's between the slip and the street
    let at = g.search(h.wright, av, inland, (-1.5, 1.5), (-0.3, 1.5), 0.1, (0.0, 0.4), 1.0, sign_ok);
    sign(&mut g, &mut town, Place::Shipyard, at);
    let mut sites: Vec<(Station, Vec2)> = shops.sites.iter().filter(|s| s.island == isl && s.crown).map(|s| (s.station, s.pos)).collect();
    sites.sort_by_key(|s| s.0);
    for (st, pos) in sites {
        let to_street = (h.door - pos).norm();
        let at = g.search(pos + to_street * 0.6, to_street, to_street.perp(), (-0.4, 0.4), (-0.6, 0.6), 0.1, (0.0, 0.3), 1.0, sign_ok);
        sign(&mut g, &mut town, Place::Workshop(st), at);
    }
    // the fingerpost a few steps up the street from the store door
    let post = g.search(h.door, sdir, side, (0.6, 2.0), (-0.8, 0.8), 0.1, (0.9, 0.45), 1.0, sign_ok);
    if let Some(p) = post {
        let arms = FINGER_ARMS.map(|pl| {
            let to = town.places.iter().find(|x| x.0 == pl).map(|x| x.1).unwrap_or(p) - p;
            to.x.atan2(-to.y)
        });
        g.taken.push((p, 0.1));
        town.pieces.push(Piece { pos: p, angle: 0.0, kind: PieceKind::Fingerpost(arms) });
    }

    // townsfolk: along the street, across the square, along the quay
    let coats = [0x7a3a2a, 0x3a4a6a, 0x5a6a3a, 0x8a7a5a, 0x4a3a5a, 0x6a2a3a];
    let sashes = [0xd8c090, 0xa04030, 0xe8e0d0, 0x2e6ab8, 0xd8a020, 0x9ab0c0];
    let routes = [
        (h.door + sdir * 0.6, h.door + sdir * (street_len * 0.9)),
        (market + side * 1.0, market - side * 1.2),
        (quay + av * 2.4 + inland * 0.35, quay - av * 2.4 + inland * 0.35),
        (h.door + sdir * (street_len * 0.5) + side * 0.15, market - out * 0.6),
        (market - out * 0.8 + side * 0.7, market + out * 0.8 - side * 0.5),
        (h.door + inland * 0.5 + av * 0.6, h.door + inland * 0.5 + av * 2.6),
        (h.door + sdir * (street_len * 0.3) - side * 0.15, h.door + sdir * (street_len * 0.75) - side * 0.15),
    ];
    for (j, &(a, b)) in routes.iter().enumerate() {
        let ok = (0..=8).all(|i| {
            let p = a + (b - a) * (i as f32 / 8.0);
            let gh = t.height_at(p);
            gh > 0.03 && gh < 0.75 && g.taken.iter().all(|&(q, rr)| q.dist(p) > rr * 0.7 || rr < 0.35)
        });
        if !ok {
            continue;
        }
        town.folk.push(Townsfolk {
            a,
            b,
            coat: coats[j % coats.len()],
            sash: sashes[(j + k) % sashes.len()],
            period: 16.0 + hash01(seed, j as i32, 21) * 10.0,
            phase: hash01(seed, j as i32, 22),
            worker: false,
        });
    }

    // clear the trees, bushes and rocks from under it all
    let under: Vec<(Vec2, f32)> = town.rounds().chain(town.pieces.iter().filter_map(|p| p.footprint())).collect();
    town.cleared = t
        .props
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.island == Some(isl)
                && matches!(p.kind, PropKind::Palm | PropKind::Pine | PropKind::Oak | PropKind::Rock | PropKind::Shrub | PropKind::Cactus | PropKind::Reeds)
        })
        .filter(|(_, p)| under.iter().any(|&(c, rr)| c.dist(p.pos) < rr + 0.55))
        .map(|(i, _)| i)
        .collect();
    town
}

/// How full a stock bay is, 0..=1, from the Cove's stock.
pub fn bay_fill(stock: &[(Item, u32, u32)], bay: Stock) -> f32 {
    let (mut have, mut want) = (0u32, 0u32);
    for &(i, h, t) in stock {
        if Stock::of(i) == Some(bay) {
            have += h.min(t.max(h));
            want += t;
        }
    }
    if want == 0 {
        0.0
    } else {
        (have as f32 / want as f32).clamp(0.0, 1.0)
    }
}

/// How full the Cove's stores are overall, 0..=1 (the goods at the warehouse door).
pub fn overall_fill(stock: &[(Item, u32, u32)]) -> f32 {
    let (mut have, mut want) = (0u32, 0u32);
    for &(_, h, t) in stock {
        have += h.min(t);
        want += t;
    }
    if want == 0 {
        0.0
    } else {
        have as f32 / want as f32
    }
}

impl World {
    /// What the Cove's stores at `hub` hold of each good, and what they want to hold:
    /// (good, have, target). The Crown store's real stock (see `privateers.rs`).
    pub fn cove_stock(&self, hub: usize) -> Vec<(Item, u32, u32)> {
        self.store_stock(hub)
    }

    /// Privateer hulls under construction at `hub`, and how far along each is (0..=1). One
    /// stands on each of the yard's privateer slips; a launched hull leaves the list.
    pub fn cove_hulls(&self, hub: usize) -> Vec<(HullKind, f32)> {
        self.privateer_hulls(hub)
    }
}
