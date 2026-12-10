//! Goods. There is no currency: every one of these is just a thing that exists in the world.

use crate::cove::Stock;
use crate::skills::Skill;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Item {
    Pine,
    Hardwood,
    Hemp,
    Cotton,
    Iron,
    Sugar,
    Rum,
    Rations,
    Fish,
    RoundShot,
    ChainShot,
    Grape,
    Powder,
    Cannon,
    // --- top-grade raw materials from the Deep
    Ironwood,
    DeepIron,
    Silk,
    // --- powder minerals
    Sulfur,
    Saltpeter,
    // --- worked ship's stores
    Rope,
    Canvas,
    Tar,
    /// Keeps food from spoiling. Sold only at the Crown stores (see `economy::SALT_LOT`).
    Salt,
    /// The kraken's head, hauled up from the salvage it leaves when it dies. The one thing the
    /// kraken bag can't be sewn without (see `gear::GEAR_RECIPES`).
    KrakenHead,
    /// Grain off the fields of your cove: the crew eat it, and the bakehouse turns it into rations.
    Grain,
    /// Prised out of an oyster on the seabed by a diver (see `diving.rs`). Light and precious.
    Pearl,
    // --- the forge (see `crafting.rs`)
    /// Broken out of rock with a pick: the Forge smelts it into iron.
    IronOre,
    /// Pine burnt down slow at the Forge: the fuel that smelts ore and makes steel.
    Charcoal,
    /// The Forge's alloy: iron and charcoal, worked hot. Plate armor is beaten from it.
    Steel,
    /// Broken out of a deep-vein lode with an iron pick or better: the Forge smelts it into
    /// deep-vein iron.
    DeepOre,
    // --- the iron pick's metals (see `mining::ORES`)
    /// Broken out of a copper vein with an iron pick or better: the Forge smelts it into copper.
    CopperOre,
    /// Smelted copper: sheathes hulls, and alloys with tin into bronze.
    Copper,
    /// Broken out of a tin seam with an iron pick or better: the Forge smelts it into tin.
    TinOre,
    Tin,
    /// Copper and tin, worked at the Forge: bronze armor, gun fittings, sheathing.
    Bronze,
    /// The great eye of a slain Cyclops (see `monsters::cyclops`): apothecaries and collectors
    /// pay well for it.
    CyclopsEye,
    /// A Megalodon's tooth, the size of a man's hand, from the salvage it leaves when it dies.
    /// Light and precious: a trader pays a great deal for one.
    MegalodonTooth,
}

/// Everything the game knows about one good. One row per item in [`ITEMS`].
#[derive(Clone, Copy, Debug)]
pub struct ItemDef {
    pub item: Item,
    /// Full name for menus and messages.
    pub name: &'static str,
    /// Short label for maps and tight UI.
    pub short: &'static str,
    /// Where a raw material can come from.
    pub grade: Grade,
    /// Icon tint for UI swatches.
    pub color: u32,
    /// Weight of one unit: what it takes of a ship's haul (`HullSpec::hold`) or of what you
    /// can carry on foot (`forage::CARRY`). Timber and metal are heavy, cloth and food light.
    pub weight: u32,
    /// The share of a stack that spoils each tick, if it's food that goes off.
    pub spoil: Option<f32>,
    /// What an NPC trader in this region privately thinks a unit is worth. Never shown to the
    /// player: the board shows no price in any unit.
    pub npc_value: f32,
    /// Whether NPC traders deal in it on the barter board's random offers.
    pub barter: bool,
    /// The bay it's stacked in at a cove's yard (`None`: it isn't stacked there).
    pub bay: Option<Stock>,
    /// The skill a captain's work party trains taking it off an island's deposits (and that
    /// sets how fast they work it): timber is logging, ore and minerals mining, the rest farming.
    pub gathered_by: Skill,
}

