//! The atlas: the whole world's layout, generated from one seed and capped in size.
//!
//! Structure (see docs/WORLD_MAP.md):
//!
//! - **The Crown** sits in the middle: one contiguous zone of safe, shallow water (the
//!   Crown Shoals) holding the four Crown hub islands and nothing else; each hub has its own
//!   silhouette and works its starter goods on its own shores. Its edge is the **Reef Line**.
//!   Two deep-water shipping lanes run from each hub out through the reef, each on its own line.
//! - **The Deep** is everything outside, lawless all the way round. It is divided into named
//!   **regions** (sectors, EVE-style), each with its own character: which goods it yields,
//!   what its islands look like. Regions hold **archipelagos** (clusters, EVE's constellations).
//! - Distance from the Reef Line sets the **band**:
//!   - **Fringe**: Islets close to the Crown. Busy, cheap, contested.
//!   - **Reaches**: the heart of the Deep, where Isles and the Strongholds sit. Alliances
//!     live in the middle of the map, not at its edge.
//!   - **Wilds**: sparse, rough, wild water with rare deposits worth an expedition but
//!     little worth holding. The seasonal Maelstrom belongs here.
//! - **The Storm Wall** caps the world. Nothing beyond it.
//! - Archipelagos open in **waves**: fog lifts outward over the first months, so land keeps
//!   appearing (the Minecraft feel) inside a fixed cap (the EVE shape).
//!
//! Generation is two-level, like a chunked voxel world: the atlas (a few hundred objects) is
//! generated whole from the seed; terrain heights are a pure function of position that can be
//! evaluated per tile, per 64x64 chunk on demand (a server streaming the full-size world), or
//! for the whole map at once (the demo).

use crate::items::Item;
use sg_engine::math::{angle_vec, fbm, smoothstep, v2, value_noise, Vec2};
use sg_engine::Rng;
use std::f32::consts::TAU;

/// Tiles per side of a terrain chunk.
pub const CHUNK: i32 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tier {
    /// A Crown hub: exchange, storage, workbenches, courier.
    Hub,
    /// Crown starter island: starter-grade goods, nothing to claim.
    Starter,
    /// One resource, quick to take, builds up to a Brigantine.
    Islet,
    /// Two resources, room for a full cove, builds up to a Frigate.
    Isle,
    /// Rare resources, alliance-scale, builds anything.
    Stronghold,
    /// Unclaimable rock or sandbank: landmark, hazard, fishing.
    Rock,
}

impl Tier {
    pub fn name(self) -> &'static str {
        match self {
            Tier::Hub => "Crown hub",
            Tier::Starter => "Starter island",
            Tier::Islet => "Islet",
            Tier::Isle => "Isle",
            Tier::Stronghold => "Stronghold",
            Tier::Rock => "Rock",
        }
    }
    pub fn claimable(self) -> bool {
        matches!(self, Tier::Islet | Tier::Isle | Tier::Stronghold)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Crown,
    Fringe,
    Reaches,
    Wilds,
    Wall,
}

impl Band {
    pub fn name(self) -> &'static str {
        match self {
            Band::Crown => "Crown waters",
            Band::Fringe => "the Fringe",
            Band::Reaches => "the Reaches",
            Band::Wilds => "the Wilds",
            Band::Wall => "the Storm Wall",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Temperate,
    Tropical,
    Boreal,
    Volcanic,
    Arid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    Fog,
    Reefs,
    Sandbars,
    Storms,
}

/// The outline of an island. Deep islands are round with a noisy shore; each Crown hub has
/// its own silhouette so the four capitals read differently on the chart and from the deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Round,
    /// Long along the coast and cut by narrow sea inlets (Aldmere).
    Fjords,
    /// Two arms wrapped round a sheltered harbor (Vell).
    Crescent,
    /// Three broad lobes with bays between them (Castavara).
    Clover,
    /// A compact volcanic cone trailing a long lava spit (Cindermark).
    Cone,
}

#[inline]
fn wrap_pi(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI
}

impl Shape {
    /// How far the shore reaches at angle `t` from the island's seaward heading, as a multiple
    /// of its radius (before the shoreline noise).
    pub fn reach(self, t: f32) -> f32 {
        let g = |c: f32, w: f32| {
            let d = wrap_pi(t - c);
            (-(d * d) / (w * w)).exp()
        };
        match self {
            Shape::Round => 1.0,
            Shape::Fjords => {
                let (sn, c) = t.sin_cos();
                let e = 1.0 / ((c / 0.78).powi(2) + (sn / 1.38).powi(2)).sqrt();
                e * (1.0 - 0.34 * (g(1.05, 0.09) + g(2.15, 0.08) + g(-1.3, 0.09) + g(-2.4, 0.08) + g(3.05, 0.1)))
            }
            Shape::Crescent => 1.18 * (1.0 - 0.62 * g(0.0, 0.62)),
            Shape::Clover => 1.0 + 0.26 * (3.0 * t + std::f32::consts::PI).cos(),
            Shape::Cone => 0.92 + 0.66 * g(-1.85, 0.2),
        }
    }
    /// The furthest the shore ever reaches (for spatial bounds).
    pub fn max_reach(self) -> f32 {
        match self {
            Shape::Round => 1.0,
            Shape::Fjords => 1.4,
            Shape::Crescent => 1.2,
            Shape::Clover => 1.28,
            Shape::Cone => 1.6,
        }
    }
}

/// A resource on an island. `rich` scales stock and yield.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deposit {
    pub item: Item,
    pub rich: f32,
}

/// The four Crowns from the GDD.
pub struct CrownSpec {
    pub name: &'static str,
    pub character: &'static str,
    pub starter: &'static [Item],
    pub hazard: Hazard,
    pub biome: Biome,
    pub color: u32,
    pub shape: Shape,
}

