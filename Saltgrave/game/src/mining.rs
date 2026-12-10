//! Breaking rock: the picks, the ore veins in the islands' rocks, and `World::mine`.
//!
//! Every rock ashore can be broken with a pick for **stone**, and with luck a lump of **iron
//! ore**. Some rocks on the Deep islands are **ore veins** instead ([`ORES`]): streaked with
//! what the country holds, they give that ore far more often and hold more pieces before
//! they're picked clean. Which rocks are veins follows the island's biome and the ground the
//! rock stands on, and is fixed by a hash of the rock, so laying them rolls no dice:
//!
//! | Vein | Gives | Where | Pick |
//! |---|---|---|---|
//! | Iron vein | Iron ore | uplands, heath, scrub and ash of every country | stone |
//! | Sulfur vent | Sulfur | volcanic ash and summits | iron |
//! | Saltpeter crust | Saltpeter | dry scrub, dunes and uplands | iron |
//! | Copper vein | Copper ore | warm and dry uplands, scrub and summits | iron |
//! | Tin seam | Tin ore | northern and temperate uplands, heath and summits | iron |
//! | Deep-vein lode | Deep-vein ore | the summits and uplands of the big Isles and Strongholds, in the north and on volcanoes | steel |
//!
//! Picks ([`PICKS`]) go wood, stone, iron, steel: each bites rock more often, turns up more ore,
//! and opens harder veins. A wooden pick only chips stone; a stone pick breaks iron and nothing
//! harder, and it's the iron it brings up that makes the iron pick, then steel for the steel
//! pick that opens the lode. Every swing wears the pick (`tools::TOOLS`). Mining trains the
//! Mining skill, which helps a little with all of it.
//!
//! To add an ore: an [`Ore`] variant and a row in [`ORES`] (in enum order), its good in
//! `items::ITEMS` if it's new, and a Forge recipe in `crafting::CRAFTS` if it smelts.

use crate::atlas::{Biome, Tier};
use crate::forage::Thing;
use crate::items::Item;
use crate::landscape::Zone;
use crate::skills::Skill;
use crate::terrain::{PropKind, Terrain};
use crate::world::World;
use sg_engine::math::hash01;
use std::collections::HashMap;

/// One kind of pick. One row per pick in [`PICKS`], best first.
#[derive(Clone, Copy, Debug)]
pub struct PickDef {
    pub thing: Thing,
    /// Which veins it can break: a vein needs at least its `tier`.
    pub tier: u8,
    /// Chance a swing bites (before Mining).
    pub bite: f32,
    /// Chance a piece off a plain rock is iron ore rather than stone (before Mining).
    pub ore: f32,
    /// Added to a vein's own share of ore.
    pub vein_bonus: f32,
}

/// The picks, best first.
pub const PICKS: [PickDef; 4] = [
    PickDef { thing: Thing::SteelPick, tier: 3, bite: 0.7, ore: 0.55, vein_bonus: 0.15 },
    PickDef { thing: Thing::IronPick, tier: 2, bite: 0.55, ore: 0.45, vein_bonus: 0.1 },
    PickDef { thing: Thing::StonePick, tier: 1, bite: 0.35, ore: 0.25, vein_bonus: 0.0 },
    // a wooden point chips plain rock for stone and never finds ore
    PickDef { thing: Thing::WoodPick, tier: 0, bite: 0.25, ore: 0.0, vein_bonus: 0.0 },
];

/// The weakest pick that breaks `ore`.
pub fn pick_for(ore: Ore) -> Thing {
    PICKS.iter().rev().find(|p| p.tier >= ore.def().tier).map(|p| p.thing).unwrap_or(Thing::SteelPick)
}

/// The row for a pick.
pub fn pick_def(t: Thing) -> Option<&'static PickDef> {
    PICKS.iter().find(|p| p.thing == t)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ore {
    IronVein,
    SulfurVent,
    SaltpeterCrust,
    DeepLode,
    CopperVein,
    TinSeam,
}

