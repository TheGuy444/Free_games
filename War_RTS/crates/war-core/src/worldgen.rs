//! Seeded procedural world: continents, countries, regions, cities, economy,
//! and two alliances already at war with armies on the border.
//!
//! This is a stand-in until a real-Earth scenario file exists. Gameplay code
//! never depends on how the map was made.

use crate::alloc::apportion;
use crate::ids::{Alliance, CountryId, RegionId, SubId};
use crate::ledger::Ledger;
use crate::map::{isqrt, Country, Map, Region, SubRegion, Terrain, RES};
use crate::names;
use crate::rng::{mix_all, Rng};
use crate::units::{Troops, TYPES};
use crate::world::{CountryState, Rules, SubState, World};

#[derive(Clone, Debug)]
pub struct GenParams {
    /// Raster size in pixels. Width should be a multiple of 80 (noise wraps east-west).
    pub width: u16,
    pub height: u16,
    pub countries: u16,
    /// Percent of the map that is land.
    pub land_pct: u32,
    /// Average size of a sub-region in pixels.
    pub px_per_sub: u32,
    /// Average sub-regions per region.
    pub subs_per_region: u32,
    /// Land masses smaller than this (in pixels) are sunk.
    pub min_landmass_px: usize,
}

impl Default for GenParams {
    fn default() -> Self {
        GenParams {
            width: 1600,
            height: 800,
            countries: 24,
            land_pct: 58,
            px_per_sub: 100,
            subs_per_region: 8,
            min_landmass_px: 4000,
        }
    }
}

const UNSET: u32 = u32::MAX;
const DEFAULT_MIX: [u32; TYPES] = [60, 15, 25];

// ---------- integer value noise (wraps east-west) ----------

fn lattice(seed: u64, ix: i64, iy: i64) -> i64 {
    (mix_all(&[seed, ix as u64, iy as u64]) >> 48) as i64 // 0..65535
}

/// Smooth value noise at (x, y) with lattice spacing `scale` pixels. Output 0..65535.
fn value_noise(seed: u64, w: u16, x: u16, y: u16, scale: u16) -> i64 {
    let scale = scale.max(1);
    let period = (w / scale).max(1) as i64;
    let (x, y, s) = (x as i64, y as i64, scale as i64);
    let (ix, iy) = (x / s, y / s);
    let (fx, fy) = ((x % s) * 256 / s, (y % s) * 256 / s);
    let smooth = |t: i64| t * t * (768 - 2 * t) / 65536; // smoothstep, 0..256
    let (sx, sy) = (smooth(fx), smooth(fy));
    let v = |dx: i64, dy: i64| lattice(seed, (ix + dx).rem_euclid(period), iy + dy);
    let top = v(0, 0) * (256 - sx) + v(1, 0) * sx;
    let bot = v(0, 1) * (256 - sx) + v(1, 1) * sx;
    (top * (256 - sy) + bot * sy) / 65536
}

/// Continents-scale fractal noise; scales follow the map width.
fn fractal(seed: u64, w: u16, x: u16, y: u16) -> i64 {
    8 * value_noise(seed, w, x, y, w / 5)
        + 4 * value_noise(seed ^ 1, w, x, y, w / 10)
        + 2 * value_noise(seed ^ 2, w, x, y, w / 20)
        + value_noise(seed ^ 3, w, x, y, w / 80)
}

// ---------- graph partitioning (regions, countries) ----------