pub const CROWNS: [CrownSpec; 4] = [
    CrownSpec {
        name: "Aldmere",
        character: "cold northern kingdom",
        starter: &[Item::Pine],
        hazard: Hazard::Fog,
        biome: Biome::Boreal,
        color: 0x7fa8c8,
        shape: Shape::Fjords,
    },
    CrownSpec {
        name: "Vell",
        character: "merchant republic",
        starter: &[Item::Hemp],
        hazard: Hazard::Sandbars,
        biome: Biome::Temperate,
        color: 0xe3b341,
        shape: Shape::Crescent,
    },
    CrownSpec {
        name: "Castavara",
        character: "rich southern empire",
        starter: &[Item::Cotton, Item::Sugar],
        hazard: Hazard::Reefs,
        biome: Biome::Tropical,
        color: 0xc85a3a,
        shape: Shape::Clover,
    },
    CrownSpec {
        name: "Cindermark",
        character: "volcanic island realm",
        starter: &[Item::Iron],
        hazard: Hazard::Storms,
        biome: Biome::Volcanic,
        color: 0x8a4a8a,
        shape: Shape::Cone,
    },
];

/// What a region of the Deep is like: what it yields and what its islands look like.
pub struct Archetype {
    pub name: &'static str,
    pub biome: Biome,
    /// Common goods and their weights.
    pub common: &'static [(Item, f32)],
    /// The region's rare good (found on Strongholds, rich Isles, and in the Wilds).
    pub rare: Item,
}

pub const ARCHETYPES: [Archetype; 8] = [
    Archetype { name: "Timberlands", biome: Biome::Temperate, common: &[(Item::Hardwood, 3.0), (Item::Hemp, 1.0), (Item::Pine, 1.0)], rare: Item::Ironwood },
    Archetype { name: "Iron Coast", biome: Biome::Boreal, common: &[(Item::Iron, 3.0), (Item::Pine, 1.5), (Item::Hardwood, 0.5)], rare: Item::DeepIron },
    Archetype { name: "Cane Isles", biome: Biome::Tropical, common: &[(Item::Sugar, 3.0), (Item::Cotton, 1.5), (Item::Hardwood, 1.0)], rare: Item::Silk },
    Archetype { name: "Smoking Isles", biome: Biome::Volcanic, common: &[(Item::Sulfur, 3.0), (Item::Iron, 2.0)], rare: Item::DeepIron },
    Archetype { name: "Guano Keys", biome: Biome::Arid, common: &[(Item::Saltpeter, 3.0), (Item::Cotton, 1.0), (Item::Sugar, 0.5)], rare: Item::Silk },
    Archetype { name: "Hemp Moors", biome: Biome::Temperate, common: &[(Item::Hemp, 3.0), (Item::Hardwood, 1.5), (Item::Iron, 0.5)], rare: Item::Ironwood },
    Archetype {
        name: "Mangrove Mire",
        biome: Biome::Tropical,
        common: &[(Item::Hardwood, 2.5), (Item::Sugar, 1.0), (Item::Saltpeter, 0.5)],
        rare: Item::Ironwood,
    },
    Archetype { name: "Black Shoals", biome: Biome::Volcanic, common: &[(Item::Iron, 2.5), (Item::Sulfur, 1.5), (Item::Hemp, 0.5)], rare: Item::DeepIron },
];

const REGION_NAMES: [&str; 24] = [
    "The Gullet",
    "Bonewater",
    "The Cinder Reach",
    "Gallows Sound",
    "The Weeping Isles",
    "Saltmourn",
    "The Blackwater",
    "Corsair's Reach",
    "The Drowned Fields",
    "Widowmere",
    "The Brass Sea",
    "Kraken's Rest",
    "The Long Calm",
    "Thornwater",
    "The Scald",
    "Marooner's Deep",
    "The Silver Run",
    "Grogmoor",
    "The Teeth",
    "Ashfall Sound",
    "The Sargasso",
    "Lanternwater",
    "The Shiver",
    "Rotten Row",
];

const NAME_A: [&str; 40] = [
    "Gallows",
    "Brine",
    "Widow's",
    "Corsair",
    "Bonefish",
    "Lantern",
    "Rumrunner's",
    "Saltmarsh",
    "Hollow",
    "Kingfisher",
    "Dead Man's",
    "Gull",
    "Cutlass",
    "Mermaid's",
    "Kraken",
    "Sable",
    "Copper",
    "Ember",
    "Whisper",
    "Thorn",
    "Tarry",
    "Pelican",
    "Barnacle",
    "Grog",
    "Lookout",
    "Driftwood",
    "Ironside",
    "Siren's",
    "Black",
    "Bleak",
    "Mangrove",
    "Coral",
    "Shark",
    "Parrot",
    "Ghost",
    "Smuggler's",
    "Scuttle",
    "Marooner's",
    "Cinder",
    "Gannet",
];
const NAME_ISLET: [&str; 7] = ["Key", "Cay", "Rock", "Islet", "Shoal", "Teeth", "Spit"];
const NAME_ISLE: [&str; 4] = ["Isle", "Island", "Holm", "Isle"];
const NAME_HOLD: [&str; 4] = ["Hold", "Bastion", "Fastness", "Keep"];
const NAME_ROCK: [&str; 4] = ["Rocks", "Stacks", "Bank", "Reef"];
const NAME_ARCH: [&str; 6] = ["Isles", "Keys", "Cays", "Chain", "Scatter", "Archipelago"];

#[derive(Clone, Debug)]
pub struct CrownDef {
    pub spec: usize,
    /// Direction from the world center (radians, 0 = north, clockwise).
    pub angle: f32,
    pub hub: Vec2,
    pub hub_r: f32,
    /// The deep harbor basin on the hub's seaward side, where ships dock.
    pub bay: Vec2,
}

impl CrownDef {
    pub fn name(&self) -> &'static str {
        CROWNS[self.spec].name
    }
    pub fn spec(&self) -> &'static CrownSpec {
        &CROWNS[self.spec]
    }
}

#[derive(Clone, Debug)]
pub struct Lane {
    pub crown: usize,
    pub path: Vec<Vec2>,
    /// Bounds of the path (min, max), for cheap per-tile rejection.
    pub bounds: (Vec2, Vec2),
}

impl Lane {
    fn new(crown: usize, path: Vec<Vec2>) -> Lane {
        let mut lo = path[0];
        let mut hi = path[0];
        for p in &path {
            lo = v2(lo.x.min(p.x), lo.y.min(p.y));
            hi = v2(hi.x.max(p.x), hi.y.max(p.y));
        }
        Lane { crown, path, bounds: (lo, hi) }
    }
    /// Distance from `p` to the lane's center line, or `None` if it's clearly further than `max`.
    pub fn dist_within(&self, p: Vec2, max: f32) -> Option<f32> {
        let (lo, hi) = self.bounds;
        if p.x < lo.x - max || p.y < lo.y - max || p.x > hi.x + max || p.y > hi.y + max {
            return None;
        }
        let d = polyline_dist(p, &self.path);
        (d < max).then_some(d)
    }
    /// The open end out in the Deep.
    pub fn mouth(&self) -> Vec2 {
        *self.path.last().unwrap()
    }
}

