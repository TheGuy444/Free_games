//! The playable map: the demo-scale atlas rasterized into tiles, plus islands, docks,
//! currents and props. Heights come from `Atlas::height`, the same function a server would use
//! to stream chunks of the full-size world.

use crate::atlas::{Atlas, Biome, Deposit, Shape, Tier, WorldSpec, CROWNS};
use crate::landscape::{self, Landform, Zone};
use sg_engine::math::{hash01, smoothstep, v2, Dir8, Vec2};
use sg_engine::Rng;

pub use crate::atlas::polyline_dist;

/// Tiles per side of the demo map (`WorldSpec::demo().size`).
pub const MAP: i32 = 1024;

/// Water shallower than this stops every hull except a longboat.
pub const H_SMALL_HULL: f32 = -0.12;
/// Deep-draft hulls (Frigate and up) need water deeper than this.
pub const H_DEEP_HULL: f32 = -0.36;
pub const H_LONGBOAT: f32 = -0.03;

/// Island tiers double as the island "kind" the game logic matches on.
pub type IslandKind = Tier;

/// Ground palette per tile (land colors, props).
pub const BIOME_BREAKERS: u8 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Unclaimed,
    Crown,
    Player,
    Npc(u8),
}

pub const NPC_CREWS: [(&str, u32); 3] = [("Red Hand", 0xc0392b), ("Black Gulls", 0x1d1d1d), ("Drowned Men", 0x5b2c83)];

#[derive(Clone, Debug)]
pub struct Island {
    pub name: String,
    pub center: Vec2,
    pub radius: f32,
    pub kind: IslandKind,
    pub deposits: Vec<Deposit>,
    pub stock: f32,
    pub max_stock: f32,
    pub owner: Owner,
    /// A water tile next to the island where ships tie up.
    pub dock: (i32, i32),
    /// Static cannon battery (NPC-held coves).
    pub battery_reload: u32,
    /// The wave in which the fog lifts and it can be claimed and worked.
    pub wave: u8,
    pub region: Option<usize>,
    pub crown: Option<usize>,
    pub biome: Biome,
    pub shape: Shape,
    pub orient: f32,
    /// The shape of its high ground: rolling hills, a ridge, a mesa, a caldera...
    pub landform: Landform,
    /// Its seed, for the zone noise.
    pub seed: u32,
}

impl Island {
    /// Roughly how far `p` is outside the shore (negative inside), honoring the island's shape.
    pub fn shore_dist(&self, p: Vec2) -> f32 {
        let a = (p.y - self.center.y).atan2(p.x - self.center.x);
        p.dist(self.center) - self.radius * self.shape.reach(a - self.orient)
    }