/// Grows owners from seeds over a graph, picking random frontier entries so
/// shapes are organic. `owner` entries equal to UNSET are free. New owners get
/// ids starting at `first`. Owners stop growing at `cap` nodes.
fn grow(adj: &[Vec<u32>], owner: &mut [u32], seeds: &[u32], first: u32, cap: usize, rng: &mut Rng) {
    let k = seeds.len();
    let mut frontier: Vec<Vec<u32>> = vec![Vec::new(); k];
    let mut size = vec![0usize; k];
    for (i, &s) in seeds.iter().enumerate() {
        if owner[s as usize] == UNSET {
            owner[s as usize] = first + i as u32;
            size[i] = 1;
            frontier[i].extend(adj[s as usize].iter().copied());
        }
    }
    loop {
        let mut progressed = false;
        for i in 0..k {
            if size[i] >= cap {
                continue;
            }
            while !frontier[i].is_empty() {
                let j = rng.below(frontier[i].len() as u32) as usize;
                let n = frontier[i].swap_remove(j);
                if owner[n as usize] == UNSET {
                    owner[n as usize] = first + i as u32;
                    size[i] += 1;
                    frontier[i].extend(
                        adj[n as usize]
                            .iter()
                            .copied()
                            .filter(|&m| owner[m as usize] == UNSET),
                    );
                    progressed = true;
                    break;
                }
            }
        }
        if !progressed {
            break;
        }
    }
}

/// Partitions every node of `adj` into owners: `count` random seeds, then a new
/// owner for each piece no seed reached. Returns (owner, owner_count).
fn partition(
    adj: &[Vec<u32>],
    count: usize,
    leftover_cap: usize,
    rng: &mut Rng,
) -> (Vec<u32>, u32) {
    let n = adj.len();
    let mut owner = vec![UNSET; n];
    let mut seeds: Vec<u32> = Vec::new();
    let mut taken = vec![false; n];
    let want = count.min(n).max(1);
    while seeds.len() < want {
        let s = rng.below(n as u32);
        if !taken[s as usize] {
            taken[s as usize] = true;
            seeds.push(s);
        }
    }
    grow(adj, &mut owner, &seeds, 0, usize::MAX, rng);
    let mut next = seeds.len() as u32;
    for i in 0..n {
        if owner[i] == UNSET {
            grow(adj, &mut owner, &[i as u32], next, leftover_cap, rng);
            next += 1;
        }
    }
    (owner, next)
}

// ---------- sub-region shapes ----------

/// Wrap-aware squared distance between two pixels.
fn dist2(w: usize, a: usize, b: usize) -> u64 {
    let (ax, ay, bx, by) = (
        (a % w) as i64,
        (a / w) as i64,
        (b % w) as i64,
        (b / w) as i64,
    );
    let mut dx = (ax - bx).abs();
    dx = dx.min(w as i64 - dx);
    let dy = ay - by;
    (dx * dx + dy * dy) as u64
}

/// Picks city sites on land. `spacing[i]` is the minimum distance (pixels) to
/// keep from other cities around pixel `i`: small on fertile lowland (dense
/// city clusters), large in mountains and deserts (big empty sub-regions).
fn place_cities(
    land: &[bool],
    spacing: &[u16],
    w: usize,
    h: usize,
    want: usize,
    rng: &mut Rng,
) -> Vec<usize> {
    let cell = spacing.iter().copied().max().unwrap_or(1).max(1) as usize;
    let (gw, gh) = (w.div_ceil(cell), h.div_ceil(cell));
    let mut grid: Vec<Vec<usize>> = vec![Vec::new(); gw * gh];
    let land_px: Vec<usize> = (0..land.len()).filter(|&i| land[i]).collect();
    let mut out = Vec::with_capacity(want);
    let mut tries = 0;
    while out.len() < want && tries < want * 40 && !land_px.is_empty() {
        tries += 1;
        let p = land_px[rng.below(land_px.len() as u32) as usize];
        let d = spacing[p] as u64;
        let (gx, gy) = ((p % w) / cell, (p / w) / cell);
        let mut ok = true;
        'scan: for dy in -1i64..=1 {
            let yy = gy as i64 + dy;
            if yy < 0 || yy >= gh as i64 {
                continue;
            }
            for dx in -1i64..=1 {
                let xx = (gx as i64 + dx).rem_euclid(gw as i64) as usize;
                for &q in &grid[yy as usize * gw + xx] {
                    let need = d.max(spacing[q] as u64);
                    if dist2(w, p, q) < need * need {
                        ok = false;
                        break 'scan;
                    }
                }
            }
        }
        if ok {
            grid[gy * gw + gx].push(p);
            out.push(p);
        }
    }
    out
}