#[derive(Clone, Debug)]
pub struct Region {
    pub name: String,
    pub archetype: usize,
    /// Angular extent [a0, a1) measured clockwise from north; a1 may exceed TAU.
    pub a0: f32,
    pub a1: f32,
    /// The Crown whose waters face this region.
    pub crown: usize,
}

impl Region {
    pub fn arch(&self) -> &'static Archetype {
        &ARCHETYPES[self.archetype]
    }
    pub fn mid(&self) -> f32 {
        (self.a0 + self.a1) * 0.5
    }
    pub fn contains(&self, a: f32) -> bool {
        let a = (a - self.a0).rem_euclid(TAU);
        a < self.a1 - self.a0
    }
}

#[derive(Clone, Debug)]
pub struct Archipelago {
    pub name: String,
    pub region: usize,
    pub center: Vec2,
    pub radius: f32,
    pub band: Band,
    /// Opening wave: 0 at launch, then outward.
    pub wave: u8,
}

#[derive(Clone, Debug)]
pub struct IslandDef {
    pub name: String,
    pub center: Vec2,
    pub radius: f32,
    pub tier: Tier,
    pub biome: Biome,
    pub crown: Option<usize>,
    pub region: Option<usize>,
    pub archipelago: Option<usize>,
    pub deposits: Vec<Deposit>,
    pub wave: u8,
    pub seed: u32,
    pub shape: Shape,
    /// The shape's seaward heading (radians, `atan2(y, x)` convention).
    pub orient: f32,
}

impl IslandDef {
    /// Shore distance from the center in the direction of `p`, before shoreline noise.
    pub fn shore_r(&self, p: Vec2) -> f32 {
        let a = (p.y - self.center.y).atan2(p.x - self.center.x);
        self.radius * self.shape.reach(a - self.orient)
    }
    /// The furthest its land can reach from the center.
    pub fn extent(&self) -> f32 {
        self.radius * self.shape.max_reach()
    }
    /// The shape of its high ground (see `landscape`).
    pub fn landform(&self) -> crate::landscape::Landform {
        crate::landscape::Landform::pick(self.tier, self.biome, self.seed)
    }
}

#[derive(Clone, Debug)]
pub struct CurrentDef {
    pub name: String,
    pub path: Vec<Vec2>,
    pub strength: f32,
}

/// Size and population of a world. `full()` is the GDD's server; `demo()` is the playable slice.
#[derive(Clone, Debug)]
pub struct WorldSpec {
    pub name: &'static str,
    /// The map is `size` x `size` tiles with the world center in the middle.
    pub size: i32,
    /// Mean radius of the Reef Line (edge of Crown waters).
    pub crown_r: f32,
    /// Radius of the Storm Wall (the cap).
    pub wall_r: f32,
    /// Size of a Crown hub island.
    pub hub_r: f32,
    pub regions: usize,
    pub archipelagos: usize,
    pub islets: usize,
    pub isles: usize,
    /// Big landmasses (hundreds of metres across) among the small islands.
    pub landmasses: usize,
    pub strongholds: usize,
    pub rocks: usize,
    /// Island radius scale (tiles).
    pub island_scale: f32,
    /// How far lanes run past the Reef Line into the Deep.
    pub lane_ext: f32,
    /// Half-width of a lane's dredged channel.
    pub lane_w: f32,
    /// Minimum open water between island shores.
    pub gap: f32,
    /// Archipelago radius as a fraction of the Deep's width.
    pub arch_r: (f32, f32),
    pub waves: u8,
    /// Sailing speed used for the timing estimates in docs (tiles/s).
    pub ref_speed: f32,
}

impl WorldSpec {
    /// The live server. ~35 minutes' sail from the Crown to the Storm Wall, ~60 claimable
    /// islands at launch growing to ~180 as the fog lifts.
    pub fn full() -> WorldSpec {
        WorldSpec {
            name: "Saltgrave (server)",
            size: 6560,
            crown_r: 420.0,
            wall_r: 3200.0,
            hub_r: 14.0,
            regions: 16,
            archipelagos: 56,
            islets: 112,
            isles: 28,
            landmasses: 24,
            strongholds: 16,
            rocks: 360,
            island_scale: 1.0,
            lane_ext: 70.0,
            lane_w: 1.9,
            gap: 6.0,
            arch_r: (0.012, 0.02),
            waves: 4,
            ref_speed: 1.5,
        }
    }

    /// The playable slice: the same structure at a size you can cross in one sitting, with
    /// most of the Deep open water between archipelagos (~5 minutes from the Reef Line to the
    /// Storm Wall at a fair breeze).
    pub fn demo() -> WorldSpec {
        WorldSpec {
            name: "Saltgrave (demo)",
            size: 1024,
            crown_r: 112.0,
            wall_r: 488.0,
            hub_r: 24.0,
            regions: 10,
            archipelagos: 30,
            islets: 84,
            isles: 20,
            landmasses: 10,
            strongholds: 10,
            rocks: 90,
            island_scale: 1.15,
            lane_ext: 30.0,
            lane_w: 2.8,
            gap: 4.0,
            arch_r: (0.035, 0.055),
            waves: 4,
            ref_speed: 1.5,
        }
    }

    pub fn span(&self) -> f32 {
        self.wall_r - self.crown_r
    }
}

pub struct Atlas {
    pub spec: WorldSpec,
    pub seed: u64,
    pub center: Vec2,
    /// Reef Line radius sampled at REEF_N even angles.
    reef: Vec<f32>,
    pub crowns: Vec<CrownDef>,
    pub lanes: Vec<Lane>,
    pub regions: Vec<Region>,
    pub archipelagos: Vec<Archipelago>,
    pub islands: Vec<IslandDef>,
    pub currents: Vec<CurrentDef>,
    /// Spatial index: island indices per GRID-sized cell.
    grid: Vec<Vec<u16>>,
    grid_n: i32,
    noise: u32,
    /// Distance (u) where each later wave begins.
    wave_cuts: Vec<f32>,
}