    /// The main good (first deposit), if any.
    pub fn resource(&self) -> Option<crate::items::Item> {
        self.deposits.first().map(|d| d.item)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum PropKind {
    Palm,
    Pine,
    /// A broadleaf tree: a stout trunk and a round, lumpy crown.
    Oak,
    Rock,
    /// A low bush: gorse on the heath, brush in the scrub, undergrowth in the jungle.
    Shrub,
    /// A clump of reeds standing in a marsh.
    Reeds,
    /// A many-armed cactus in the dry Keys.
    Cactus,
    /// Box building: footprint w x d (world units), wall height, wall color, roof color.
    House {
        w: f32,
        d: f32,
        h: f32,
        wall: u32,
        roof: u32,
        /// Which wall the door is in: 0 = south (+y), 1 = east, 2 = north, 3 = west.
        face: u8,
    },
    /// The dockside store: a house with a sign over the door and goods stacked outside.
    Store {
        w: f32,
        d: f32,
        face: u8,
        roof: u32,
    },
    Lighthouse,
    Buoy {
        red: bool,
    },
    Pier {
        len: f32,
        dir: Dir8,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub pos: Vec2,
    pub kind: PropKind,
    pub island: Option<usize>,
}

/// A Crown hub's waterfront, laid out at a person's scale: the berth your ship ties up at, the
/// pier alongside it, and the store at the pier head where goods go straight into your hold.
#[derive(Clone, Debug)]
pub struct Harbor {
    /// Where a moored ship's centerline lies (world point; she ties up here or a little
    /// further out, whatever her length), and her heading (bow to seaward).
    pub berth: Vec2,
    /// The 10 m navigation cell of the berth, for route planning.
    pub berth_cell: (i32, i32),
    pub facing: Dir8,
    /// Pier deck from its root on the shore to its seaward end, and its half-width.
    pub pier: (Vec2, Vec2),
    pub pier_hw: f32,
    /// The store: footprint center and size (x, y), and the spot in front of its door.
    pub store: Vec2,
    pub store_size: (f32, f32),
    pub door: Vec2,
    /// The slipway on the quay where hulls are built: center and the way her bow points.
    pub slip: Vec2,
    pub slip_facing: Dir8,
    /// Where the shipwright stands, by the slip.
    pub wright: Vec2,
}

/// The pier's deck height above the water.
pub const PIER_Z: f32 = 0.14;

#[derive(Clone, Debug)]
pub struct Current {
    pub a: Vec2,
    pub b: Vec2,
    pub dir: Dir8,
    pub strength: f32,
}

pub struct Terrain {
    pub atlas: Atlas,
    pub h: Vec<f32>,
    /// Signed distance to the Reef Line: negative inside Crown waters.
    pub crown_sd: Vec<f32>,
    pub lane: Vec<bool>,
    /// 0 = no current, otherwise 1 + index into `currents`.
    pub current: Vec<u8>,
    pub currents: Vec<Current>,
    pub islands: Vec<Island>,
    /// Island index of each Crown hub, in Crown order (atlas `crowns`).
    pub hubs: Vec<usize>,
    /// Each hub's waterfront, in the same order.
    pub harbors: Vec<Harbor>,
    pub props: Vec<Prop>,
    /// Each hub's town and shipyard beyond the seed's houses (see `cove.rs`), in hub order.
    /// Laid out by `World::new` once the Crown's workshops are placed.
    pub towns: Vec<crate::cove::Town>,
    /// Ground palette per tile (`Biome as u8`, or `BIOME_BREAKERS`).
    pub biome: Vec<u8>,
    /// The kind of ground per tile (`Zone as u8`; `Zone::Sea` off the islands).
    pub zone: Vec<u8>,
}

#[inline]
pub fn idx(x: i32, y: i32) -> usize {
    (y * MAP + x) as usize
}
#[inline]
pub fn in_bounds(x: i32, y: i32) -> bool {
    x >= 0 && y >= 0 && x < MAP && y < MAP
}

fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.len_sq()).clamp(0.0, 1.0);
    (a + ab * t).dist(p)
}

/// Stock an island holds per unit of deposit richness.
fn base_stock(t: Tier) -> f32 {
    match t {
        Tier::Hub | Tier::Starter => 60.0,
        Tier::Islet => 60.0,
        Tier::Isle => 80.0,
        Tier::Stronghold => 110.0,
        _ => 0.0,
    }
}

/// Waves open when a new demo starts (0-based, inclusive).
pub const DEMO_START_WAVE: u8 = 1;

impl Terrain {
    pub fn generate(seed: u64) -> Terrain {
        let spec = WorldSpec::demo();
        assert_eq!(spec.size, MAP, "demo map size");
        Terrain::from_atlas(Atlas::generate(spec, seed))
    }