/// Floods land from the city sites, nearest city first, with noisy borders.
/// Never crosses water. Returns the owner (city index) of every pixel.
fn flood_cities(land: &[bool], w: u16, h: u16, cities: &mut Vec<usize>, seed: u64) -> Vec<u32> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let (wu, n) = (w as usize, land.len());
    let mut owner = vec![UNSET; n];
    let jitter =
        |i: usize| value_noise(seed ^ 0xB0D, w, (i % wu) as u16, (i / wu) as u16, 6) as u64 / 16; // 0..4095
    let mut heap: BinaryHeap<Reverse<(u64, u32, u32)>> = BinaryHeap::new();
    let mut next_seed = 0usize;
    loop {
        for (k, &c) in cities.iter().enumerate().skip(next_seed) {
            heap.push(Reverse((0, c as u32, k as u32)));
        }
        next_seed = cities.len();
        while let Some(Reverse((_, p, k))) = heap.pop() {
            let p = p as usize;
            if owner[p] != UNSET {
                continue;
            }
            owner[p] = k;
            let city = cities[k as usize];
            for q in Map::pixel_neighbors(w, h, p).into_iter().flatten() {
                if land[q] && owner[q] == UNSET {
                    // distance in 1/64 px, plus up to ~3 px of noise for organic borders
                    let pri = isqrt(dist2(wu, q, city) * 4096) + jitter(q) / 21;
                    heap.push(Reverse((pri, q as u32, k)));
                }
            }
        }
        // Land no city reached (an island without a site) gets its own city.
        match (0..n).find(|&i| land[i] && owner[i] == UNSET) {
            Some(i) => cities.push(i),
            None => break,
        }
    }
    owner
}

// ---------- generation ----------