/// The item registry, in display order: timber, fibre, metal, minerals, food, ship's stores,
/// ordnance. To add a good: add a variant to [`Item`] and one row here. Everything else
/// (`ALL_ITEMS`, `BARTER_ITEMS`, `ITEM_COUNT`, the lookups on `Item`) follows from this table.
pub const ITEMS: [ItemDef; ITEM_COUNT] = [
    ItemDef {
        item: Item::Pine,
        bay: Some(Stock::Timber),
        gathered_by: Skill::Logging,
        name: "Pine timber",
        short: "Pine",
        grade: Grade::Starter,
        color: 0xc9a46a,
        weight: 3,
        spoil: None,
        npc_value: 2.0,
        barter: true,
    },
    ItemDef {
        item: Item::Hardwood,
        bay: Some(Stock::Timber),
        gathered_by: Skill::Logging,
        name: "Hardwood",
        short: "Hardwood",
        grade: Grade::Deep,
        color: 0x8a5a33,
        weight: 4,
        spoil: None,
        npc_value: 5.0,
        barter: true,
    },
    ItemDef {
        item: Item::Ironwood,
        bay: Some(Stock::Timber),
        gathered_by: Skill::Logging,
        name: "Ironwood",
        short: "Ironwood",
        grade: Grade::Rare,
        color: 0x4a2f22,
        weight: 5,
        spoil: None,
        npc_value: 14.0,
        barter: true,
    },
    // Vell's starter good: cheap here
    ItemDef {
        item: Item::Hemp,
        name: "Hemp",
        short: "Hemp",
        grade: Grade::Starter,
        color: 0xa8b060,
        weight: 1,
        spoil: None,
        npc_value: 1.5,
        barter: true,
        bay: Some(Stock::Cordage),
        gathered_by: Skill::Farming,
    },
    ItemDef {
        item: Item::Cotton,
        bay: Some(Stock::Sailcloth),
        gathered_by: Skill::Farming,
        name: "Cotton",
        short: "Cotton",
        grade: Grade::Starter,
        color: 0xf0eee0,
        weight: 1,
        spoil: None,
        npc_value: 3.0,
        barter: true,
    },
    ItemDef {
        item: Item::Silk,
        bay: Some(Stock::Sailcloth),
        gathered_by: Skill::Farming,
        name: "Silk canvas",
        short: "Silk",
        grade: Grade::Rare,
        color: 0xf4e6f0,
        weight: 1,
        spoil: None,
        npc_value: 18.0,
        barter: true,
    },
    // Cindermark's iron sand; deep veins yield far more
    ItemDef {
        item: Item::Iron,
        name: "Iron",
        short: "Iron",
        grade: Grade::Starter,
        color: 0x8a8f98,
        weight: 4,
        spoil: None,
        npc_value: 6.0,
        barter: true,
        bay: Some(Stock::Ironwork),
        gathered_by: Skill::Mining,
    },
    ItemDef {
        item: Item::DeepIron,
        bay: Some(Stock::Ironwork),
        gathered_by: Skill::Mining,
        name: "Deep-vein iron",
        short: "Deep iron",
        grade: Grade::Rare,
        color: 0x5a6a88,
        weight: 5,
        spoil: None,
        npc_value: 16.0,
        barter: true,
    },
    ItemDef {
        item: Item::Sulfur,
        name: "Sulfur",
        short: "Sulfur",
        grade: Grade::Deep,
        color: 0xe8d84a,
        weight: 2,
        spoil: None,
        npc_value: 3.5,
        barter: true,
        bay: Some(Stock::Powder),
        gathered_by: Skill::Mining,
    },
    ItemDef {
        item: Item::Saltpeter,
        bay: Some(Stock::Powder),
        gathered_by: Skill::Mining,
        name: "Saltpeter",
        short: "Saltpeter",
        grade: Grade::Deep,
        color: 0xe8e8e0,
        weight: 2,
        spoil: None,
        npc_value: 3.5,
        barter: true,
    },
    ItemDef {
        item: Item::Sugar,
        bay: Some(Stock::Victuals),
        gathered_by: Skill::Farming,
        name: "Sugar cane",
        short: "Cane",
        grade: Grade::Starter,
        color: 0x9fd36a,
        weight: 1,
        spoil: None,
        npc_value: 3.0,
        barter: true,
    },
    // grown on your own fields, never mined or gathered; seed grain is sold at the Crown general store
    ItemDef {
        item: Item::Grain,
        name: "Grain",
        short: "Grain",
        grade: Grade::Worked,
        color: 0xe0c060,
        weight: 1,
        spoil: None,
        npc_value: 2.0,
        barter: false,
        bay: Some(Stock::Victuals),
        gathered_by: Skill::Farming,
    },
    ItemDef {
        item: Item::Fish,
        bay: Some(Stock::Victuals),
        gathered_by: Skill::Farming,
        name: "Fish",
        short: "Fish",
        grade: Grade::Starter,
        color: 0x7fb6d6,
        weight: 1,
        spoil: Some(FISH_SPOIL),
        npc_value: 1.6,
        barter: true,
    },
    ItemDef {
        item: Item::Rations,
        bay: Some(Stock::Victuals),
        gathered_by: Skill::Farming,
        name: "Rations",
        short: "Rations",
        grade: Grade::Worked,
        color: 0xd9b77a,
        weight: 1,
        spoil: Some(RATIONS_SPOIL),
        npc_value: 3.0,
        barter: true,
    },
    // only the Crown's own salt merchant sells it (`economy::Board::stock_salt`)
    ItemDef {
        item: Item::Salt,
        name: "Salt",
        short: "Salt",
        grade: Grade::Worked,
        color: 0xf6f4ee,
        weight: 1,
        spoil: None,
        npc_value: 2.5,
        barter: false,
        bay: Some(Stock::Victuals),
        gathered_by: Skill::Farming,
    },
    ItemDef {
        item: Item::Rum,
        name: "Rum",
        short: "Rum",
        grade: Grade::Worked,
        color: 0xb5651d,
        weight: 2,
        spoil: None,
        npc_value: 8.0,
        barter: true,
        bay: Some(Stock::Victuals),
        gathered_by: Skill::Farming,
    },
    ItemDef {
        item: Item::Rope,
        name: "Rope",
        short: "Rope",
        grade: Grade::Worked,
        color: 0xc8a870,
        weight: 2,
        spoil: None,
        npc_value: 4.0,
        barter: true,
        bay: Some(Stock::Cordage),
        gathered_by: Skill::Farming,
    },
    ItemDef {
        item: Item::Canvas,
        bay: Some(Stock::Sailcloth),
        gathered_by: Skill::Farming,
        name: "Sailcloth",
        short: "Sailcloth",
        grade: Grade::Worked,
        color: 0xe8e0c8,
        weight: 2,
        spoil: None,
        npc_value: 6.0,
        barter: true,
    },
    ItemDef {
        item: Item::Tar,
        name: "Pine tar",
        short: "Tar",
        grade: Grade::Worked,
        color: 0x1e1a14,
        weight: 2,
        spoil: None,
        npc_value: 3.0,
        barter: true,
        bay: Some(Stock::Tar),
        gathered_by: Skill::Farming,
    },
    ItemDef {
        item: Item::Powder,
        bay: Some(Stock::Powder),
        gathered_by: Skill::Farming,
        name: "Powder",
        short: "Powder",
        grade: Grade::Worked,
        color: 0x2a2a2a,
        weight: 1,
        spoil: None,
        npc_value: 2.2,
        barter: true,
    },
    ItemDef {
        item: Item::RoundShot,
        bay: Some(Stock::Ironwork),
        gathered_by: Skill::Farming,
        name: "Round shot",
        short: "Round",
        grade: Grade::Worked,
        color: 0x3a3a3a,
        weight: 1,
        spoil: None,
        npc_value: 1.4,
        barter: true,
    },
    ItemDef {
        item: Item::ChainShot,
        bay: Some(Stock::Ironwork),
        gathered_by: Skill::Farming,
        name: "Chain shot",
        short: "Chain",
        grade: Grade::Worked,
        color: 0x5a5f66,
        weight: 1,
        spoil: None,
        npc_value: 2.4,
        barter: true,
    },
    ItemDef {
        item: Item::Grape,
        bay: Some(Stock::Ironwork),
        gathered_by: Skill::Farming,
        name: "Grapeshot",
        short: "Grape",
        grade: Grade::Worked,
        color: 0x6a6a5a,
        weight: 1,
        spoil: None,
        npc_value: 1.4,
        barter: true,
    },
    ItemDef {
        item: Item::Cannon,
        bay: Some(Stock::Ironwork),
        gathered_by: Skill::Farming,
        name: "Cannon",
        short: "Cannon",
        grade: Grade::Worked,
        color: 0x23262b,
        weight: 10,
        spoil: None,
        npc_value: 55.0,
        barter: true,
    },
    // comes from the kraken, not a deposit, and nobody sells it
    ItemDef {
        item: Item::KrakenHead,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Kraken head",
        short: "Kraken hd",
        grade: Grade::Worked,
        color: 0xc89aa8,
        weight: 10,
        spoil: None,
        npc_value: 150.0,
        barter: false,
    },
    // only a diver finds them (oysters on the seabed, not a deposit), and nobody sells them
    ItemDef {
        item: Item::IronOre,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Iron ore",
        short: "Ore",
        grade: Grade::Starter,
        color: 0x7a5a48,
        weight: 3,
        spoil: None,
        npc_value: 2.5,
        barter: false,
    },
    // only in the lodes on the big Isles and Strongholds (`mining::ORES`); ore is heavier than
    // the metal it smelts to
    ItemDef {
        item: Item::DeepOre,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Deep-vein ore",
        short: "Deep ore",
        grade: Grade::Rare,
        color: 0x4a5a78,
        weight: 6,
        spoil: None,
        npc_value: 6.0,
        barter: false,
    },
    ItemDef {
        item: Item::Charcoal,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Charcoal",
        short: "Charcoal",
        grade: Grade::Worked,
        color: 0x2e2a28,
        weight: 1,
        spoil: None,
        npc_value: 1.5,
        barter: false,
    },
    // copper and tin veins want an iron pick (`mining::ORES`); like iron ore, too heavy to
    // shoulder. The metals are smelted at the Forge, so they're worked goods, not deposits
    ItemDef {
        item: Item::CopperOre,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Copper ore",
        short: "Cu ore",
        grade: Grade::Deep,
        color: 0x6a8a5a,
        weight: 3,
        spoil: None,
        npc_value: 3.0,
        barter: false,
    },
    ItemDef {
        item: Item::Copper,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Copper",
        short: "Copper",
        grade: Grade::Worked,
        color: 0xc87a4a,
        weight: 4,
        spoil: None,
        npc_value: 7.0,
        barter: true,
    },
    ItemDef {
        item: Item::TinOre,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Tin ore",
        short: "Tin ore",
        grade: Grade::Deep,
        color: 0x5a5650,
        weight: 3,
        spoil: None,
        npc_value: 3.0,
        barter: false,
    },
    ItemDef {
        item: Item::Tin,
        name: "Tin",
        short: "Tin",
        grade: Grade::Worked,
        color: 0xc8ccc4,
        weight: 3,
        spoil: None,
        npc_value: 7.0,
        barter: true,
        bay: None,
        gathered_by: Skill::Farming,
    },
    ItemDef {
        item: Item::Bronze,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Bronze",
        short: "Bronze",
        grade: Grade::Worked,
        color: 0xb08a3a,
        weight: 4,
        spoil: None,
        npc_value: 12.0,
        barter: false,
    },
    ItemDef {
        item: Item::Steel,
        name: "Steel",
        short: "Steel",
        grade: Grade::Worked,
        color: 0xb4bcc8,
        weight: 4,
        spoil: None,
        npc_value: 14.0,
        barter: false,
        bay: Some(Stock::Ironwork),
        gathered_by: Skill::Farming,
    },
    ItemDef {
        item: Item::Pearl,
        name: "Pearl",
        short: "Pearl",
        grade: Grade::Worked,
        color: 0xf2eee6,
        weight: 0,
        spoil: None,
        npc_value: 40.0,
        barter: false,
        bay: None,
        gathered_by: Skill::Farming,
    },
    ItemDef {
        item: Item::CyclopsEye,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Cyclops eye",
        short: "Eye",
        grade: Grade::Worked,
        color: 0xe8e0a0,
        weight: 1,
        spoil: None,
        npc_value: 120.0,
        barter: false,
    },
    // only the Megalodon's carcass gives them up, and nobody sells them
    ItemDef {
        item: Item::MegalodonTooth,
        bay: None,
        gathered_by: Skill::Farming,
        name: "Megalodon tooth",
        short: "Meg tooth",
        grade: Grade::Worked,
        color: 0xf0ead8,
        weight: 1,
        spoil: None,
        npc_value: 200.0,
        barter: false,
    },
];