    pub fn from_atlas(atlas: Atlas) -> Terrain {
        let n = (MAP * MAP) as usize;
        let mut rng = Rng::new(atlas.seed ^ 0x7e44a1);
        let mut t = Terrain {
            h: vec![0.0; n],
            crown_sd: vec![0.0; n],
            lane: vec![false; n],
            current: vec![0; n],
            currents: Vec::new(),
            islands: Vec::new(),
            hubs: Vec::new(),
            harbors: Vec::new(),
            props: Vec::new(),
            towns: Vec::new(),
            biome: vec![0; n],
            zone: vec![0; n],
            atlas,
        };
        // --- heights, the Reef Line, lanes: a pure function per tile, so rows run in parallel
        {
            let atlas = &t.atlas;
            let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 16);
            let rows = (MAP as usize).div_ceil(threads);
            let w = MAP as usize;
            std::thread::scope(|sc| {
                let chunks =
                    t.h.chunks_mut(rows * w)
                        .zip(t.crown_sd.chunks_mut(rows * w))
                        .zip(t.lane.chunks_mut(rows * w))
                        .zip(t.biome.chunks_mut(rows * w))
                        .enumerate();
                for (k, (((h, sd), lane), biome)) in chunks {
                    sc.spawn(move || {
                        let y0 = k * rows;
                        for j in 0..h.len() {
                            let (x, y) = ((j % w) as f32, (y0 + j / w) as f32);
                            let p = v2(x + 0.5, y + 0.5);
                            h[j] = atlas.height(p);
                            sd[j] = atlas.crown_sd(p);
                            let in_lane = atlas.lanes.iter().any(|l| l.dist_within(p, atlas.spec.lane_w + 0.3).is_some());
                            let at_harbor = atlas.crowns.iter().any(|c| p.dist(c.bay) < c.hub_r * 0.75);
                            lane[j] = in_lane && sd[j] < 3.0 && !at_harbor;
                            let r = p.dist(atlas.center);
                            biome[j] = if r > atlas.spec.wall_r - 3.0 {
                                BIOME_BREAKERS
                            } else if sd[j] < 0.0 {
                                CROWNS[atlas.crowns[atlas.crown_quarter(p)].spec].biome as u8
                            } else {
                                atlas.region_at(p).map(|r| atlas.regions[r].arch().biome as u8).unwrap_or(0)
                            };
                        }
                    });
                }
            });
        }
        // --- islands
        let defs = t.atlas.islands.clone();
        for d in defs.iter() {
            let dock = if d.tier == Tier::Hub {
                let h = t.plan_harbor(d.crown.unwrap());
                let b = h.berth_cell;
                t.harbors.push(h);
                b
            } else {
                t.find_dock(d.center, d.radius)
            };
            let max = d.deposits.iter().map(|x| x.rich).sum::<f32>() * base_stock(d.tier);
            let owner = match d.tier {
                Tier::Hub | Tier::Starter => Owner::Crown,
                _ => Owner::Unclaimed,
            };
            if d.tier == Tier::Hub {
                t.hubs.push(t.islands.len());
            }
            t.islands.push(Island {
                name: d.name.clone(),
                center: d.center,
                radius: d.radius,
                kind: d.tier,
                deposits: d.deposits.clone(),
                stock: max,
                max_stock: max,
                owner,
                dock,
                battery_reload: 0,
                wave: d.wave,
                region: d.region,
                crown: d.crown,
                biome: d.biome,
                shape: d.shape,
                orient: d.orient,
                landform: d.landform(),
                seed: d.seed,
            });
        }
        // land takes its island's biome, and each tile of it a zone (beach, marsh, woods...)
        for y in 0..MAP {
            for x in 0..MAP {
                let i = idx(x, y);
                if t.h[i] > -0.05 && t.biome[i] != BIOME_BREAKERS {
                    let p = v2(x as f32 + 0.5, y as f32 + 0.5);
                    if let Some(ii) = t.island_at(p) {
                        let isl = &t.islands[ii];
                        t.biome[i] = isl.biome as u8;
                        if t.h[i] > 0.0 && isl.kind != Tier::Rock {
                            let wet = landscape::wetness(p, isl.biome, isl.seed);
                            t.zone[i] = landscape::zone(isl.biome, isl.landform, t.h[i], wet, isl.kind == Tier::Hub) as u8;
                        }
                    }
                }
            }
        }
        // NPC crews hold the nearest open Strongholds (or Isles if there aren't enough)
        let mut held: Vec<usize> = (0..t.islands.len()).filter(|&i| t.islands[i].kind == Tier::Stronghold && t.islands[i].wave <= DEMO_START_WAVE).collect();
        let mut isles: Vec<usize> = (0..t.islands.len()).filter(|&i| t.islands[i].kind == Tier::Isle && t.islands[i].wave <= DEMO_START_WAVE).collect();
        let c0 = t.atlas.center;
        isles.sort_by(|&a, &b| t.islands[b].center.dist(c0).partial_cmp(&t.islands[a].center.dist(c0)).unwrap());
        held.extend(isles);
        for (k, &i) in held.iter().take(NPC_CREWS.len()).enumerate() {
            t.islands[i].owner = Owner::Npc(k as u8);
        }
        // --- currents: polylines become tile-marked segments; islands interrupt them
        for c in t.atlas.currents.clone() {
            for w in c.path.windows(2) {
                if t.currents.len() >= 254 {
                    break;
                }
                t.currents.push(Current { a: w[0], b: w[1], dir: Dir8::from_vec(w[1] - w[0]), strength: c.strength });
                let ci = t.currents.len() as u8;
                let (x0, x1) = ((w[0].x.min(w[1].x) - 2.0) as i32, (w[0].x.max(w[1].x) + 2.0) as i32);
                let (y0, y1) = ((w[0].y.min(w[1].y) - 2.0) as i32, (w[0].y.max(w[1].y) + 2.0) as i32);
                for y in y0.max(0)..=y1.min(MAP - 1) {
                    for x in x0.max(0)..=x1.min(MAP - 1) {
                        let p = v2(x as f32 + 0.5, y as f32 + 0.5);
                        let i = idx(x, y);
                        if seg_dist(p, w[0], w[1]) < 1.8 && t.h[i] < H_DEEP_HULL && t.crown_sd[i] > 2.0 && !t.lane[i] {
                            t.current[i] = ci;
                        }
                    }
                }
            }
        }
        t.place_props(&mut rng);
        t
    }

