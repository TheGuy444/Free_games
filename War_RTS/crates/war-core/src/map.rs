//! The static map: countries, regions, sub-regions, and adjacency.
//!
//! Static here means "what the place is" (terrain, population, factories,
//! resource deposits, fortifications, which country it historically belongs to).
//! Who controls it right now, damage, arsenals and troops live in `world::SubState`.

use crate::ids::{Alliance, CountryId, RegionId, SubId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Plains,
    Forest,
    Hills,
    Mountains,
    Jungle,
    Desert,
    Urban,
}

impl Terrain {
    /// Damage reduction for the defender, percent.
    pub fn defense_pct(self) -> u32 {
        match self {
            Terrain::Plains => 0,
            Terrain::Forest => 15,
            Terrain::Hills => 20,
            Terrain::Mountains => 35,
            Terrain::Jungle => 25,
            Terrain::Desert => 0,
            Terrain::Urban => 30,
        }
    }

    /// Armor attack multiplier, percent. Tanks love open ground.
    pub fn armor_atk_pct(self) -> u32 {
        match self {
            Terrain::Plains => 110,
            Terrain::Forest => 70,
            Terrain::Hills => 85,
            Terrain::Mountains => 50,
            Terrain::Jungle => 60,
            Terrain::Desert => 100,
            Terrain::Urban => 60,
        }
    }

    /// Frontage: the most units one side can put into a battle here per turn.
    /// Everyone else waits in reserve. Open ground fits more men than mountains.
    pub fn frontage(self) -> u32 {
        match self {
            Terrain::Plains => 9_000,
            Terrain::Desert => 9_000,
            Terrain::Urban => 7_500,
            Terrain::Forest => 7_000,
            Terrain::Hills => 6_500,
            Terrain::Jungle => 5_500,
            Terrain::Mountains => 4_500,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Terrain::Plains => "plains",
            Terrain::Forest => "forest",
            Terrain::Hills => "hills",
            Terrain::Mountains => "mountains",
            Terrain::Jungle => "jungle",
            Terrain::Desert => "desert",
            Terrain::Urban => "urban",
        }
    }
}

pub const RES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Resource {
    Steel = 0,
    Oil = 1,
    Food = 2,
}

impl Resource {
    pub const ALL: [Resource; RES] = [Resource::Steel, Resource::Oil, Resource::Food];
    pub fn name(self) -> &'static str {
        match self {
            Resource::Steel => "steel",
            Resource::Oil => "oil",
            Resource::Food => "food",
        }
    }
}

/// A sub-region: a city and the land around it. This is what the war is fought over.
#[derive(Clone, Debug)]
pub struct SubRegion {
    pub name: String,
    pub region: RegionId,
    /// The city's position on the raster (pixels).
    pub x: u16,
    pub y: u16,
    /// Size on the map in pixels.
    pub area_px: u32,
    pub terrain: Terrain,
    /// Population in thousands. Feeds manpower — but only for its core country.
    pub population_k: u32,
    /// Factory points per turn. Turns steel and oil into equipment.
    pub industry: u32,
    /// Raw output per turn: steel, oil, food.
    pub resources: [u32; RES],
    /// Fortification level 0..=5. Each level adds defender damage reduction.
    pub fort: u8,
    /// A fortress anchors the whole region: while held, every sub-region of
    /// the region held by the same alliance gets a defense bonus.
    pub fortress: bool,
    /// The country this place belongs to before the war.
    pub core: CountryId,
}

impl SubRegion {
    /// How much this place is worth fighting over. Used by AI and `Policy::Objectives`.
    pub fn value(&self) -> u64 {
        self.industry as u64 * 3
            + self.resources[Resource::Steel as usize] as u64
            + self.resources[Resource::Oil as usize] as u64 * 3
            + self.resources[Resource::Food as usize] as u64
            + self.population_k as u64 / 4
            + self.fort as u64 * 100
            + if self.fortress { 400 } else { 0 }
    }
}

#[derive(Clone, Debug)]
pub struct Region {
    pub name: String,
    pub core: CountryId,
    pub subs: Vec<SubId>,
    /// Largest city of the region.
    pub capital: SubId,
}

#[derive(Clone, Debug)]
pub struct Country {
    pub name: String,
    pub alliance: Alliance,
    pub regions: Vec<RegionId>,
    /// Pre-war national capital. (Current capital lives in `CountryState`.)
    pub capital: SubId,
}

pub const NO_SUB: u32 = u32::MAX;

/// The world map. `pixels` is a raster where every land pixel belongs to one
/// sub-region; sub-regions group into regions, regions into countries.
/// The raster is what gets drawn; gameplay uses the sub-region graph.
#[derive(Clone, Debug, Default)]
pub struct Map {
    /// Raster size in pixels. The map wraps east-west.
    pub width: u16,
    pub height: u16,
    /// `pixels[y * width + x]` = sub-region id, or `NO_SUB` for sea.
    pub pixels: Vec<u32>,
    pub subs: Vec<SubRegion>,
    pub regions: Vec<Region>,
    pub countries: Vec<Country>,
    pub(crate) adj_off: Vec<u32>,
    pub(crate) adj: Vec<SubId>,
    /// City-to-city distance for each adjacency entry, pixels × 1000.
    pub(crate) adj_dist: Vec<u64>,
}