pub const ITEM_COUNT: usize = 37;

/// Every good, in display order (the order of [`ITEMS`]).
pub const ALL_ITEMS: [Item; ITEM_COUNT] = {
    let mut out = [Item::Pine; ITEM_COUNT];
    let mut k = 0;
    while k < ITEM_COUNT {
        out[k] = ITEMS[k].item;
        k += 1;
    }
    out
};

/// For each `Item as usize`, its row in [`ITEMS`]. Built at compile time; building it fails
/// to compile if an item is missing from the table or listed twice.
const ROW: [u8; ITEM_COUNT] = {
    let mut row = [u8::MAX; ITEM_COUNT];
    let mut k = 0;
    while k < ITEM_COUNT {
        let i = ITEMS[k].item as usize;
        assert!(row[i] == u8::MAX, "an item is listed twice in ITEMS");
        row[i] = k as u8;
        k += 1;
    }
    row
};

const BARTER_COUNT: usize = {
    let mut n = 0;
    let mut k = 0;
    while k < ITEM_COUNT {
        if ITEMS[k].barter {
            n += 1;
        }
        k += 1;
    }
    n
};

/// The goods NPC traders deal in on the barter board's random offers (rows of [`ITEMS`] with
/// `barter`): everything but salt, which only the Crown's own salt merchant sells
/// (`economy::Board::stock_salt`), grain, which comes off your own fields, and the kraken's
/// head, which nobody sells.
pub const BARTER_ITEMS: [Item; BARTER_COUNT] = {
    let mut out = [Item::Pine; BARTER_COUNT];
    let mut n = 0;
    let mut k = 0;
    while k < ITEM_COUNT {
        if ITEMS[k].barter {
            out[n] = ITEMS[k].item;
            n += 1;
        }
        k += 1;
    }
    out
};

