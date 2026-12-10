//! The lie of the land on each island: its **landform** (the overall shape of its hills) and the
//! **zones** across it (beach, marsh, meadow, woods, heath, ash fields, snowy peaks...).
//!
//! Everything here is a pure function of the island's seed, its biome and a point's height, so
//! a server can compute it chunk by chunk like the heights themselves. The zones are what loop
//! the land into the other systems: how fertile a farm plot is, what the woods drop, where
//! animals graze, and how the ground looks from the deck.

use crate::atlas::{Biome, Tier};
use sg_engine::math::{fbm, hash01, smoothstep, v2, Vec2};

/// The overall shape of an island's high ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landform {
    /// Gentle hills rising to a rounded middle: the classic island.
    Rolling,
    /// One long spine running the length of the island, steep either side.
    Ridge,
    /// Cliffs straight up from a thin beach to a broad flat tableland.
    Mesa,
    /// A volcano that blew its top: a high ring of rim round a sunken crater floor.
    Caldera,
    /// Two peaks with a saddle between them.
    TwinPeaks,
    /// Low, flat and wet: wide beaches, marshes and lagoons, nowhere high.
    Lowland,
}

pub const LANDFORMS: [Landform; 6] = [Landform::Rolling, Landform::Ridge, Landform::Mesa, Landform::Caldera, Landform::TwinPeaks, Landform::Lowland];

impl Landform {
    pub fn name(self) -> &'static str {
        match self {
            Landform::Rolling => "rolling hills",
            Landform::Ridge => "a long ridge",
            Landform::Mesa => "a cliff-walled mesa",
            Landform::Caldera => "a caldera",
            Landform::TwinPeaks => "twin peaks",
            Landform::Lowland => "low-lying flats",
        }
    }

    /// The landform an island of this tier and biome gets, picked from its seed. Hubs keep their
    /// hand-shaped town profile and Rocks stay rocks, so both are `Rolling` here.
    pub fn pick(tier: Tier, biome: Biome, seed: u32) -> Landform {
        use Landform::*;
        if matches!(tier, Tier::Hub | Tier::Rock | Tier::Starter) {
            return Rolling;
        }
        let table = biome.def().landforms;
        let roll = hash01(seed as i32, 0x1a4d, 0x1f0a);
        let mut acc = 0.0;
        let mut pick = table[table.len() - 1].0;
        for &(l, w) in table {
            acc += w;
            if roll < acc {
                pick = l;
                break;
            }
        }
        // an Islet is too small for a crater or two peaks
        match (tier, pick) {
            (Tier::Islet, Caldera | TwinPeaks) => Rolling,
            (Tier::Islet, Ridge) if biome == Biome::Volcanic => Rolling,
            _ => pick,
        }
    }

    /// Land height of an island at a point, before the shared surface noise.
    /// `pr` runs from 0 at the shore to 1 at the center; `local` is the point in island-radius
    /// units, turned so +x runs along the island's heading; `tall` is the biome/tier height scale.
    /// Every landform keeps the middle of the island dry and walkable (that's where the cove is).
    pub fn height(self, pr: f32, local: Vec2, tall: f32, seed: u32) -> f32 {
        let base = -0.34;
        let gauss = |d: Vec2, s: f32| (-(d.x * d.x + d.y * d.y) / (s * s)).exp();
        match self {
            Landform::Rolling => {
                let hills = fbm(local.x * 2.2 + 7.0, local.y * 2.2 + 3.0, 2, seed ^ 0x40) - 0.5;
                base + pr * tall + hills * 0.22 * smoothstep(0.1, 0.4, pr)
            }
            Landform::Ridge => {
                let across = local.y.abs();
                let spine = 1.0 - smoothstep(0.0, 0.42, across);
                base + pr * tall * 0.7 + 0.6 * tall * spine * smoothstep(0.05, 0.45, pr)
            }
            Landform::Mesa => {
                // a beach, a short climb, a cliff, then the flat top
                let beach = 0.4 * smoothstep(0.0, 0.1, pr);
                let cliff = 0.62 * smoothstep(0.16, 0.26, pr);
                base + (beach + cliff) * tall.max(1.0) + 0.04 * pr
            }
            Landform::Caldera => {
                let rim = (-((pr - 0.58) / 0.16).powi(2)).exp();
                let floor = 0.55 * smoothstep(0.0, 0.58, pr);
                base + (floor + 0.42 * rim) * tall
            }
            Landform::TwinPeaks => {
                let k = 0.42;
                let peaks = gauss(local - v2(k, 0.0), 0.3).max(gauss(local + v2(k, 0.0), 0.3) * 0.85);
                base + pr * tall * 0.62 + peaks * tall * 0.6 * smoothstep(0.0, 0.3, pr)
            }
            Landform::Lowland => {
                // low whatever the biome: a broad shelf just above the tide, with the odd knoll
                let knoll = fbm(local.x * 3.0 + 1.0, local.y * 3.0 + 9.0, 2, seed ^ 0x51);
                base + 0.5 * smoothstep(0.0, 0.35, pr) + 0.1 * pr + (knoll - 0.5) * 0.12 * smoothstep(0.3, 0.6, pr)
            }
        }
    }
}