const REEF_N: usize = 256;
const GRID: i32 = 32;

/// Angle of a vector, 0 = north, clockwise, in [0, TAU).
#[inline]
pub fn heading(v: Vec2) -> f32 {
    v.x.atan2(-v.y).rem_euclid(TAU)
}

fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.len_sq().max(1e-9)).clamp(0.0, 1.0);
    (a + ab * t).dist(p)
}

pub fn polyline_dist(p: Vec2, pts: &[Vec2]) -> f32 {
    pts.windows(2).map(|w| seg_dist(p, w[0], w[1])).fold(f32::MAX, f32::min)
}

impl Atlas {
    pub fn generate(spec: WorldSpec, seed: u64) -> Atlas {
        let mut rng = Rng::new(seed ^ 0xa71a5);
        let noise = (seed as u32) ^ 0x5eed_a71a;
        let half = spec.size as f32 * 0.5;
        let center = v2(half, half);
        let mut a = Atlas {
            spec,
            seed,
            center,
            reef: Vec::new(),
            crowns: Vec::new(),
            lanes: Vec::new(),
            regions: Vec::new(),
            archipelagos: Vec::new(),
            islands: Vec::new(),
            currents: Vec::new(),
            grid: Vec::new(),
            grid_n: 0,
            noise,
            wave_cuts: Vec::new(),
        };
        a.reef_line();
        let rot = rng.range_f(0.0, TAU);
        a.place_crowns(rot, &mut rng);
        a.place_regions(rot, &mut rng);
        a.place_archipelagos(&mut rng);
        a.assign_waves(&mut rng);
        a.place_landmasses(&mut rng);
        a.place_deep_islands(&mut rng);
        a.open_strongholds_at_launch();
        a.place_currents(rot);
        a.build_grid();
        a
    }

    // ------------------------------------------------------------------ layout

    fn reef_line(&mut self) {
        let r = self.spec.crown_r;
        self.reef = (0..REEF_N)
            .map(|k| {
                let ang = k as f32 / REEF_N as f32 * TAU;
                let (s, c) = ang.sin_cos();
                let n = value_noise(c * 2.2 + 7.0, s * 2.2 + 7.0, self.noise ^ 0x51) - 0.5;
                let n2 = value_noise(c * 6.0 + 3.0, s * 6.0 + 3.0, self.noise ^ 0x52) - 0.5;
                r * (1.0 + n * 0.22 + n2 * 0.07)
            })
            .collect();
    }

    /// Radius of the Reef Line in direction `a` (radians, 0 = north, clockwise).
    pub fn reef_r(&self, a: f32) -> f32 {
        let f = a.rem_euclid(TAU) / TAU * REEF_N as f32;
        let i = f as usize % REEF_N;
        let t = f - f.floor();
        self.reef[i] + (self.reef[(i + 1) % REEF_N] - self.reef[i]) * t
    }

    fn place_crowns(&mut self, rot: f32, rng: &mut Rng) {
        let cr = self.spec.crown_r;
        for k in 0..4 {
            let angle = (rot + k as f32 * TAU / 4.0).rem_euclid(TAU);
            let dir = angle_vec(angle);
            let hub_r = self.spec.hub_r;
            let hub = self.center + dir * (cr * 0.5);
            let bay = hub + dir * (hub_r * 0.66);
            self.crowns.push(CrownDef { spec: k, angle, hub, hub_r, bay });
            // Crown waters hold only the four hub islands; a hub's own shores carry its
            // starter goods for crews to work outside the town.
            self.islands.push(IslandDef {
                name: CROWNS[k].name.into(),
                center: hub,
                radius: hub_r,
                tier: Tier::Hub,
                biome: CROWNS[k].biome,
                crown: Some(k),
                region: None,
                archipelago: None,
                deposits: CROWNS[k].starter.iter().map(|&item| Deposit { item, rich: 0.8 }).collect(),
                wave: 0,
                seed: self.noise ^ (0x1000 + k as u32),
                shape: CROWNS[k].shape,
                orient: dir.y.atan2(dir.x),
            });
        }
        // Two dredged lanes per hub out through the reef. Each takes its own line: a skew shared
        // by the hub's pair, then bends of its own, and a mouth at its own distance out.
        for k in 0..4 {
            let c = self.crowns[k].clone();
            let skew = rng.range_f(-0.1, 0.1);
            for side in [-1.0f32, 1.0] {
                let s1 = side * rng.range_f(0.05, 0.16) + skew;
                let s2 = side * rng.range_f(0.13, 0.3) + skew;
                let s3 = s2 + side * rng.range_f(-0.04, 0.1) + rng.range_f(-0.05, 0.05);
                let s4 = s3 + rng.range_f(-0.08, 0.08);
                let ext = self.spec.lane_ext * rng.range_f(0.7, 1.5);
                let at = |a: f32, r: f32| self.center + angle_vec(c.angle + a) * r;
                let pts = vec![
                    c.bay,
                    at(s1, cr * rng.range_f(0.66, 0.76)),
                    at((s1 + s2) * 0.5 + rng.range_f(-0.03, 0.03), cr * rng.range_f(0.84, 0.92)),
                    at(s2, self.reef_r(c.angle + s2)),
                    at(s3, self.reef_r(c.angle + s3) + ext * 0.55),
                    at(s4, self.reef_r(c.angle + s4) + ext),
                ];
                self.lanes.push(Lane::new(k, chaikin(&pts, 2)));
            }
        }
    }