/// Food spoils: the share of a stack lost each tick (0.6 s), and how far salt slows it.
/// Fish loses about 1% a minute (half a catch in about an hour and ten minutes, three days at
/// sea); packed rations a fifth of a percent (half in about six hours). Salted, both go off at
/// a twentieth of that: salted fish keeps the best part of a day. (Fish was 5% a minute, half
/// a catch in a quarter of an hour, which ran a hold dry before you could sail it home.)
pub const FISH_SPOIL: f32 = 0.0001;
pub const RATIONS_SPOIL: f32 = 0.00002;
/// Salted food spoils at this fraction of the usual rate.
pub const SALTED: f32 = 0.05;
/// One salt keeps this much food.
pub const SALT_KEEPS: u32 = 10;
/// Salt is used up as it cures: per unit of food it's keeping, per tick (one salt keeping a
/// full ten lasts about four hours).
pub const SALT_WEAR: f32 = 1.0 / (SALT_KEEPS as f32 * 24000.0);

/// What spoiled in a store, for messages.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spoiled {
    pub lost: Vec<(Item, u32)>,
    pub salt_used: u32,
}

/// Where a raw material can come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    /// Crown starter islands (and the Deep).
    Starter,
    /// Anywhere in the Deep.
    Deep,
    /// Rich Isles, Strongholds and the outer Wilds only.
    Rare,
    /// Made, not found.
    Worked,
}