    /// Lay out a hub's waterfront: a berth in the harbor basin where any hull fits bow to
    /// seaward, a pier along its port side from the shore, and the store at the pier head.
    fn plan_harbor(&self, k: usize) -> Harbor {
        let c = self.atlas.crowns[k].clone();
        let out = (c.bay - c.hub).norm();
        let facing = Dir8::from_vec(out);
        let d = facing.vec();
        let side = v2(-d.y, d.x); // port, looking seaward
        let (dx, dy) = facing.delta();
        let (sx, sy) = (-dy.signum(), dx.signum());
        let fits = |t: (i32, i32)| {
            (-2..=2).all(|k| {
                let (x, y) = (t.0 + dx * k, t.1 + dy * k);
                self.passable(x, y, true) && self.passable(x + sx, y + sy, true) && self.passable(x - sx, y - sy, true)
            })
        };
        // walk out from the head of the basin until a galleon would fit
        let mut berth = (c.bay.x as i32, c.bay.y as i32);
        let mut s = c.hub_r * 0.24 + 1.0;
        while s < c.hub_r * 1.2 {
            let p = c.hub + out * s;
            let t = (p.x as i32, p.y as i32);
            if fits(t) {
                berth = t;
                break;
            }
            s += 0.5;
        }
        let line = v2(berth.0 as f32 + 0.5, berth.1 as f32 + 0.5);
        let pier_hw = 0.26;
        let off = side * 1.14;
        // the pier runs back along the berth until it meets the shore
        let mut back = 0.0;
        while back < 12.0 && self.height_at(line + off - d * back) < 0.02 {
            back += 0.25;
        }
        let root = line + off - d * (back + 0.6);
        let tip = line + off + d * 2.6;
        // the store stands at the pier head, its door facing the water
        let store_size = (1.3, 1.0);
        let store = root - d * 1.2 + side * 0.4;
        let door = root - d * 0.35;
        // the slipway: a hull's length of level quay along the shore, beside the pier head
        let along = Dir8::from_vec(side);
        let av = along.vec();
        let land_all = |c: Vec2| {
            (-6..=6).all(|k| {
                let p = c + av * (k as f32 * 0.25);
                (-1..=1).all(|j| {
                    let h = self.height_at(p + d * (j as f32 * 0.5));
                    h > 0.04 && h < 0.45
                })
            })
        };
        let mut slip = root - d * 1.6 - side * 3.2;
        'find: for back in [1.6f32, 2.2, 2.8, 3.4] {
            for s in [-3.2f32, -4.0, 3.8, 4.6] {
                let c = root - d * back + side * s;
                if land_all(c) {
                    slip = c;
                    break 'find;
                }
            }
        }
        // the shipwright stands between the slip and the water, watching the work
        let wright = slip + d * 0.75 + av * 0.6;
        Harbor { berth: line, berth_cell: berth, facing, pier: (root, tip), pier_hw, store, store_size, door, slip, slip_facing: along, wright }
    }

    /// A navigable tile near the island shore, preferring the side facing the Crown.
    fn find_dock(&self, c: Vec2, r: f32) -> (i32, i32) {
        let toward = (self.atlas.center - c).norm();
        let mut best = (c.x as i32, c.y as i32);
        let mut best_score = f32::MAX;
        for y in (c.y - r - 4.0) as i32..=(c.y + r + 4.0) as i32 {
            for x in (c.x - r - 4.0) as i32..=(c.x + r + 4.0) as i32 {
                if !self.passable(x, y, false) {
                    continue;
                }
                // all neighbours passable, so a 2-tile hull can sit here
                if !(-1..=1).all(|dy| (-1..=1).all(|dx| self.passable(x + dx, y + dy, false))) {
                    continue;
                }
                let p = v2(x as f32 + 0.5, y as f32 + 0.5);
                let d = p.dist(c);
                let face = (p - c).norm().dot(toward);
                let score = d - face * 2.0;
                if score < best_score {
                    best_score = score;
                    best = (x, y);
                }
            }
        }
        best
    }

    fn place_props(&mut self, rng: &mut Rng) {
        for y in 0..MAP {
            for x in 0..MAP {
                let i = idx(x, y);
                let h = self.h[i];
                if h <= 0.07 {
                    continue;
                }
                let p = v2(x as f32 + 0.5, y as f32 + 0.5);
                let r = hash01(x, y, 0x7ee);
                let jitter = v2(hash01(x, y, 11) * 0.6 + 0.2, hash01(x, y, 12) * 0.6 + 0.2);
                let pos = v2(x as f32, y as f32) + jitter;
                if self.biome[i] == BIOME_BREAKERS {
                    if h > 0.12 && r < 0.25 {
                        self.props.push(Prop { pos, kind: PropKind::Rock, island: None });
                    }
                    continue;
                }
                let island = self.island_at(p);
                if let Some(ii) = island {
                    if self.islands[ii].kind == Tier::Hub {
                        continue; // hubs get towns instead
                    }
                    if self.islands[ii].kind.claimable() && self.islands[ii].center.dist(p) < 2.2 {
                        continue; // leave room for a cove
                    }
                }
                let biome = Biome::from_u8(self.biome[i]);
                // what grows here follows the zone: thick woods and jungle, open meadows, reed
                // beds in the marsh, gorse on the heath, cactus in the scrub, bare rock up top
                let zone = Zone::from_u8(self.zone[i]);
                let zone = if zone == Zone::Sea { Zone::Meadow } else { zone };
                let (trees, pine, rocks, under) = landscape::cover(zone, biome);
                // just above the tide only reeds and low brush take root
                let (trees, rocks) = if h <= 0.12 { (0.0, 0.0) } else { (trees, rocks) };
                let woods = sg_engine::math::value_noise(p.x * 0.12, p.y * 0.12, 0x3d1);
                let trees = trees * (0.6 + 0.8 * smoothstep(0.25, 0.6, woods));
                if r < rocks {
                    self.props.push(Prop { pos, kind: PropKind::Rock, island });
                } else if r < rocks + trees {
                    let kind = if hash01(x, y, 0x91) < pine {
                        PropKind::Pine
                    } else if matches!(biome, Biome::Temperate | Biome::Boreal)
                        || (biome == Biome::Tropical && zone != Zone::Jungle && hash01(x, y, 0x92) < 0.3)
                    {
                        PropKind::Oak
                    } else if biome == Biome::Volcanic && zone == Zone::Woods && hash01(x, y, 0x92) < 0.5 {
                        PropKind::Oak
                    } else {
                        PropKind::Palm
                    };
                    self.props.push(Prop { pos, kind, island });
                } else if r < rocks + trees + under {
                    let kind = match zone {
                        Zone::Marsh => PropKind::Reeds,
                        Zone::Scrub | Zone::Dunes if biome == Biome::Arid && hash01(x, y, 0x93) < 0.45 => PropKind::Cactus,
                        _ => PropKind::Shrub,
                    };
                    self.props.push(Prop { pos, kind, island });
                }
            }
        }
        // Crown hub towns at a person's scale, each in its Crown's colors
        for (k, &hi) in self.hubs.clone().iter().enumerate() {
            let hub = self.islands[hi].center;
            let crown = self.atlas.crowns[k].clone();
            let hb = self.harbors[k].clone();
            let roof_c = CROWNS[crown.spec].color;
            let out = (crown.bay - hub).norm();
            let r = self.islands[hi].radius;
            let d = hb.facing.vec();
            let face_of = |v: Vec2| -> u8 {
                if v.y.abs() >= v.x.abs() {
                    if v.y > 0.0 {
                        0
                    } else {
                        2
                    }
                } else if v.x > 0.0 {
                    1
                } else {
                    3
                }
            };
            // the store at the pier head, door to the water
            self.props.push(Prop {
                pos: hb.store,
                kind: PropKind::Store { w: hb.store_size.0, d: hb.store_size.1, face: face_of(d), roof: roof_c },
                island: Some(hi),
            });
            self.props.push(Prop { pos: hb.pier.0, kind: PropKind::Pier { len: hb.pier.0.dist(hb.pier.1), dir: hb.facing }, island: Some(hi) });
            // the market square behind the waterfront (its stalls and well are laid out with
            // the rest of the town, `cove.rs`): no houses about it, only the Crown store at the
            // pier head
            let square = hub - out * (r * 0.12);
            let pier_dist = |p: Vec2| crate::atlas::polyline_dist(p, &[hb.pier.0 - d * 0.5, hb.pier.1]);
            let mut taken: Vec<(Vec2, f32)> = vec![(hb.store, 1.2), (hb.slip, 2.4), (hb.wright, 0.6), (square, 2.4)];
            // and the street up from the store to the square stays open
            let street = square - hb.door;
            for k in 0..=8 {
                taken.push((hb.door + street * (k as f32 / 8.0), 0.8));
            }
            let lh = crown.bay + out.perp() * (crown.hub_r * 0.55);
            if self.height_at(lh) > 0.02 {
                self.props.push(Prop { pos: lh, kind: PropKind::Lighthouse, island: Some(hi) });
            }
            // grassland and woods over the rest of the island: copses near the waterfront
            // thicken into forest inland, with rocks on the high ground
            for _ in 0..520 {
                let a = rng.range_f(0.0, std::f32::consts::TAU);
                let rr = rng.range_f(0.1, 1.35) * r;
                let p = hub + v2(a.cos() * rr, a.sin() * rr);
                let h = self.height_at(p);
                // clumps: keep a tree only where the woods noise says so
                let wood = sg_engine::math::value_noise(p.x * 0.18, p.y * 0.18, 0x3d + k as u32);
                if h < 0.08 || h > 0.95 || wood < 0.38 || pier_dist(p) < 2.0 || p.dist(hb.door) < 2.6 || p.dist(square) < 2.4 {
                    continue;
                }
                if taken.iter().any(|&(q, rr)| q.dist(p) < rr + 0.3) || self.props.iter().rev().take(40).any(|q| q.pos.dist(p) < 0.55) {
                    continue;
                }
                let roll = rng.range_f(0.0, 1.0);
                let kind = match self.islands[hi].biome {
                    Biome::Boreal => {
                        if roll < 0.8 {
                            PropKind::Pine
                        } else {
                            PropKind::Oak
                        }
                    }
                    Biome::Temperate => {
                        if roll < 0.7 {
                            PropKind::Oak
                        } else {
                            PropKind::Pine
                        }
                    }
                    Biome::Volcanic if h > 0.45 => PropKind::Rock,
                    Biome::Volcanic => {
                        if roll < 0.5 {
                            PropKind::Oak
                        } else {
                            PropKind::Palm
                        }
                    }
                    _ => {
                        if roll < 0.6 {
                            PropKind::Palm
                        } else {
                            PropKind::Oak
                        }
                    }
                };
                self.props.push(Prop { pos: p, kind, island: Some(hi) });
            }
        }
        // lane buoys through Crown waters
        for l in self.atlas.lanes.clone() {
            for w in l.path.windows(2) {
                let (a, b) = (w[0], w[1]);
                let len = a.dist(b);
                let dirv = (b - a).norm();
                let side = dirv.perp();
                let mut d = 2.0;
                while d < len {
                    let p = a + dirv * d;
                    if self.sd_at(p) < 4.0 && self.atlas.crowns.iter().all(|c| p.dist(c.bay) > c.hub_r * 0.6) {
                        self.props.push(Prop { pos: p + side * 2.4, kind: PropKind::Buoy { red: true }, island: None });
                        self.props.push(Prop { pos: p - side * 2.4, kind: PropKind::Buoy { red: false }, island: None });
                    }
                    d += 4.0;
                }
            }
        }
    }

    // ------------------------------------------------------------ queries

    pub fn hub_dock(&self, k: usize) -> (i32, i32) {
        self.islands[self.hubs[k]].dock
    }

    pub fn hub_name(&self, k: usize) -> &str {
        &self.islands[self.hubs[k]].name
    }

    /// The Crown hub nearest a point.
    pub fn nearest_hub(&self, p: Vec2) -> usize {
        (0..self.hubs.len())
            .min_by(|&a, &b| self.islands[self.hubs[a]].center.dist(p).partial_cmp(&self.islands[self.hubs[b]].center.dist(p)).unwrap())
            .unwrap_or(0)
    }

    /// The middle of the world (the Crown core).
    pub fn center(&self) -> Vec2 {
        self.atlas.center
    }

    pub fn h_tile(&self, x: i32, y: i32) -> f32 {
        if in_bounds(x, y) {
            self.h[idx(x, y)]
        } else {
            -0.8
        }
    }

    /// Bilinear height at a world point (tile centers at +0.5).
    pub fn height_at(&self, p: Vec2) -> f32 {
        let fx = p.x - 0.5;
        let fy = p.y - 0.5;
        let x0 = fx.floor() as i32;
        let y0 = fy.floor() as i32;
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;
        let a = self.h_tile(x0, y0);
        let b = self.h_tile(x0 + 1, y0);
        let c = self.h_tile(x0, y0 + 1);
        let d = self.h_tile(x0 + 1, y0 + 1);
        let top = a + (b - a) * tx;
        let bot = c + (d - c) * tx;
        top + (bot - top) * ty
    }

    /// Height of the island mesh as it is drawn: each unit square between integer corners is
    /// two flat triangles split along its (x, y)-(x+1, y+1) diagonal, with `height_at` at the
    /// corners. People, grass and the tile markers stand on this, so they sit exactly on the
    /// ground you see rather than on the smoother bilinear surface just above or below it.
    pub fn mesh_height_at(&self, p: Vec2) -> f32 {
        let (x0, y0) = (p.x.floor(), p.y.floor());
        let (tx, ty) = (p.x - x0, p.y - y0);
        let c = |dx: f32, dy: f32| self.height_at(v2(x0 + dx, y0 + dy));
        let (h0, h2) = (c(0.0, 0.0), c(1.0, 1.0));
        if tx >= ty {
            let h1 = c(1.0, 0.0);
            h0 + (h1 - h0) * tx + (h2 - h1) * ty
        } else {
            let h3 = c(0.0, 1.0);
            h0 + (h3 - h0) * ty + (h2 - h3) * tx
        }
    }

    pub fn sd_at(&self, p: Vec2) -> f32 {
        let x = (p.x as i32).clamp(0, MAP - 1);
        let y = (p.y as i32).clamp(0, MAP - 1);
        self.crown_sd[idx(x, y)]
    }

    pub fn biome_at(&self, p: Vec2) -> u8 {
        let x = (p.x as i32).clamp(0, MAP - 1);
        let y = (p.y as i32).clamp(0, MAP - 1);
        self.biome[idx(x, y)]
    }

    /// The kind of ground at a point: beach, marsh, meadow, woods, heath, peak...
    pub fn zone_at(&self, p: Vec2) -> Zone {
        let x = (p.x as i32).clamp(0, MAP - 1);
        let y = (p.y as i32).clamp(0, MAP - 1);
        Zone::from_u8(self.zone[idx(x, y)])
    }

    /// How well crops grow at a point (0 nothing grows .. 1.0 ordinary .. ~1.4 the best ground):
    /// the zone's soil times the island's climate. Farm plots and fields use this.
    pub fn fertility_at(&self, p: Vec2) -> f32 {
        let z = self.zone_at(p);
        if z == Zone::Sea {
            return 0.0;
        }
        let biome = self.island_at(p).map(|i| self.islands[i].biome).unwrap_or(Biome::Temperate);
        landscape::fertility(z, biome)
    }

    /// Whether a farm plot can go down at a point.
    pub fn farmable_at(&self, p: Vec2) -> bool {
        self.height_at(p) > 0.05 && self.zone_at(p).farmable()
    }

    /// The share of an island's land in each zone (in `Zone as u8` order), for the chart and
    /// for players sizing up an island to claim.
    pub fn zone_mix(&self, ii: usize) -> [f32; 13] {
        let isl = &self.islands[ii];
        let r = (isl.radius * isl.shape.max_reach() + 2.0).ceil() as i32;
        let (cx, cy) = (isl.center.x as i32, isl.center.y as i32);
        let mut n = [0u32; 13];
        let mut total = 0u32;
        for y in (cy - r).max(0)..(cy + r).min(MAP) {
            for x in (cx - r).max(0)..(cx + r).min(MAP) {
                let z = self.zone[idx(x, y)];
                if z != 0 && self.island_at(v2(x as f32 + 0.5, y as f32 + 0.5)) == Some(ii) {
                    n[z as usize] += 1;
                    total += 1;
                }
            }
        }
        let mut out = [0.0; 13];
        for k in 0..13 {
            out[k] = n[k] as f32 / total.max(1) as f32;
        }
        out
    }

    /// Mean fertility of an island's farmable ground (0 if it has none).
    pub fn island_fertility(&self, ii: usize) -> f32 {
        let mix = self.zone_mix(ii);
        let biome = self.islands[ii].biome;
        let (mut sum, mut w) = (0.0, 0.0);
        for (k, &share) in mix.iter().enumerate() {
            let z = Zone::from_u8(k as u8);
            if z.farmable() {
                sum += landscape::fertility(z, biome) * share;
                w += share;
            }
        }
        if w > 0.0 {
            sum / w
        } else {
            0.0
        }
    }

    /// A captain's one-line read of an island's country: its landform, its two biggest kinds of
    /// ground, and how it would farm. E.g. "twin peaks (tropical), mostly jungle and marsh; good farmland".
    pub fn describe_land(&self, ii: usize) -> String {
        let isl = &self.islands[ii];
        let mix = self.zone_mix(ii);
        let mut order: Vec<usize> = (1..13).filter(|&k| mix[k] > 0.04 && Zone::from_u8(k as u8) != Zone::Beach).collect();
        order.sort_by(|&a, &b| mix[b].partial_cmp(&mix[a]).unwrap());
        let ground = match order.as_slice() {
            [] => "bare sand".to_string(),
            [a] => format!("mostly {}", Zone::from_u8(*a as u8).name()),
            [a, b, ..] => format!("mostly {} and {}", Zone::from_u8(*a as u8).name(), Zone::from_u8(*b as u8).name()),
        };
        let f = self.island_fertility(ii);
        let farm = if f >= 1.1 {
            "rich farmland"
        } else if f >= 0.8 {
            "good farmland"
        } else if f >= 0.5 {
            "thin soil for farming"
        } else {
            "poor ground for farming"
        };
        let form = if isl.kind == Tier::Hub { "town and hills" } else { isl.landform.name() };
        format!("{} ({}), {}; {}", form, isl.biome.name(), ground, farm)
    }

    pub fn in_crown(&self, x: i32, y: i32) -> bool {
        in_bounds(x, y) && self.crown_sd[idx(x, y)] < 0.0
    }
    pub fn in_lane(&self, x: i32, y: i32) -> bool {
        in_bounds(x, y) && self.lane[idx(x, y)]
    }

    pub fn passable(&self, x: i32, y: i32, deep: bool) -> bool {
        if !in_bounds(x, y) {
            return false;
        }
        let h = self.h[idx(x, y)];
        if deep {
            h < H_DEEP_HULL
        } else {
            h < H_SMALL_HULL
        }
    }

    /// Whether a hull can float at a world point (smooth, between tile centers).
    pub fn passable_at(&self, p: Vec2, deep: bool) -> bool {
        if p.x < 0.0 || p.y < 0.0 || p.x >= MAP as f32 || p.y >= MAP as f32 {
            return false;
        }
        let h = self.height_at(p);
        if deep {
            h < H_DEEP_HULL
        } else {
            h < H_SMALL_HULL
        }
    }

    pub fn passable_longboat_at(&self, p: Vec2) -> bool {
        p.x >= 0.0 && p.y >= 0.0 && p.x < MAP as f32 && p.y < MAP as f32 && self.height_at(p) < H_LONGBOAT
    }

    /// The current under a world point, if any.
    pub fn current_near(&self, p: Vec2) -> Option<&Current> {
        self.current_at(p.x as i32, p.y as i32)
    }

    pub fn in_lane_at(&self, p: Vec2) -> bool {
        self.in_lane(p.x as i32, p.y as i32)
    }

    pub fn passable_longboat(&self, x: i32, y: i32) -> bool {
        in_bounds(x, y) && self.h[idx(x, y)] < H_LONGBOAT
    }

    pub fn current_at(&self, x: i32, y: i32) -> Option<&Current> {
        if !in_bounds(x, y) {
            return None;
        }
        let c = self.current[idx(x, y)];
        if c == 0 {
            None
        } else {
            Some(&self.currents[c as usize - 1])
        }
    }

    pub fn island_at(&self, p: Vec2) -> Option<usize> {
        let inside = |i: &Island| i.shore_dist(p) < i.radius * 0.35;
        self.islands.iter().position(|i| i.kind != Tier::Rock && inside(i)).or_else(|| self.islands.iter().position(inside))
    }

    /// Nearest island within `range` tiles of its shoreline, roughly.
    pub fn island_near(&self, p: Vec2, range: f32) -> Option<usize> {
        let mut best = None;
        let mut bd = f32::MAX;
        for (k, i) in self.islands.iter().enumerate() {
            if i.kind == Tier::Rock {
                continue;
            }
            if i.center.dist(p) > i.radius * 2.0 + range + 4.0 {
                continue;
            }
            let d = i.shore_dist(p);
            if d < range && d < bd {
                bd = d;
                best = Some(k);
            }
        }
        best
    }
}