    fn place_regions(&mut self, rot: f32, rng: &mut Rng) {
        let n = self.spec.regions;
        // boundaries fall between Crowns so each region faces one Crown
        let base = rot + TAU / 8.0;
        let mut order: Vec<usize> = (0..ARCHETYPES.len()).collect();
        // shuffle archetypes deterministically
        for i in (1..order.len()).rev() {
            let j = rng.range_i(0, i as i32) as usize;
            order.swap(i, j);
        }
        let mut names: Vec<&str> = REGION_NAMES.to_vec();
        let step = TAU / n as f32;
        let mut cuts: Vec<f32> = (0..n).map(|k| base + k as f32 * step + rng.range_f(-0.18, 0.18) * step).collect();
        cuts.push(cuts[0] + TAU);
        for k in 0..n {
            let (a0, a1) = (cuts[k], cuts[k + 1]);
            let mid = (a0 + a1) * 0.5;
            let crown = (0..4).min_by(|&x, &y| ang_dist(self.crowns[x].angle, mid).partial_cmp(&ang_dist(self.crowns[y].angle, mid)).unwrap()).unwrap();
            let ni = rng.range_i(0, names.len() as i32 - 1) as usize;
            self.regions.push(Region {
                name: names.remove(ni).into(),
                archetype: order[k % order.len()],
                a0: a0.rem_euclid(TAU),
                a1: a0.rem_euclid(TAU) + (a1 - a0),
                crown,
            });
        }
    }

    /// Fraction of the way from the Reef Line to the Storm Wall.
    pub fn u_at(&self, p: Vec2) -> f32 {
        let d = p - self.center;
        let r = d.len();
        let rr = self.reef_r(heading(d));
        (r - rr) / (self.spec.wall_r - rr)
    }

    pub fn band_of_u(u: f32) -> Band {
        if u < 0.0 {
            Band::Crown
        } else if u < 0.2 {
            Band::Fringe
        } else if u < 0.72 {
            Band::Reaches
        } else if u < 0.97 {
            Band::Wilds
        } else {
            Band::Wall
        }
    }

    pub fn band_at(&self, p: Vec2) -> Band {
        Atlas::band_of_u(self.u_at(p))
    }

    pub fn region_at(&self, p: Vec2) -> Option<usize> {
        if self.u_at(p) < 0.0 {
            return None;
        }
        let a = heading(p - self.center);
        self.regions.iter().position(|r| r.contains(a))
    }

    fn point_at(&self, a: f32, u: f32) -> Vec2 {
        let rr = self.reef_r(a);
        self.center + angle_vec(a) * (rr + u * (self.spec.wall_r - rr))
    }

    /// Opening wave for a lone island, from the same distance cuts the archipelagos got.
    fn wave_for(&self, u: f32, rng: &mut Rng) -> u8 {
        let u = u + rng.range_f(-0.03, 0.03);
        self.wave_cuts.iter().filter(|&&c| u >= c).count() as u8
    }

    /// Waves by distance rank: the innermost ~30% of archipelagos open at launch, then outward.
    fn assign_waves(&mut self, rng: &mut Rng) {
        let w = self.spec.waves.max(1) as usize;
        let mut keyed: Vec<(f32, usize)> =
            (0..self.archipelagos.len()).map(|i| (self.u_at(self.archipelagos[i].center) + rng.range_f(-0.04, 0.04), i)).collect();
        keyed.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let shares = [0.28, 0.26, 0.24, 0.22];
        let n = keyed.len();
        let mut cut = 0.0;
        self.wave_cuts.clear();
        for (rank, &(u, i)) in keyed.iter().enumerate() {
            let f = (rank as f32 + 0.5) / n as f32;
            let mut acc = 0.0;
            let mut wave = w - 1;
            for (k, sh) in shares.iter().enumerate().take(w) {
                acc += sh;
                if f < acc || k == w - 1 {
                    wave = k;
                    break;
                }
            }
            self.archipelagos[i].wave = wave as u8;
            if self.wave_cuts.len() < wave {
                self.wave_cuts.push((cut + u) * 0.5);
            }
            cut = u;
        }
        while self.wave_cuts.len() < w - 1 {
            self.wave_cuts.push(1.0);
        }
    }

    /// About a third of the Strongholds open at launch, so alliances have something to fight
    /// over from day one; the rest wait for the fog to lift.
    fn open_strongholds_at_launch(&mut self) {
        let mut holds: Vec<(f32, usize)> =
            self.islands.iter().enumerate().filter(|(_, i)| i.tier == Tier::Stronghold).map(|(k, i)| (self.u_at(i.center), k)).collect();
        holds.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let n = (holds.len() as f32 * 0.375).round() as usize;
        for &(_, k) in holds.iter().take(n) {
            if let Some(ai) = self.islands[k].archipelago {
                self.archipelagos[ai].wave = 0;
                for isl in self.islands.iter_mut() {
                    if isl.archipelago == Some(ai) {
                        isl.wave = 0;
                    }
                }
            }
        }
    }

    fn place_archipelagos(&mut self, rng: &mut Rng) {
        let n = self.spec.archipelagos;
        let span = self.spec.span();
        let min_d = span * if n > 20 { 0.13 } else { 0.24 };
        let mut tries = 0;
        let mut k = 0;
        while self.archipelagos.len() < n && tries < 20000 {
            tries += 1;
            let region = k % self.regions.len();
            let reg = &self.regions[region];
            // most clusters in the Reaches; some in the Fringe; a few out in the Wilds
            let roll = rng.f32();
            let u = if roll < 0.18 {
                rng.range_f(0.1, 0.19)
            } else if roll < 0.86 {
                rng.range_f(0.24, 0.68)
            } else {
                rng.range_f(0.76, 0.9)
            };
            let w = reg.a1 - reg.a0;
            let a = reg.a0 + rng.range_f(0.12, 0.88) * w;
            let p = self.point_at(a, u);
            if self.archipelagos.iter().any(|q| q.center.dist(p) < min_d) || self.lanes.iter().any(|l| l.mouth().dist(p) < min_d * 0.6) {
                continue;
            }
            let wave = self.wave_for(u, rng);
            let name =
                format!("{} {}", NAME_A[rng.range_i(0, NAME_A.len() as i32 - 1) as usize], NAME_ARCH[rng.range_i(0, NAME_ARCH.len() as i32 - 1) as usize]);
            let (r0, r1) = self.spec.arch_r;
            self.archipelagos.push(Archipelago { name, region, center: p, radius: span * rng.range_f(r0, r1), band: Atlas::band_of_u(u), wave });
            k += 1;
        }
    }

    /// No island within `gap` of a circle at `p`, radius `r`.
    fn clear(&self, p: Vec2, r: f32, gap: f32) -> bool {
        self.islands.iter().all(|i| i.center.dist(p) > i.extent() * 1.3 + r * 1.3 + gap)
    }

    fn near_lane(&self, p: Vec2, d: f32) -> bool {
        self.lanes.iter().any(|l| l.dist_within(p, d).is_some())
    }