impl Item {
    /// This good's row in the item registry.
    #[inline]
    pub fn def(self) -> &'static ItemDef {
        &ITEMS[ROW[self as usize] as usize]
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
    /// Short label for maps.
    pub fn short(self) -> &'static str {
        self.def().short
    }
    pub fn grade(self) -> Grade {
        self.def().grade
    }
    /// Icon tint for UI swatches.
    pub fn color(self) -> u32 {
        self.def().color
    }
    /// Weight of one unit (see [`ItemDef::weight`]).
    pub fn weight(self) -> u32 {
        self.def().weight
    }
    /// The share of a stack that spoils each tick, if it's food that goes off.
    pub fn spoil_rate(self) -> Option<f32> {
        self.def().spoil
    }
    /// What an NPC trader in this region privately thinks a unit is worth.
    /// Never shown to the player: the board shows no price in any unit.
    pub fn npc_value(self) -> f32 {
        self.def().npc_value
    }
}

/// A store of goods: counts, and the spoilage each stack has built up short of a whole unit.
#[derive(Clone, Debug)]
pub struct Inv(pub [u32; ITEM_COUNT], pub [f32; ITEM_COUNT]);

// by hand: the std derive stops at arrays of 32
impl Default for Inv {
    fn default() -> Inv {
        Inv::new()
    }
}