/// A kind of ground on an island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Zone {
    /// Not land, or not an island.
    Sea = 0,
    Beach,
    /// Dry sandy hummocks behind a warm beach.
    Dunes,
    /// Low wet ground: reed beds, bogs, mangroves.
    Marsh,
    /// Open grassland: the best farmland.
    Meadow,
    /// Broadleaf or pine forest.
    Woods,
    /// Thick tropical forest.
    Jungle,
    /// Heather and gorse on poor northern ground.
    Heath,
    /// Dry brush and cactus.
    Scrub,
    /// Windy uplands of thin grass and stone.
    Highland,
    /// Bare summits: snow in the north, black rock on a volcano.
    Peak,
    /// Volcanic ash fields: grey and bare, but the soil is rich.
    Ash,
    /// Crusted salt pans in the dry Keys.
    Saltflat,
}

pub const ZONES: [Zone; 13] = [
    Zone::Sea,
    Zone::Beach,
    Zone::Dunes,
    Zone::Marsh,
    Zone::Meadow,
    Zone::Woods,
    Zone::Jungle,
    Zone::Heath,
    Zone::Scrub,
    Zone::Highland,
    Zone::Peak,
    Zone::Ash,
    Zone::Saltflat,
];

impl Zone {
    pub fn from_u8(v: u8) -> Zone {
        ZONES.get(v as usize).copied().unwrap_or(Zone::Sea)
    }