impl Map {
    #[inline]
    pub fn neighbors(&self, s: SubId) -> &[SubId] {
        let a = self.adj_off[s.idx()] as usize;
        let b = self.adj_off[s.idx() + 1] as usize;
        &self.adj[a..b]
    }

    /// Neighbours of `s` with the distance to each (pixels × 1000).
    #[inline]
    pub fn neighbors_dist(&self, s: SubId) -> impl Iterator<Item = (SubId, u64)> + '_ {
        let a = self.adj_off[s.idx()] as usize;
        let b = self.adj_off[s.idx() + 1] as usize;
        self.adj[a..b]
            .iter()
            .copied()
            .zip(self.adj_dist[a..b].iter().copied())
    }

    /// Distance between neighbouring cities (falls back to computing it).
    #[inline]
    pub fn step_distance(&self, a: SubId, b: SubId) -> u64 {
        self.neighbors_dist(a)
            .find(|&(n, _)| n == b)
            .map(|(_, d)| d)
            .unwrap_or_else(|| self.distance_milli(a, b))
    }

    #[inline]
    pub fn region_of(&self, s: SubId) -> RegionId {
        self.subs[s.idx()].region
    }

    pub fn sub_count(&self) -> usize {
        self.subs.len()
    }

    /// The 4 neighbours of pixel `i` (wraps east-west, not north-south).
    #[inline]
    pub fn pixel_neighbors(w: u16, h: u16, i: usize) -> [Option<usize>; 4] {
        let (w, h) = (w as usize, h as usize);
        let (x, y) = (i % w, i / w);
        [
            Some(y * w + (x + w - 1) % w),
            Some(y * w + (x + 1) % w),
            (y > 0).then(|| i - w),
            (y + 1 < h).then(|| i + w),
        ]
    }

    /// Builds sub-region adjacency: two sub-regions are neighbours if they share a border.
    pub fn build_adjacency(&mut self) {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut pairs: Vec<(u32, u32)> = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let a = self.pixels[y * w + x];
                if a == NO_SUB {
                    continue;
                }
                let right = self.pixels[y * w + (x + 1) % w];
                if right != NO_SUB && right != a {
                    pairs.push((a, right));
                    pairs.push((right, a));
                }
                if y + 1 < h {
                    let down = self.pixels[(y + 1) * w + x];
                    if down != NO_SUB && down != a {
                        pairs.push((a, down));
                        pairs.push((down, a));
                    }
                }
            }
        }
        pairs.sort_unstable();
        pairs.dedup();
        self.adj_off.clear();
        self.adj.clear();
        self.adj_off.push(0);
        let mut k = 0;
        for s in 0..self.subs.len() as u32 {
            while k < pairs.len() && pairs[k].0 == s {
                self.adj.push(SubId(pairs[k].1));
                k += 1;
            }
            self.adj_off.push(self.adj.len() as u32);
        }
        self.adj_dist = (0..self.subs.len())
            .flat_map(|s| {
                let s = SubId(s as u32);
                self.neighbors(s)
                    .iter()
                    .map(move |&n| (s, n))
                    .collect::<Vec<_>>()
            })
            .map(|(a, b)| self.distance_milli(a, b))
            .collect();
    }

    /// Straight-line distance between two cities in pixels × 1000 (wraps east-west).
    pub fn distance_milli(&self, a: SubId, b: SubId) -> u64 {
        let (pa, pb) = (&self.subs[a.idx()], &self.subs[b.idx()]);
        let w = self.width as i64;
        let mut dx = (pa.x as i64 - pb.x as i64).abs();
        dx = dx.min(w - dx);
        let dy = (pa.y as i64 - pb.y as i64).abs();
        isqrt(((dx * dx + dy * dy) as u64) * 1_000_000)
    }

    /// Regions bordering `r` (sorted, deduplicated).
    pub fn region_neighbors(&self, r: RegionId) -> Vec<RegionId> {
        let mut out: Vec<RegionId> = self.regions[r.idx()]
            .subs
            .iter()
            .flat_map(|&s| self.neighbors(s).iter().map(|&n| self.region_of(n)))
            .filter(|&n| n != r)
            .collect();
        out.sort();
        out.dedup();
        out
    }
}

/// Integer square root (floor). No floats in simulation code.
pub fn isqrt(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    let mut x = 1u64 << (64 - n.leading_zeros()).div_ceil(2);
    loop {
        let y = (x + n / x) / 2;
        if y >= x {
            return x;
        }
        x = y;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isqrt_exact() {
        for n in 0..10_000u64 {
            let r = isqrt(n);
            assert!(r * r <= n && (r + 1) * (r + 1) > n, "{n}");
        }
        assert_eq!(isqrt(u64::MAX), u32::MAX as u64);
    }
}