    fn unique_name(&self, rng: &mut Rng, tier: Tier) -> String {
        let pool: &[&str] = match tier {
            Tier::Islet => &NAME_ISLET,
            Tier::Isle => &NAME_ISLE,
            Tier::Stronghold => &NAME_HOLD,
            _ => &NAME_ROCK,
        };
        for _ in 0..200 {
            let n = format!("{} {}", NAME_A[rng.range_i(0, NAME_A.len() as i32 - 1) as usize], pool[rng.range_i(0, pool.len() as i32 - 1) as usize]);
            if !self.islands.iter().any(|i| i.name == n) {
                return n;
            }
        }
        format!("Nameless {} {}", tier.name(), self.islands.len())
    }

    fn deposits(&self, tier: Tier, region: usize, u: f32, rng: &mut Rng) -> Vec<Deposit> {
        let arch = self.regions[region].arch();
        let pick = |rng: &mut Rng, avoid: &[Item]| -> Item {
            let opts: Vec<&(Item, f32)> = arch.common.iter().filter(|(i, _)| !avoid.contains(i)).collect();
            let total: f32 = opts.iter().map(|o| o.1).sum();
            let mut r = rng.f32() * total;
            for o in &opts {
                r -= o.1;
                if r <= 0.0 {
                    return o.0;
                }
            }
            opts.last().map(|o| o.0).unwrap_or(arch.common[0].0)
        };
        // richer toward the middle of the Reaches, thinner at the Fringe and in the Wilds
        let heart = 1.0 - ((u - 0.48) / 0.5).abs().min(1.0);
        let rich = |rng: &mut Rng, lo: f32, hi: f32| (rng.range_f(lo, hi) * (0.75 + 0.5 * heart) * 100.0).round() / 100.0;
        match tier {
            Tier::Islet => {
                if u > 0.72 && rng.chance(0.45) {
                    // the Wilds: something rare, not much of it
                    vec![Deposit { item: arch.rare, rich: rich(rng, 0.35, 0.55) }]
                } else {
                    vec![Deposit { item: pick(rng, &[]), rich: rich(rng, 0.6, 1.0) }]
                }
            }
            Tier::Isle => {
                let a = pick(rng, &[]);
                let b = pick(rng, &[a]);
                let mut v = vec![Deposit { item: a, rich: rich(rng, 0.8, 1.2) }, Deposit { item: b, rich: rich(rng, 0.6, 1.0) }];
                if heart > 0.6 && rng.chance(0.3) {
                    v.push(Deposit { item: arch.rare, rich: rich(rng, 0.3, 0.5) });
                }
                v
            }
            Tier::Stronghold => {
                let a = pick(rng, &[]);
                let b = pick(rng, &[a]);
                vec![
                    Deposit { item: arch.rare, rich: rich(rng, 1.0, 1.4) },
                    Deposit { item: a, rich: rich(rng, 1.0, 1.5) },
                    Deposit { item: b, rich: rich(rng, 0.8, 1.2) },
                ]
            }
            Tier::Rock => {
                if rng.chance(0.3) {
                    vec![Deposit { item: Item::Fish, rich: 1.0 }]
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Big landmasses: a few large irregular islands of forest and meadow out in the Reaches
    /// and the Wilds, worth landing on and exploring.
    fn place_landmasses(&mut self, rng: &mut Rng) {
        let shapes = [Shape::Fjords, Shape::Crescent, Shape::Clover, Shape::Round, Shape::Cone];
        let mut placed = 0;
        let mut tries = 0;
        while placed < self.spec.landmasses && tries < 20000 {
            tries += 1;
            let rad = rng.range_f(16.0, 28.0);
            let p = self.point_at(rng.range_f(0.0, TAU), rng.range_f(0.2, 0.85));
            let u = self.u_at(p);
            if !self.clear(p, rad * 1.6, self.spec.gap * 2.0) || self.near_lane(p, rad * 1.8 + self.spec.lane_w + 6.0) {
                continue;
            }
            let Some(region) = self.regions.iter().position(|r| r.contains(heading(p - self.center))) else { continue };
            let mut deposits = self.deposits(Tier::Isle, region, u, rng);
            if let Some(extra) = self.deposits(Tier::Islet, region, u, rng).pop() {
                if !deposits.iter().any(|d| d.item == extra.item) {
                    deposits.push(extra);
                }
            }
            let name = self.unique_name(rng, Tier::Isle);
            let biome = self.regions[region].arch().biome;
            let wave = self.wave_for(u, rng);
            self.islands.push(IslandDef {
                name,
                center: p,
                radius: rad,
                tier: Tier::Isle,
                biome,
                crown: None,
                region: Some(region),
                archipelago: None,
                deposits,
                wave,
                seed: self.noise ^ (0x5000 + self.islands.len() as u32),
                shape: shapes[rng.range_i(0, shapes.len() as i32 - 1) as usize],
                orient: rng.range_f(0.0, TAU),
            });
            placed += 1;
        }
    }

    fn place_deep_islands(&mut self, rng: &mut Rng) {
        let sc = self.spec.island_scale;
        // (tier, count, radius range, which bands)
        let plan: [(Tier, usize, (f32, f32), (f32, f32)); 4] = [
            (Tier::Stronghold, self.spec.strongholds, (8.5, 10.5), (0.3, 0.68)),
            (Tier::Isle, self.spec.isles, (5.5, 7.0), (0.14, 0.7)),
            (Tier::Islet, self.spec.islets, (3.4, 4.8), (0.06, 0.92)),
            (Tier::Rock, self.spec.rocks, (1.2, 2.2), (0.04, 0.95)),
        ];
        let mut region_rr = 0usize;
        for (tier, count, (r0, r1), (u0, u1)) in plan {
            let mut placed = 0;
            let mut tries = 0;
            while placed < count && tries < 60000 {
                tries += 1;
                let rad = rng.range_f(r0, r1) * sc;
                // Strongholds anchor Reaches archipelagos, spread across regions; others mostly
                // join a cluster, sometimes stand alone.
                let (p, arch) = if tier == Tier::Rock || (tier == Tier::Islet && rng.chance(0.35)) {
                    let a = rng.range_f(0.0, TAU);
                    (self.point_at(a, rng.range_f(u0, u1)), None)
                } else {
                    let cands: Vec<usize> = (0..self.archipelagos.len())
                        .filter(|&i| {
                            let u = self.u_at(self.archipelagos[i].center);
                            u >= u0 && u <= u1 && (tier != Tier::Stronghold || self.archipelagos[i].region == region_rr % self.regions.len() || tries > 4000)
                        })
                        .filter(|&i| tier != Tier::Stronghold || !self.islands.iter().any(|s| s.tier == Tier::Stronghold && s.archipelago == Some(i)))
                        .collect();
                    if cands.is_empty() {
                        if tier == Tier::Stronghold {
                            region_rr += 1;
                        }
                        continue;
                    }
                    let ai = cands[rng.range_i(0, cands.len() as i32 - 1) as usize];
                    let ar = &self.archipelagos[ai];
                    let off = angle_vec(rng.range_f(0.0, TAU)) * (rng.f32().sqrt() * ar.radius);
                    (ar.center + off, Some(ai))
                };
                let u = self.u_at(p);
                if !(0.03..=0.95).contains(&u) {
                    continue;
                }
                let gap = if tier == Tier::Rock { self.spec.gap * 0.5 } else { self.spec.gap };
                if !self.clear(p, rad, gap) || self.near_lane(p, rad * 1.4 + self.spec.lane_w + 4.0) {
                    continue;
                }
                let Some(region) = self.regions.iter().position(|r| r.contains(heading(p - self.center))) else { continue };
                let wave = match arch {
                    Some(ai) => self.archipelagos[ai].wave,
                    None => self.wave_for(u, rng),
                };
                let deposits = self.deposits(tier, region, u, rng);
                let name = self.unique_name(rng, tier);
                let biome = self.regions[region].arch().biome;
                self.islands.push(IslandDef {
                    name,
                    center: p,
                    radius: rad,
                    tier,
                    biome,
                    crown: None,
                    region: Some(region),
                    archipelago: arch,
                    deposits,
                    wave,
                    seed: self.noise ^ (0x3000 + self.islands.len() as u32),
                    shape: Shape::Round,
                    orient: 0.0,
                });
                placed += 1;
                if tier == Tier::Stronghold {
                    region_rr += 1;
                }
            }
        }
    }

    fn place_currents(&mut self, rot: f32) {
        // The Wheel: a great clockwise ring through the Reaches, broken into arcs. Sailing
        // round the world is quick, so the middle of the map feels connected, not edged.
        let rings = [("The Wheel", 0.46, 1.0, 0.6), ("The Undertow", 0.8, -1.0, 0.5)];
        for (name, u, dir, strength) in rings {
            let arcs = 6;
            for k in 0..arcs {
                let a0 = rot + 0.3 + k as f32 * TAU / arcs as f32;
                let len = TAU / arcs as f32 * 0.78;
                let steps = 10;
                let mut path: Vec<Vec2> = (0..=steps).map(|s| self.point_at(a0 + len * s as f32 / steps as f32, u)).collect();
                if dir < 0.0 {
                    path.reverse();
                }
                self.currents.push(CurrentDef { name: format!("{} ({})", name, k + 1), path, strength });
            }
        }
        // Spokes: streams between the Crowns, alternately outbound and inbound.
        for k in 0..4 {
            let a = rot + TAU / 8.0 + k as f32 * TAU / 4.0;
            let out = k % 2 == 0;
            let mut path: Vec<Vec2> = (0..=6).map(|s| self.point_at(a + 0.05 * (s as f32 * 0.9).sin(), 0.06 + 0.36 * s as f32 / 6.0)).collect();
            if !out {
                path.reverse();
            }
            let name = if out { "outbound spoke" } else { "inbound spoke" };
            self.currents.push(CurrentDef {
                name: format!("{} {}", REGION_NAMES[(k * 5) % REGION_NAMES.len()].trim_start_matches("The "), name),
                path,
                strength: 0.55,
            });
        }
    }

    fn build_grid(&mut self) {
        let n = (self.spec.size + GRID - 1) / GRID;
        self.grid_n = n;
        self.grid = vec![Vec::new(); (n * n) as usize];
        for (k, isl) in self.islands.iter().enumerate() {
            let reach = isl.extent() * 1.35 + 2.0;
            let (x0, x1) = (((isl.center.x - reach) as i32 / GRID).max(0), ((isl.center.x + reach) as i32 / GRID).min(n - 1));
            let (y0, y1) = (((isl.center.y - reach) as i32 / GRID).max(0), ((isl.center.y + reach) as i32 / GRID).min(n - 1));
            for gy in y0..=y1 {
                for gx in x0..=x1 {
                    self.grid[(gy * n + gx) as usize].push(k as u16);
                }
            }
        }
    }

    // ------------------------------------------------------------------ queries

    /// Signed distance to the Reef Line, negative inside Crown waters.
    pub fn crown_sd(&self, p: Vec2) -> f32 {
        let d = p - self.center;
        d.len() - self.reef_r(heading(d))
    }

    /// Which Crown's quarter of the Shoals a point is in.
    pub fn crown_quarter(&self, p: Vec2) -> usize {
        let a = heading(p - self.center);
        (0..4).min_by(|&x, &y| ang_dist(self.crowns[x].angle, a).partial_cmp(&ang_dist(self.crowns[y].angle, a)).unwrap()).unwrap()
    }

    /// Islands whose land might cover this point.
    pub fn islands_near(&self, p: Vec2) -> &[u16] {
        let (gx, gy) = (p.x as i32 / GRID, p.y as i32 / GRID);
        if gx < 0 || gy < 0 || gx >= self.grid_n || gy >= self.grid_n {
            return &[];
        }
        &self.grid[(gy * self.grid_n + gx) as usize]
    }

    /// Terrain height at a point: the pure function every chunk is generated from.
    /// Land is > 0; ships need deeper than the hull limits in `terrain`.
    pub fn height(&self, p: Vec2) -> f32 {
        let s = self.noise;
        let d = p - self.center;
        let r = d.len();
        let a = heading(d);
        let sd = r - self.reef_r(a);
        let deep = -0.72 + (fbm(p.x * 0.05, p.y * 0.05, 4, s ^ 0x77) - 0.5) * 0.36;
        let mut shallow = -0.24 + (fbm(p.x * 0.09, p.y * 0.09, 3, s ^ 0x99) - 0.5) * 0.12;
        // the Reef Line: each Crown's hazard shapes its stretch of it
        if sd > -10.0 && sd < -1.0 {
            let q = self.crown_quarter(p);
            let (freq, thr) = match CROWNS[self.crowns[q].spec].hazard {
                Hazard::Sandbars => (0.18, 0.66),
                Hazard::Reefs => (0.32, 0.6),
                Hazard::Fog => (0.14, 0.72),
                Hazard::Storms => (0.22, 0.69),
            };
            let ridge = fbm(p.x * freq, p.y * freq, 3, s ^ 0x5a5);
            if ridge > thr {
                shallow = shallow.max(-0.02 - (thr + 0.08 - ridge).max(0.0));
            }
        }
        let k = smoothstep(-2.5, 3.0, sd);
        let mut h = shallow + (deep - shallow) * k;
        // the open Wilds run deeper
        let u = sd / (self.spec.wall_r - (r - sd));
        h -= 0.12 * smoothstep(0.7, 0.9, u);
        // islands
        for &k in self.islands_near(p) {
            let isl = &self.islands[k as usize];
            let dd = p.dist(isl.center);
            if dd > isl.extent() * 1.35 + 1.5 {
                continue;
            }
            let ang = (p.y - isl.center.y).atan2(p.x - isl.center.x);
            let noise = value_noise(ang.cos() * 2.0 + 5.0, ang.sin() * 2.0 + 5.0, isl.seed);
            let wob = if isl.shape == Shape::Round { 0.78 + 0.44 * noise } else { isl.shape.reach(ang - isl.orient) * (0.9 + 0.2 * noise) };
            let pr = 1.0 - dd / (isl.radius * wob);
            if pr > -0.25 {
                let tall = isl.biome.hill_height(isl.tier);
                // the island's landform shapes its hills: ridges, mesas, calderas, twin peaks
                let (sn, cs) = isl.orient.sin_cos();
                let rel = (p - isl.center) * (1.0 / isl.radius.max(0.5));
                let local = v2(rel.x * cs + rel.y * sn, -rel.x * sn + rel.y * cs);
                let mut hi = isl.landform().height(pr, local, tall, isl.seed) + (fbm(p.x * 0.3, p.y * 0.3, 2, isl.seed ^ 0xab) - 0.5) * 0.2;
                if isl.tier == Tier::Hub {
                    // a hub is a town: a short bank up from the water to a level quay, then
                    // streets rising gently inland, and hills (or a volcano) at the heart
                    let bank = -0.34 + pr * 3.0;
                    let rise = 0.07 + 0.3 * smoothstep(0.3, 1.0, pr) + (fbm(p.x * 0.2, p.y * 0.2, 2, isl.seed ^ 0xab) - 0.5) * 0.04;
                    let peak = match isl.shape {
                        Shape::Cone => 1.3 * smoothstep(0.7, 1.0, pr),
                        Shape::Fjords => 0.5 * smoothstep(0.75, 1.0, pr),
                        _ => 0.2 * smoothstep(0.8, 1.0, pr),
                    };
                    hi = bank.min(rise + peak);
                }
                h = h.max(hi);
            }
        }
        // lanes: dredged channels from each hub out through the reef
        for l in &self.lanes {
            if let Some(dl) = l.dist_within(p, self.spec.lane_w + 1.6) {
                h = h.min(if dl < self.spec.lane_w { -0.58 } else { -0.4 });
            }
        }
        // harbor basins
        for c in &self.crowns {
            let db = p.dist(c.bay);
            let br = c.hub_r * 0.42;
            if db < br {
                h = h.min(-0.6);
            } else if db < br + 1.0 {
                h = h.min(-0.15);
            } else if db < br + 8.0 && h > 0.06 {
                // a level stone quay round the harbor, easing up into the streets
                let k = smoothstep(br + 2.0, br + 8.0, db);
                h = h.min(0.06 + (h - 0.06) * k);
            }
        }
        // the Storm Wall: a ring of breakers, then nothing
        let dw = r - self.spec.wall_r;
        if dw > -2.5 {
            let br = fbm(p.x * 0.4, p.y * 0.4, 2, s ^ 0x3a11);
            // mostly surf over shoals too shallow for any hull, with the odd black rock
            h = h.max(-0.13 + br * 0.22 - smoothstep(3.0, 6.0, dw) * 0.9);
        }
        h
    }

    /// Fill one chunk of heights (row-major `CHUNK` x `CHUNK`). This is how a server would
    /// stream the full-size world: only chunks near ships are ever generated.
    pub fn fill_chunk(&self, cx: i32, cy: i32, out: &mut [f32]) {
        for y in 0..CHUNK {
            for x in 0..CHUNK {
                let p = v2((cx * CHUNK + x) as f32 + 0.5, (cy * CHUNK + y) as f32 + 0.5);
                out[(y * CHUNK + x) as usize] = self.height(p);
            }
        }
    }

    // ------------------------------------------------------------------ summary

    /// Claimable islands open by wave `w` (inclusive), by tier: (islets, isles, strongholds).
    pub fn claimable_by_wave(&self, w: u8) -> (usize, usize, usize) {
        let c = |t: Tier| self.islands.iter().filter(|i| i.tier == t && i.wave <= w).count();
        (c(Tier::Islet), c(Tier::Isle), c(Tier::Stronghold))
    }

    /// Minutes of sailing for a distance in tiles, at the spec's reference speed.
    pub fn sail_minutes(&self, tiles: f32) -> f32 {
        tiles / self.spec.ref_speed / 60.0
    }
}

/// Corner-cutting smoothing: each pass replaces every corner with two points a quarter of the
/// way along its edges, so a lane bends instead of kinking. Ends stay put.
fn chaikin(pts: &[Vec2], passes: usize) -> Vec<Vec2> {
    let mut cur = pts.to_vec();
    for _ in 0..passes {
        let mut next = vec![cur[0]];
        for w in cur.windows(2) {
            next.push(w[0] + (w[1] - w[0]) * 0.25);
            next.push(w[0] + (w[1] - w[0]) * 0.75);
        }
        next.push(*cur.last().unwrap());
        cur = next;
    }
    cur
}

fn ang_dist(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}