    pub fn name(self) -> &'static str {
        match self {
            Zone::Sea => "sea",
            Zone::Beach => "beach",
            Zone::Dunes => "dunes",
            Zone::Marsh => "marsh",
            Zone::Meadow => "meadow",
            Zone::Woods => "woods",
            Zone::Jungle => "jungle",
            Zone::Heath => "heath",
            Zone::Scrub => "scrub",
            Zone::Highland => "highland",
            Zone::Peak => "peak",
            Zone::Ash => "ash field",
            Zone::Saltflat => "salt flat",
        }
    }

    /// How well crops grow here before the biome's climate, 1.0 being ordinary good ground.
    pub fn soil(self) -> f32 {
        match self {
            Zone::Sea | Zone::Peak | Zone::Saltflat => 0.0,
            Zone::Beach => 0.15,
            Zone::Dunes => 0.3,
            Zone::Scrub => 0.4,
            Zone::Heath | Zone::Highland => 0.5,
            Zone::Woods => 0.85,
            Zone::Marsh => 0.9,
            Zone::Jungle => 1.05,
            Zone::Meadow => 1.2,
            Zone::Ash => 1.35,
        }
    }

    /// Whether a farm plot can be laid here at all.
    pub fn farmable(self) -> bool {
        !matches!(self, Zone::Sea | Zone::Beach | Zone::Peak | Zone::Saltflat)
    }

    /// The ground's color over the island's base palette, and how strongly it shows (0..1).
    pub fn tint(self, biome: Biome) -> (u32, f32) {
        match (self, biome) {
            (Zone::Marsh, Biome::Tropical) => (0x3f6a3a, 0.55), // mangrove
            (Zone::Marsh, _) => (0x5f7448, 0.55),
            (Zone::Meadow, Biome::Volcanic) => (0x6e8a3a, 0.4),
            (Zone::Meadow, Biome::Arid) => (0x8fa25a, 0.55), // an oasis
            (Zone::Meadow, _) => (0x8ab858, 0.35),
            (Zone::Woods, Biome::Boreal) => (0x34503a, 0.45),
            (Zone::Woods, _) => (0x3f6e32, 0.4),
            (Zone::Jungle, _) => (0x2a6a2e, 0.5),
            (Zone::Heath, _) => (0x7a6a5a, 0.5),
            (Zone::Scrub, _) => (0xb09a62, 0.45),
            (Zone::Dunes, _) => (0xe8d6a0, 0.5),
            (Zone::Highland, _) => (0x8a8a6a, 0.45),
            (Zone::Peak, Biome::Volcanic) => (0x2e2624, 0.7),
            (Zone::Peak, Biome::Boreal) => (0xeef2f4, 0.85), // snow
            (Zone::Peak, _) => (0x9a948a, 0.6),
            (Zone::Ash, _) => (0x6a6460, 0.6),
            (Zone::Saltflat, _) => (0xf2eee4, 0.7),
            (Zone::Beach, _) | (Zone::Sea, _) => (0, 0.0),
        }
    }
}

/// Everything the game knows about one country of islands. One row per [`Biome`] in
/// [`BIOMES`]. What's laid procedurally on the ground (its zones, `zone`, and which trees stand
/// where, `terrain`) and what sings there (`audio::creatures::land_chorus`) are `match`es over
/// every biome, so the compiler sends you to them for a new one; the beasts (`wildlife::BEASTS`,
/// each beast's `herd` and `roams`), the ore veins (`mining::ORES`) and the archipelagos
/// (`atlas::ARCHETYPES`) list the biomes they belong to.
#[derive(Clone, Copy, Debug)]
pub struct BiomeDef {
    pub biome: Biome,
    pub name: &'static str,
    /// How kind the climate is to crops, multiplying a zone's soil.
    pub climate: f32,
    /// Which way the ground leans, wet (+) or dry (-), on top of its patches of wet and dry.
    pub wet_lean: f32,
    /// The landforms its Isles and Strongholds are raised as, and how often (adding to 1).
    pub landforms: &'static [(Landform, f32)],
    /// How tall its hills stand, and on a Rock (a Stronghold's are always 1.6).
    pub hills: f32,
    pub rock_hills: f32,
    /// Of the trees in its woods, meadows and highlands, the share that are pines.
    pub pines: f32,
    /// How well each crop does here (1 = as well as it does anywhere), in `holdings::Crop`
    /// order.
    pub crops: [f32; crate::holdings::CROP_COUNT],
    /// Its oaks may bear apples; its palms coconuts; lime bushes grow here.
    pub apples: bool,
    pub coconuts: bool,
    pub limes: bool,
}

pub const BIOME_COUNT: usize = 5;