/// Everything the game knows about one kind of vein. One row per ore in [`ORES`].
#[derive(Clone, Copy, Debug)]
pub struct OreDef {
    pub ore: Ore,
    pub name: &'static str,
    /// What it gives (otherwise stone).
    pub item: Item,
    /// The countries it's found in.
    pub biomes: &'static [Biome],
    /// The ground its rock must stand on.
    pub zones: &'static [Zone],
    /// The kinds of island it's found on.
    pub tiers: &'static [Tier],
    /// The share of rocks on such ground that are this vein.
    pub share: f32,
    /// The pick tier it takes to break (`PickDef::tier`).
    pub tier: u8,
    /// The chance a piece is the ore rather than stone (before the pick and Mining).
    pub yield_ore: f32,
    /// Pieces it holds before it's picked clean.
    pub pieces: u8,
    /// Mining experience for a piece of ore.
    pub exp: u32,
    /// The streaks in the rock.
    pub color: u32,
}

const DEEP: &[Tier] = &[Tier::Islet, Tier::Isle, Tier::Stronghold];

/// Every vein, in [`Ore`] order. Rarest first: a rock that could be two kinds is the first
/// whose roll it makes.
pub const ORES: [OreDef; 6] = [
    OreDef {
        ore: Ore::IronVein,
        name: "Iron vein",
        item: Item::IronOre,
        biomes: &[Biome::Temperate, Biome::Tropical, Biome::Boreal, Biome::Volcanic, Biome::Arid],
        zones: &[Zone::Highland, Zone::Peak, Zone::Heath, Zone::Scrub, Zone::Ash],
        tiers: DEEP,
        share: 0.22,
        tier: 1,
        yield_ore: 0.7,
        pieces: 8,
        exp: 8,
        color: 0xa0522d,
    },
    OreDef {
        ore: Ore::SulfurVent,
        name: "Sulfur vent",
        item: Item::Sulfur,
        biomes: &[Biome::Volcanic],
        zones: &[Zone::Ash, Zone::Peak, Zone::Highland],
        tiers: DEEP,
        share: 0.3,
        tier: 2,
        yield_ore: 0.65,
        pieces: 6,
        exp: 8,
        color: 0xe8d84a,
    },
    OreDef {
        ore: Ore::SaltpeterCrust,
        name: "Saltpeter crust",
        item: Item::Saltpeter,
        biomes: &[Biome::Arid],
        zones: &[Zone::Scrub, Zone::Dunes, Zone::Highland],
        tiers: DEEP,
        share: 0.3,
        tier: 2,
        yield_ore: 0.65,
        pieces: 6,
        exp: 8,
        color: 0xf0f0e4,
    },
    OreDef {
        ore: Ore::DeepLode,
        name: "Deep-vein lode",
        item: Item::DeepOre,
        biomes: &[Biome::Boreal, Biome::Volcanic, Biome::Temperate],
        zones: &[Zone::Peak, Zone::Highland, Zone::Ash],
        tiers: &[Tier::Isle, Tier::Stronghold],
        share: 0.06,
        tier: 3,
        yield_ore: 0.55,
        pieces: 6,
        exp: 20,
        color: 0x4a6aa8,
    },
    OreDef {
        ore: Ore::CopperVein,
        name: "Copper vein",
        item: Item::CopperOre,
        biomes: &[Biome::Arid, Biome::Tropical, Biome::Temperate, Biome::Volcanic],
        zones: &[Zone::Highland, Zone::Peak, Zone::Scrub],
        tiers: DEEP,
        share: 0.1,
        tier: 2,
        yield_ore: 0.6,
        pieces: 7,
        exp: 12,
        color: 0x4a9a7a,
    },
    OreDef {
        ore: Ore::TinSeam,
        name: "Tin seam",
        item: Item::TinOre,
        biomes: &[Biome::Boreal, Biome::Temperate, Biome::Volcanic],
        zones: &[Zone::Highland, Zone::Heath, Zone::Peak],
        tiers: DEEP,
        share: 0.1,
        tier: 2,
        yield_ore: 0.6,
        pieces: 6,
        exp: 12,
        color: 0x8a9098,
    },
];