pub fn generate(seed: u64, p: &GenParams, rules: Rules) -> World {
    let mut rng = Rng::derive(&[seed, 0x6E0]);
    let (w, h) = (p.width, p.height);
    let (wu, hu) = (w as usize, h as usize);
    let npx = wu * hu;

    // 1. Elevation and land.
    let mut elev = vec![0i64; npx];
    for y in 0..h {
        let lat = (y as i64 - h as i64 / 2).abs() * 1000 / (h as i64 / 2).max(1);
        for x in 0..w {
            let mut e = fractal(seed ^ 0xE1E, w, x, y);
            if lat > 800 {
                e -= (lat - 800) * 2000; // polar seas
            }
            elev[y as usize * wu + x as usize] = e;
        }
    }
    let mut sorted = elev.clone();
    sorted.sort_unstable();
    let thr = sorted[npx * (100 - p.land_pct.min(95)) as usize / 100];
    let mut land: Vec<bool> = elev.iter().map(|&e| e >= thr).collect();

    // 2. Sink small islands (no navy yet: they'd be unreachable).
    {
        let mut seen = vec![false; npx];
        let mut comp = Vec::new();
        for start in 0..npx {
            if !land[start] || seen[start] {
                continue;
            }
            comp.clear();
            comp.push(start);
            seen[start] = true;
            let mut i = 0;
            while i < comp.len() {
                for q in Map::pixel_neighbors(w, h, comp[i]).into_iter().flatten() {
                    if land[q] && !seen[q] {
                        seen[q] = true;
                        comp.push(q);
                    }
                }
                i += 1;
            }
            if comp.len() < p.min_landmass_px {
                for &c in &comp {
                    land[c] = false;
                }
            }
        }
    }

    // 3. Cities, and the sub-region around each one.
    let land_px = land.iter().filter(|&&l| l).count();
    let want = (land_px / p.px_per_sub.max(1) as usize).max(1);
    // City spacing: denser on low fertile ground, sparse on high ground and in dry belts.
    let base_d = isqrt(p.px_per_sub as u64 * 55 / 100).max(1) as i64;
    let land_thr = thr;
    let top = *sorted.last().unwrap();
    let spacing: Vec<u16> = (0..npx)
        .map(|i| {
            if !land[i] {
                return base_d as u16;
            }
            let (x, y) = ((i % wu) as u16, (i / wu) as u16);
            let height_pct = (elev[i] - land_thr) * 100 / (top - land_thr).max(1); // 0..100
            let density = value_noise(seed ^ 0xDE5, w, x, y, w / 40) * 100 / 65_536; // 0..100
            let f = 55 + height_pct * 9 / 10 + (100 - density) * 6 / 10; // ~55..205 %
            (base_d * f / 100).clamp(2, base_d * 3) as u16
        })
        .collect();
    let mut cities = place_cities(&land, &spacing, wu, hu, want, &mut rng);
    let owner = flood_cities(&land, w, h, &mut cities, seed);
    let mut map = Map {
        width: w,
        height: h,
        pixels: owner,
        ..Default::default()
    };
    let mut area = vec![0u32; cities.len()];
    for &o in &map.pixels {
        if o != UNSET {
            area[o as usize] += 1;
        }
    }
    for (k, &c) in cities.iter().enumerate() {
        map.subs.push(SubRegion {
            name: String::new(),
            region: RegionId(0),
            x: (c % wu) as u16,
            y: (c / wu) as u16,
            area_px: area[k],
            terrain: Terrain::Plains,
            population_k: 0,
            industry: 0,
            resources: [0; RES],
            fort: 0,
            fortress: false,
            core: CountryId(0),
        });
    }
    map.build_adjacency();
    let nsub = map.subs.len();
    let sub_adj: Vec<Vec<u32>> = (0..nsub)
        .map(|s| map.neighbors(SubId(s as u32)).iter().map(|n| n.0).collect())
        .collect();

    // 4. Regions.
    let target_regions = (nsub / p.subs_per_region.max(1) as usize).max(1);
    let (sub_region, nreg) = partition(
        &sub_adj,
        target_regions,
        p.subs_per_region as usize + 4,
        &mut rng,
    );
    for (s, &r) in sub_region.iter().enumerate() {
        map.subs[s].region = RegionId(r);
    }
    map.regions = (0..nreg)
        .map(|_| Region {
            name: String::new(),
            core: CountryId(0),
            subs: Vec::new(),
            capital: SubId(0),
        })
        .collect();
    for s in 0..nsub {
        map.regions[sub_region[s] as usize]
            .subs
            .push(SubId(s as u32));
    }
    let reg_adj: Vec<Vec<u32>> = (0..nreg)
        .map(|r| {
            map.region_neighbors(RegionId(r))
                .iter()
                .map(|x| x.0)
                .collect()
        })
        .collect();

    // 5. Countries.
    let (reg_country, ncountry) = partition(&reg_adj, p.countries as usize, usize::MAX, &mut rng);
    map.countries = (0..ncountry)
        .map(|_| Country {
            name: names::country(&mut rng),
            alliance: Alliance(0),
            regions: Vec::new(),
            capital: SubId(0),
        })
        .collect();
    for r in 0..nreg as usize {
        let c = CountryId(reg_country[r] as u16);
        map.regions[r].core = c;
        map.countries[c.idx()].regions.push(RegionId(r as u32));
        map.regions[r].name = names::region(&mut rng);
        for &s in &map.regions[r].subs.clone() {
            map.subs[s.idx()].core = c;
        }
    }

    // 7. Terrain, population, industry, resources, forts.
    let land_elev: Vec<i64> = map
        .subs
        .iter()
        .map(|s| elev[s.y as usize * wu + s.x as usize])
        .collect();
    let mut le_sorted = land_elev.clone();
    le_sorted.sort_unstable();
    let mountain_thr = le_sorted[nsub * 92 / 100];
    let hill_thr = le_sorted[nsub * 77 / 100];
    let moist: Vec<i64> = map
        .subs
        .iter()
        .map(|s| fractal(seed ^ 0x3015, w, s.x, s.y))
        .collect();
    let mut m_sorted = moist.clone();
    m_sorted.sort_unstable();
    let (dry, wet) = (m_sorted[nsub * 25 / 100], m_sorted[nsub * 60 / 100]);
    let industrial: Vec<bool> = (0..nreg).map(|_| rng.chance(25)).collect();

    for s in 0..nsub {
        let sr = &mut map.subs[s];
        let lat = (sr.y as i64 - h as i64 / 2).abs() * 1000 / (h as i64 / 2).max(1);
        sr.terrain = if land_elev[s] >= mountain_thr {
            Terrain::Mountains
        } else if land_elev[s] >= hill_thr {
            Terrain::Hills
        } else if lat < 200 && moist[s] >= wet {
            Terrain::Jungle
        } else if moist[s] < dry && (150..600).contains(&lat) {
            Terrain::Desert
        } else if moist[s] >= wet {
            Terrain::Forest
        } else {
            Terrain::Plains
        };
        let u = rng.below(1000) as u64;
        let terrain_pop = match sr.terrain {
            Terrain::Plains => 120,
            Terrain::Forest => 80,
            Terrain::Hills => 70,
            Terrain::Mountains => 30,
            Terrain::Jungle => 50,
            Terrain::Desert => 25,
            Terrain::Urban => 100,
        };
        // Small sub-regions sit in dense city clusters: more people per city.
        let density_pct = (p.px_per_sub as u64 * 80 / sr.area_px.max(1) as u64).clamp(40, 200);
        sr.population_k =
            ((25 + u * u * u / 1_000_000) * terrain_pop / 100 * density_pct / 100) as u32;
        let steel_base = match sr.terrain {
            Terrain::Mountains => 220,
            Terrain::Hills => 160,
            _ => 25,
        };
        let food_base = match sr.terrain {
            Terrain::Plains => 60,
            Terrain::Forest => 40,
            Terrain::Jungle => 30,
            Terrain::Hills => 25,
            Terrain::Mountains => 10,
            Terrain::Desert => 5,
            Terrain::Urban => 5,
        };
        let oil_pct = if matches!(sr.terrain, Terrain::Desert | Terrain::Plains) {
            12
        } else {
            4
        };
        sr.resources[0] = steel_base * rng.range(50, 150) / 100;
        sr.resources[1] = if rng.chance(oil_pct) {
            rng.range(200, 1200)
        } else {
            0
        };
        sr.resources[2] = food_base * rng.range(50, 150) / 100;
        if matches!(sr.terrain, Terrain::Hills | Terrain::Mountains) {
            sr.fort = 1;
        }
    }

    // Region capitals, national capitals, cities, industry, fortresses.
    for r in 0..nreg as usize {
        let subs = map.regions[r].subs.clone();
        let cap = *subs
            .iter()
            .max_by_key(|s| (map.subs[s.idx()].population_k, std::cmp::Reverse(s.0)))
            .unwrap();
        map.regions[r].capital = cap;
        let c = &mut map.subs[cap.idx()];
        c.population_k = c.population_k * 2 + 100;
        c.fort += 1;
        if subs.len() >= 6 && rng.chance(30) {
            let hard: Vec<SubId> = subs
                .iter()
                .copied()
                .filter(|s| {
                    matches!(
                        map.subs[s.idx()].terrain,
                        Terrain::Hills | Terrain::Mountains
                    )
                })
                .collect();
            let f = if hard.is_empty() {
                cap
            } else {
                hard[rng.below(hard.len() as u32) as usize]
            };
            map.subs[f.idx()].fortress = true;
            map.subs[f.idx()].fort += 2;
        }
    }
    for c in 0..ncountry as usize {
        let cap = map.countries[c]
            .regions
            .iter()
            .map(|r| map.regions[r.idx()].capital)
            .max_by_key(|s| (map.subs[s.idx()].population_k, std::cmp::Reverse(s.0)))
            .unwrap();
        map.countries[c].capital = cap;
        let sr = &mut map.subs[cap.idx()];
        sr.population_k *= 2;
        sr.fort += 2;
    }
    for s in 0..nsub {
        let ind = industrial[map.subs[s].region.idx()];
        let sr = &mut map.subs[s];
        if sr.population_k > 600 {
            sr.terrain = Terrain::Urban;
        }
        let factor = if ind { 60 } else { 10 };
        sr.industry = (sr.population_k as u64 * factor * rng.range(50, 150) as u64 / 10_000) as u32;
        sr.resources[2] += sr.population_k / 20;
        sr.fort = sr.fort.min(5);
        sr.name = names::city(&mut rng);
    }

    // 8. Alliances: west vs east by country centre so there is a front from
    //    turn one; the split point is chosen so both sides have similar population.
    {
        let nc = ncountry as usize;
        let mut cx: Vec<(u64, u64, u64)> = vec![(0, 0, 0); nc]; // (sum x, cells, population)
        for s in &map.subs {
            let e = &mut cx[s.core.idx()];
            e.0 += s.x as u64;
            e.1 += 1;
            e.2 += s.population_k as u64;
        }
        let mut order: Vec<usize> = (0..nc).collect();
        order.sort_by_key(|&c| (cx[c].0 / cx[c].1.max(1), c));
        let total: u64 = cx.iter().map(|e| e.2).sum();
        let (mut acc, mut best, mut best_diff) = (0u64, 1usize, u64::MAX);
        for (k, &c) in order.iter().enumerate().take(nc.saturating_sub(1)) {
            acc += cx[c].2;
            let diff = acc.abs_diff(total - acc);
            if diff < best_diff {
                best_diff = diff;
                best = k + 1;
            }
        }
        for (rank, &c) in order.iter().enumerate() {
            map.countries[c].alliance = Alliance(u8::from(rank >= best));
        }
    }

    // 9. Live state: control, arsenals, armies on the border.
    let mut world = World {
        seed,
        turn: 0,
        rules,
        subs: (0..nsub)
            .map(|s| SubState {
                controller: map.subs[s].core,
                ..Default::default()
            })
            .collect(),
        countries: Vec::new(),
        region_owner: map.regions.iter().map(|r| r.core).collect(),
        armies: Vec::new(),
        next_army: 0,
        start_subs: [0; crate::ids::ALLIANCES],
        ledger: Ledger::new(ncountry as usize),
        map,
    };
    let mut by_sub = vec![Vec::new(); nsub];
    for a in 0..crate::ids::ALLIANCES {
        world.start_subs[a] = world.subs_controlled_by(Alliance(a as u8)) as u32;
    }
    for c in 0..ncountry as usize {
        let cid = CountryId(c as u16);
        let a = world.map.countries[c].alliance;
        let mut subs: Vec<SubId> = Vec::new();
        for r in &world.map.countries[c].regions {
            subs.extend_from_slice(&world.map.regions[r.idx()].subs);
        }
        subs.sort();
        let pop: u64 = subs
            .iter()
            .map(|s| world.map.subs[s.idx()].population_k as u64)
            .sum();
        let army = (pop * world.rules.initial_troops_per_kpop_milli as u64 / 1000) as u32;
        let weights: Vec<u64> = subs
            .iter()
            .map(|&s| {
                let sr = &world.map.subs[s.idx()];
                let front = world
                    .map
                    .neighbors(s)
                    .iter()
                    .any(|&n| world.alliance(world.map.subs[n.idx()].core) != a);
                if front {
                    (sr.population_k as u64 + 300) * 8
                } else {
                    sr.population_k as u64 + 50
                }
            })
            .collect();
        let per_type: Vec<u32> = apportion(army, &DEFAULT_MIX.map(|x| x as u64));
        let mut at = vec![Troops::ZERO; subs.len()];
        for t in 0..TYPES {
            for (i, n) in apportion(per_type[t], &weights).into_iter().enumerate() {
                at[i].0[t] = n;
            }
        }
        // Every city starts with a garrison.
        for (i, &s) in subs.iter().enumerate() {
            world.reinforce_garrison(&mut by_sub, cid, s, &at[i]);
        }
        let mut stock = [0u64; RES];
        for &s in &subs {
            let sr = &world.map.subs[s.idx()];
            for (k, item) in stock.iter_mut().enumerate() {
                *item += sr.resources[k] as u64 * 8;
            }
            let eq = apportion(sr.industry * 3, &DEFAULT_MIX.map(|x| x as u64));
            world.subs[s.idx()].arsenal = Troops([eq[0], eq[1], eq[2]]);
        }
        world.countries.push(CountryState {
            capital: world.map.countries[c].capital,
            alive: true,
            manpower: 0,
            stock,
            mix: DEFAULT_MIX,
            ..Default::default()
        });
    }
    world
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small() -> GenParams {
        GenParams {
            width: 640,
            height: 320,
            countries: 6,
            min_landmass_px: 1200,
            ..Default::default()
        }
    }

    #[test]
    fn deterministic() {
        let a = generate(9, &small(), Rules::default());
        let b = generate(9, &small(), Rules::default());
        assert_eq!(a.checksum(), b.checksum());
        let c = generate(10, &small(), Rules::default());
        assert_ne!(a.checksum(), c.checksum());
    }

    #[test]
    fn hierarchy_partitions_everything() {
        let w = generate(3, &small(), Rules::default());
        let mut seen = vec![0u32; w.map.subs.len()];
        for (ri, r) in w.map.regions.iter().enumerate() {
            assert!(!r.subs.is_empty());
            for s in &r.subs {
                seen[s.idx()] += 1;
                assert_eq!(w.map.subs[s.idx()].region.idx(), ri);
                assert_eq!(w.map.subs[s.idx()].core, r.core);
            }
        }
        assert!(
            seen.iter().all(|&n| n == 1),
            "every sub-region in exactly one region"
        );
        let mut reg_seen = vec![0u32; w.map.regions.len()];
        for c in &w.map.countries {
            for r in &c.regions {
                reg_seen[r.idx()] += 1;
            }
        }
        assert!(
            reg_seen.iter().all(|&n| n == 1),
            "every region in exactly one country"
        );
    }

    #[test]
    fn subregions_are_solid_shapes() {
        let w = generate(3, &small(), Rules::default());
        let (wd, ht) = (w.map.width, w.map.height);
        let mut area = vec![0u32; w.map.subs.len()];
        for &o in &w.map.pixels {
            if o != crate::map::NO_SUB {
                area[o as usize] += 1;
            }
        }
        for (s, sr) in w.map.subs.iter().enumerate() {
            assert_eq!(area[s], sr.area_px);
            // The city sits inside its own sub-region, and the shape is one connected piece.
            let city = sr.y as usize * wd as usize + sr.x as usize;
            assert_eq!(w.map.pixels[city], s as u32);
            let mut seen = std::collections::BTreeSet::from([city]);
            let mut stack = vec![city];
            while let Some(p) = stack.pop() {
                for q in Map::pixel_neighbors(wd, ht, p).into_iter().flatten() {
                    if w.map.pixels[q] == s as u32 && seen.insert(q) {
                        stack.push(q);
                    }
                }
            }
            assert_eq!(
                seen.len() as u32,
                sr.area_px,
                "sub-region {s} is in one piece"
            );
        }
    }

    #[test]
    fn both_alliances_exist_and_touch() {
        let w = generate(5, &small(), Rules::default());
        let snap = crate::supply::Snapshot::take(&w);
        let front = (0..w.subs.len()).any(|s| {
            let s = SubId(s as u32);
            w.map
                .neighbors(s)
                .iter()
                .any(|&n| snap.alliance[n.idx()] != snap.alliance[s.idx()])
        });
        assert!(front, "the war starts with a front");
        assert!(w.alliance_troops().iter().all(|t| t.total() > 0));
    }
}