/// Every biome, in [`Biome`] order (a test checks). Its index is the byte the ground palette
/// stores (`Terrain::biome`).
pub const BIOMES: [BiomeDef; BIOME_COUNT] = {
    use Landform::*;
    [
        BiomeDef {
            biome: Biome::Temperate,
            name: "temperate",
            climate: 1.0,
            wet_lean: 0.0,
            landforms: &[(Rolling, 0.45), (Ridge, 0.2), (Mesa, 0.15), (Lowland, 0.2)],
            hills: 1.25,
            rock_hills: 0.55,
            pines: 0.35,
            // grain, hemp, cotton, cane
            crops: [1.2, 1.1, 0.6, 0.3],
            apples: true,
            coconuts: false,
            limes: false,
        },
        BiomeDef {
            biome: Biome::Tropical,
            name: "tropical",
            climate: 1.15,
            wet_lean: 0.12,
            landforms: &[(Rolling, 0.35), (Lowland, 0.3), (TwinPeaks, 0.2), (Ridge, 0.15)],
            hills: 1.25,
            rock_hills: 0.55,
            pines: 0.0,
            crops: [0.6, 0.8, 1.2, 1.4],
            apples: false,
            coconuts: true,
            limes: true,
        },
        BiomeDef {
            biome: Biome::Boreal,
            name: "northern",
            climate: 0.7,
            wet_lean: 0.05,
            landforms: &[(Ridge, 0.35), (Mesa, 0.2), (TwinPeaks, 0.15), (Rolling, 0.3)],
            hills: 1.25,
            rock_hills: 0.55,
            pines: 1.0,
            crops: [0.9, 1.0, 0.3, 0.15],
            apples: true,
            coconuts: false,
            limes: false,
        },
        BiomeDef {
            biome: Biome::Volcanic,
            name: "volcanic",
            climate: 1.0,
            wet_lean: -0.05,
            landforms: &[(Caldera, 0.45), (TwinPeaks, 0.25), (Ridge, 0.15), (Rolling, 0.15)],
            // a smoking rock stands as tall as a volcano
            hills: 1.6,
            rock_hills: 1.6,
            pines: 0.0,
            // ash soil grows anything
            crops: [1.1, 1.0, 1.1, 1.1],
            apples: true,
            coconuts: false,
            limes: false,
        },
        BiomeDef {
            biome: Biome::Arid,
            name: "arid",
            climate: 0.6,
            wet_lean: -0.2,
            landforms: &[(Mesa, 0.45), (Lowland, 0.35), (Rolling, 0.2)],
            hills: 0.8,
            rock_hills: 0.55,
            pines: 0.0,
            crops: [0.5, 0.5, 1.1, 0.5],
            apples: true,
            coconuts: false,
            limes: true,
        },
    ]
};

impl Biome {
    /// Its row in [`BIOMES`].
    #[inline]
    pub fn def(self) -> &'static BiomeDef {
        &BIOMES[self as usize]
    }

    /// The biome from its ground-palette byte (`Biome as u8`); breakers and unknowns read as
    /// temperate.
    pub fn from_u8(v: u8) -> Biome {
        BIOMES.get(v as usize).map(|d| d.biome).unwrap_or(Biome::Temperate)
    }

    /// How kind the climate is to crops, multiplying a zone's soil.
    pub fn climate(self) -> f32 {
        self.def().climate
    }

    pub fn name(self) -> &'static str {
        self.def().name
    }

    /// How tall an island's hills stand: a Stronghold's always tall, a Rock by its biome's
    /// `rock_hills`, anything else by its `hills`.
    pub fn hill_height(self, tier: Tier) -> f32 {
        match tier {
            Tier::Stronghold => 1.6,
            Tier::Rock => self.def().rock_hills,
            _ => self.def().hills,
        }
    }
}

/// How wet the ground is at a point (0 dry .. 1 sodden): broad island-scale patches, so marshes,
/// woods and meadows lie in pools and swathes rather than speckles.
pub fn wetness(p: Vec2, biome: Biome, seed: u32) -> f32 {
    let w = fbm(p.x * 0.22, p.y * 0.22, 3, seed ^ 0x3e7);
    let lean = biome.def().wet_lean;
    (w + lean).clamp(0.0, 1.0)
}