/// The order rocks are tried against [`ORES`]: rarest first. Copper and tin came later and
/// go last (the hash salts by place in this list), so the veins laid before them never move:
/// they're found in the rock the older veins leave plain.
const LAY_ORDER: [Ore; 6] = [Ore::DeepLode, Ore::SulfurVent, Ore::SaltpeterCrust, Ore::IronVein, Ore::CopperVein, Ore::TinSeam];

impl Ore {
    #[inline]
    pub fn def(self) -> &'static OreDef {
        &ORES[self as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
}

/// Which rocks on the Deep islands are ore veins: by the island's country, the ground under
/// the rock and a hash of the rock (no dice), so nothing else in the world moves.
pub fn lay_veins(t: &Terrain) -> HashMap<usize, Ore> {
    let mut out = HashMap::new();
    for (pi, p) in t.props.iter().enumerate() {
        if !matches!(p.kind, PropKind::Rock) {
            continue;
        }
        let Some(ii) = p.island else { continue };
        let isl = &t.islands[ii];
        let zone = t.zone_at(p.pos);
        for (k, ore) in LAY_ORDER.into_iter().enumerate() {
            let d = ore.def();
            if !d.tiers.contains(&isl.kind) || !d.biomes.contains(&isl.biome) || !d.zones.contains(&zone) {
                continue;
            }
            if hash01(pi as i32, ii as i32, 0x0e5 + k as u32) < d.share {
                out.insert(pi, ore);
                break;
            }
        }
    }
    out
}

impl World {
    /// One swing of a pick at rock `prop`: stone, and with luck (better with Mining and a
    /// better pick) a lump of iron ore; an ore vein gives its own ore far more often.
    pub fn mine(&mut self, prop: usize) -> Result<String, String> {
        let pick = self.captain.pack.pick().ok_or("You need a pick to break rock: a wooden one is 2 branches and 2 grass twine [K]")?;
        let pd = pick_def(pick).expect("a pick in PICKS");
        let vein = self.land.veins.get(&prop).copied();
        if let Some(v) = vein {
            if pd.tier < v.def().tier {
                let need = PICKS.iter().rev().find(|p| p.tier >= v.def().tier).map(|p| p.thing.name().to_lowercase()).unwrap_or_else(|| "better pick".into());
                let a = if need.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
                return Err(format!("Your {} skids off the {}: it takes {} {} or better", pick.name().to_lowercase(), v.name().to_lowercase(), a, need));
            }
        }
        let lvl = self.captain.skills.level(Skill::Mining) as f32;
        let chance = pd.bite + 0.01 * lvl;
        let (item, ore_chance) = match vein {
            Some(v) => (v.def().item, (v.def().yield_ore + pd.vein_bonus + 0.005 * lvl).min(0.9)),
            // a pick that finds no ore (wood) never does, however good the miner
            None if pd.ore <= 0.0 => (Item::IronOre, 0.0),
            None => (Item::IronOre, (pd.ore + 0.01 * lvl).min(0.85)),
        };
        // decide what comes off before the swing, so a full pack costs no swing
        let ore = self.land.rng.chance(ore_chance);
        let got = if ore { Thing::Goods(item) } else { Thing::Stone };
        if let Some(why) = self.captain.pack.refuse(got) {
            return Err(why);
        }
        let now = self.tick;
        let (hit, spent) = self.land.mine(prop, now, chance);
        self.wear_tool(pick);
        if !hit {
            return Ok("Your pick rings off the rock".into());
        }
        self.captain.pack.add(got);
        let exp = if ore { vein.map(|v| v.def().exp).unwrap_or(8) } else { 3 };
        self.xp(Skill::Mining, exp);
        let what = if ore { format!("a lump of {}", item.name().to_lowercase()) } else { "a stone".into() };
        let rock = vein.map(|v| v.name().to_lowercase()).unwrap_or_else(|| "rock".into());
        Ok(if spent { format!("You break off {}. The {} is picked clean", what, rock) } else { format!("You break off {}", what) })
    }
}