/// Two stores are the same if they hold the same goods (part-spoiled food doesn't count).
impl PartialEq for Inv {
    fn eq(&self, o: &Inv) -> bool {
        self.0 == o.0
    }
}

impl Inv {
    pub fn new() -> Inv {
        Inv([0; ITEM_COUNT], [0.0; ITEM_COUNT])
    }
    pub fn with(items: &[(Item, u32)]) -> Inv {
        let mut i = Inv::new();
        for &(it, n) in items {
            i.add(it, n);
        }
        i
    }
    #[inline]
    pub fn get(&self, i: Item) -> u32 {
        self.0[i as usize]
    }
    pub fn add(&mut self, i: Item, n: u32) {
        self.0[i as usize] += n;
    }
    /// Remove up to n; returns how many were removed.
    pub fn take(&mut self, i: Item, n: u32) -> u32 {
        let t = self.0[i as usize].min(n);
        self.0[i as usize] -= t;
        t
    }
    pub fn has(&self, i: Item, n: u32) -> bool {
        self.get(i) >= n
    }
    pub fn has_all(&self, cost: &[(Item, u32)]) -> bool {
        cost.iter().all(|&(i, n)| self.has(i, n))
    }
    pub fn pay(&mut self, cost: &[(Item, u32)]) -> bool {
        if !self.has_all(cost) {
            return false;
        }
        for &(i, n) in cost {
            self.take(i, n);
        }
        true
    }
    /// Total weight of what's in here.
    pub fn load(&self) -> u32 {
        ALL_ITEMS.iter().map(|&i| self.get(i) * i.weight()).sum()
    }
    /// How much food the salt in here can keep.
    pub fn salt_cover(&self) -> u32 {
        self.get(Item::Salt) * SALT_KEEPS
    }
    /// Let `ticks` pass: food spoils (slowly where there's salt for it) and the salt wears.
    pub fn spoil(&mut self, ticks: u32) -> Spoiled {
        let t = ticks as f32;
        let food: u32 = ALL_ITEMS.iter().filter(|i| i.spoil_rate().is_some()).map(|&i| self.get(i)).sum();
        let mut out = Spoiled::default();
        if food == 0 {
            return out;
        }
        let kept = self.salt_cover().min(food);
        let salted = kept as f32 / food as f32;
        let slow = (1.0 - salted) + salted * SALTED;
        for i in ALL_ITEMS {
            let Some(rate) = i.spoil_rate() else { continue };
            let n = self.get(i);
            if n == 0 {
                self.1[i as usize] = 0.0;
                continue;
            }
            let acc = &mut self.1[i as usize];
            *acc += n as f32 * rate * slow * t;
            let lost = (acc.floor() as u32).min(n);
            *acc -= lost as f32;
            if lost > 0 {
                self.0[i as usize] -= lost;
                out.lost.push((i, lost));
            }
        }
        if kept > 0 {
            let have = self.get(Item::Salt);
            let acc = &mut self.1[Item::Salt as usize];
            *acc += kept as f32 * SALT_WEAR * t;
            let used = (acc.floor() as u32).min(have);
            *acc -= used as f32;
            self.0[Item::Salt as usize] -= used;
            out.salt_used = used;
        }
        out
    }
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&n| n == 0)
    }
    pub fn iter(&self) -> impl Iterator<Item = (Item, u32)> + '_ {
        ALL_ITEMS.iter().map(move |&i| (i, self.get(i))).filter(|&(_, n)| n > 0)
    }
    pub fn merge(&mut self, o: &Inv) {
        for k in 0..ITEM_COUNT {
            self.0[k] += o.0[k];
        }
    }
    pub fn value(&self) -> f32 {
        self.iter().map(|(i, n)| i.npc_value() * n as f32).sum()
    }
}

/// Compact cost line for tight UI: "50 Hardwood 10 Iron 20 Rope".
pub fn cost_short(cost: &[(Item, u32)]) -> String {
    cost.iter().map(|&(i, n)| format!("{} {}", n, i.short())).collect::<Vec<_>>().join("  ")
}

pub fn cost_str(cost: &[(Item, u32)]) -> String {
    cost.iter().map(|&(i, n)| format!("{} {}", n, i.name())).collect::<Vec<_>>().join(", ")
}