/// The zone a point of land falls in, from its biome, height and wetness. `town` marks a Crown
/// hub, which keeps its quays and streets dry and grassy.
pub fn zone(biome: Biome, landform: Landform, h: f32, wet: f32, town: bool) -> Zone {
    if h <= 0.0 {
        return Zone::Sea;
    }
    let low = h < 0.06;
    let flat = h < 0.16;
    if town {
        return if low {
            Zone::Beach
        } else if h > 0.75 {
            if biome == Biome::Volcanic {
                Zone::Ash
            } else {
                Zone::Highland
            }
        } else if wet > 0.58 {
            Zone::Woods
        } else {
            Zone::Meadow
        };
    }
    // marshes gather on low wet ground, and everywhere on a lowland
    let marshy = flat && (wet > 0.6 || (landform == Landform::Lowland && wet > 0.45));
    match biome {
        Biome::Temperate => {
            if low {
                Zone::Beach
            } else if marshy {
                Zone::Marsh
            } else if h > 0.95 {
                Zone::Peak
            } else if h > 0.72 {
                Zone::Heath
            } else if wet > 0.52 || h > 0.5 {
                Zone::Woods
            } else {
                Zone::Meadow
            }
        }
        Biome::Tropical => {
            if low {
                Zone::Beach
            } else if marshy {
                Zone::Marsh
            } else if flat && wet < 0.4 {
                Zone::Dunes
            } else if h > 1.0 {
                Zone::Peak
            } else if h > 0.8 {
                Zone::Highland
            } else if wet > 0.42 || h > 0.45 {
                Zone::Jungle
            } else {
                Zone::Meadow
            }
        }
        Biome::Boreal => {
            if low {
                Zone::Beach
            } else if marshy {
                Zone::Marsh
            } else if h > 0.82 {
                Zone::Peak
            } else if h > 0.6 {
                Zone::Highland
            } else if wet > 0.48 {
                Zone::Woods
            } else if wet < 0.38 {
                Zone::Heath
            } else {
                Zone::Meadow
            }
        }
        Biome::Volcanic => {
            if low {
                Zone::Beach
            } else if h > 1.05 {
                Zone::Peak
            } else if h > 0.62 || (landform == Landform::Caldera && wet < 0.5 && h > 0.3) {
                Zone::Ash
            } else if wet > 0.55 {
                Zone::Woods
            } else {
                Zone::Meadow
            }
        }
        Biome::Arid => {
            if low {
                Zone::Beach
            } else if flat && wet > 0.42 {
                Zone::Saltflat
            } else if flat && wet < 0.2 {
                Zone::Dunes
            } else if wet > 0.62 {
                Zone::Meadow // an oasis
            } else if h > 0.6 {
                Zone::Highland
            } else {
                Zone::Scrub
            }
        }
    }
}

/// How much a crop thrives on this ground: zone soil times the biome's climate. 0 means nothing
/// grows; 1.0 is ordinary; the best (volcanic ash, tropical meadow) reach about 1.4.
pub fn fertility(zone: Zone, biome: Biome) -> f32 {
    (zone.soil() * biome.climate()).min(1.5)
}

/// What grows on the ground of a zone: (chance a tile carries a tree, of those how many are
/// pines, chance of a rock, chance of undergrowth: a shrub, reeds or a cactus).
pub fn cover(zone: Zone, biome: Biome) -> (f32, f32, f32, f32) {
    let pine = biome.def().pines;
    match zone {
        Zone::Sea | Zone::Beach | Zone::Saltflat => (0.0, 0.0, 0.0, 0.0),
        Zone::Dunes => (0.04, 0.0, 0.02, 0.18),
        Zone::Marsh => (0.06, pine * 0.5, 0.0, 0.5),
        Zone::Meadow => (0.07, pine, 0.04, 0.08),
        Zone::Woods => (0.62, pine, 0.04, 0.12),
        Zone::Jungle => (0.7, 0.0, 0.03, 0.25),
        Zone::Heath => (0.05, 1.0, 0.12, 0.35),
        Zone::Scrub => (0.03, 0.0, 0.1, 0.3),
        Zone::Highland => (0.04, pine, 0.25, 0.1),
        Zone::Peak => (0.0, 0.0, 0.45, 0.0),
        Zone::Ash => (0.02, 0.0, 0.3, 0.04),
    }
}
