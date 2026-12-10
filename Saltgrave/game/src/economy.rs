//! The Crown barter board: item-for-item offers in escrow, exact matches only,
//! about 1% tax in kind on each side, trade history by item pair. No prices, ever.

use crate::items::{Inv, Item, BARTER_ITEMS};
use sg_engine::Rng;

pub const TAX: f32 = 0.01;
pub const MAX_NPC_OFFERS: usize = 14;
/// The Crown salt merchant: salt is sold nowhere else. He always has an offer up for fish and
/// one for the hub's own starter good, this many salt to a lot.
pub const SALT_MERCHANT: &str = "Odo Saltmarsh, salter";
pub const SALT_LOT: u32 = 2;
const SALT_LOTS: u32 = 10;

#[derive(Clone, Debug, PartialEq)]
pub enum Poster {
    Npc(String),
    Player,
}

#[derive(Clone, Debug)]
pub struct Offer {
    pub id: u32,
    pub poster: Poster,
    /// The poster gives `give_lot` of `give` per lot ...
    pub give: Item,
    pub give_lot: u32,
    /// ... and wants `want_lot` of `want` per lot.
    pub want: Item,
    pub want_lot: u32,
    pub lots: u32,
    pub expires: u64,
}

impl Offer {
    pub fn is_salt_merchant(&self) -> bool {
        matches!(&self.poster, Poster::Npc(n) if n == SALT_MERCHANT)
    }
}

#[derive(Clone, Debug)]
pub struct Trade {
    pub a: Item,
    pub a_qty: u32,
    pub b: Item,
    pub b_qty: u32,
    pub tick: u64,
}

pub struct FillResult {
    pub received: u32,
    pub received_item: Item,
    pub paid: u32,
    pub paid_item: Item,
    pub tax_taken: u32,
}

#[derive(Default)]
pub struct Board {
    pub offers: Vec<Offer>,
    pub history: Vec<Trade>,
    pub(crate) next_id: u32,
    /// Everything the Crown has kept as tax, in kind. A pure item sink.
    pub crown_tax: Inv,
    /// This hub's starter goods: plentiful here, so NPC traders value them low. Goods differ
    /// in value between hubs, which is what makes hauling between them pay.
    pub local: Vec<Item>,
}

const TRADERS: [&str; 12] = [
    "Mags Ferrow",
    "Old Tobiah",
    "Isolde Wren",
    "Brannock",
    "Pell the Cooper",
    "Hesper Vane",
    "Odo Saltmarsh",
    "Captain Lusk",
    "Wynn Tallow",
    "Sister Coral",
    "Jory Hatch",
    "Ansel of Aldmere",
];

/// Find a small-integer ratio a:b with a/b close to `r`.
fn small_ratio(r: f32) -> (u32, u32) {
    let mut best = (1, 1);
    let mut be = f32::MAX;
    for b in 1..=12u32 {
        let a = (r * b as f32).round().max(1.0) as u32;
        if a > 60 {
            continue;
        }
        let e = ((a as f32 / b as f32) - r).abs() / r;
        if e < be - 0.01 {
            be = e;
            best = (a, b);
        }
    }
    best
}

impl Board {
    /// What an NPC trader at this hub privately thinks a unit is worth (never shown).
    pub fn value(&self, i: Item) -> f32 {
        if self.local.contains(&i) {
            i.npc_value() * 0.55
        } else if matches!(i, Item::Pine | Item::Hemp | Item::Cotton | Item::Sugar) {
            i.npc_value() * 1.2 // another Crown's starter good: shipped in
        } else {
            i.npc_value()
        }
    }

    pub fn new(rng: &mut Rng, local: &[Item]) -> Board {
        let mut b = Board { local: local.to_vec(), ..Board::default() };
        for _ in 0..10 {
            b.spawn_npc_offer(rng, 0);
        }
        // Seed some history so the board isn't blank on day one.
        for k in 0..30 {
            let (give, want) = Board::random_pair(rng);
            let r = b.value(want) / b.value(give) * rng.range_f(0.85, 1.15);
            let (a, bq) = small_ratio(r);
            let lots = rng.range_i(1, 4) as u32;
            b.history.push(Trade { a: give, a_qty: a * lots, b: want, b_qty: bq * lots, tick: k * 3 });
        }
        b.stock_salt(0);
        b
    }

    /// What the salt merchant takes for salt here: fish, and the hub's own starter good.
    pub fn salt_wants(&self) -> Vec<Item> {
        let mut v = vec![Item::Fish];
        if let Some(&l) = self.local.first() {
            if l != Item::Fish {
                v.push(l);
            }
        }
        v
    }

    /// Keep the salt merchant's offers on the board (no dice: it doesn't touch the world's rolls).
    pub fn stock_salt(&mut self, now: u64) {
        for want in self.salt_wants() {
            let up = self.offers.iter().any(|o| o.is_salt_merchant() && o.want == want);
            if up {
                continue;
            }
            // a fair-ish price: salt per lot fixed, the want rounded to whole units
            let want_lot = ((self.value(Item::Salt) * SALT_LOT as f32 * 1.1) / self.value(want)).round().max(1.0) as u32;
            self.next_id += 1;
            self.offers.push(Offer {
                id: self.next_id,
                poster: Poster::Npc(SALT_MERCHANT.into()),
                give: Item::Salt,
                give_lot: SALT_LOT,
                want,
                want_lot,
                lots: SALT_LOTS,
                expires: now + 1200,
            });
        }
    }

    fn random_pair(rng: &mut Rng) -> (Item, Item) {
        loop {
            let a = *rng.pick(&BARTER_ITEMS);
            let b = *rng.pick(&BARTER_ITEMS);
            if a != b {
                return (a, b);
            }
        }
    }

    pub fn spawn_npc_offer(&mut self, rng: &mut Rng, now: u64) {
        // Traders mostly want war goods and rum, and offer raw materials.
        let (give, want) = Board::random_pair(rng);
        let margin = rng.range_f(0.82, 1.08); // what fraction of fair the NPC gives
        let r = self.value(want) / self.value(give) * margin; // give units per want unit
        let (give_lot, want_lot) = small_ratio(r);
        let lots = rng.range_i(2, 8) as u32;
        let name = rng.pick(&TRADERS).to_string();
        self.next_id += 1;
        self.offers.push(Offer {
            id: self.next_id,
            poster: Poster::Npc(name),
            give,
            give_lot,
            want,
            want_lot,
            lots,
            expires: now + rng.range_i(400, 1400) as u64,
        });
    }

    /// Post an offer from the player's storage. Goods go into escrow immediately.
    pub fn post(&mut self, storage: &mut Inv, give: Item, give_lot: u32, want: Item, want_lot: u32, lots: u32, now: u64) -> Result<(), &'static str> {
        if give == want {
            return Err("Give and want must differ");
        }
        if give_lot == 0 || want_lot == 0 || lots == 0 {
            return Err("Quantities must be above zero");
        }
        if storage.get(give) < give_lot * lots {
            return Err("Not enough in hub storage to escrow");
        }
        storage.take(give, give_lot * lots);
        self.next_id += 1;
        self.offers.push(Offer { id: self.next_id, poster: Poster::Player, give, give_lot, want, want_lot, lots, expires: now + 100_000 });
        Ok(())
    }

    /// Cancel a player offer; escrow returns to storage.
    pub fn cancel(&mut self, id: u32, storage: &mut Inv) -> bool {
        if let Some(i) = self.offers.iter().position(|o| o.id == id && o.poster == Poster::Player) {
            let o = self.offers.remove(i);
            storage.add(o.give, o.give_lot * o.lots);
            return true;
        }
        false
    }

    /// The player fills `lots` lots of someone else's offer, paying from storage.
    pub fn fill(&mut self, id: u32, lots: u32, storage: &mut Inv, rng: &mut Rng, now: u64) -> Result<FillResult, &'static str> {
        let i = self.offers.iter().position(|o| o.id == id).ok_or("Offer gone")?;
        if self.offers[i].poster == Poster::Player {
            return Err("That's your own offer");
        }
        let o = &self.offers[i];
        let affordable = storage.get(o.want) / o.want_lot;
        let lots = lots.min(o.lots).min(affordable);
        if lots == 0 {
            return Err("You don't have what they want in hub storage");
        }
        let pay = o.want_lot * lots;
        let get = o.give_lot * lots;
        let (give, want) = (o.give, o.want);
        // Tax in kind, both sides, rounded randomly (fair on average).
        let tax_you = rng.round_stochastic(get as f32 * TAX);
        let tax_them = rng.round_stochastic(pay as f32 * TAX);
        storage.take(want, pay);
        storage.add(give, get - tax_you);
        self.crown_tax.add(give, tax_you);
        self.crown_tax.add(want, tax_them);
        self.history.push(Trade { a: give, a_qty: get, b: want, b_qty: pay, tick: now });
        let o = &mut self.offers[i];
        o.lots -= lots;
        if o.lots == 0 {
            self.offers.remove(i);
        }
        Ok(FillResult { received: get - tax_you, received_item: give, paid: pay, paid_item: want, tax_taken: tax_you })
    }

    /// NPC activity: expire and post offers, and fill the player's offers when the ratio suits them.
    /// Returns messages for the player.
    pub fn tick(&mut self, rng: &mut Rng, now: u64, storage: &mut Inv) -> Vec<String> {
        let mut msgs = Vec::new();
        self.offers.retain(|o| o.poster == Poster::Player || o.expires > now);
        self.stock_salt(now);
        let npc_count = self.offers.iter().filter(|o| o.poster != Poster::Player && !o.is_salt_merchant()).count();
        if npc_count < MAX_NPC_OFFERS && rng.chance(0.08) {
            self.spawn_npc_offer(rng, now);
        }
        // Background NPC-to-NPC trades keep history moving.
        if rng.chance(0.03) {
            let (a, b) = Board::random_pair(rng);
            let r = self.value(b) / self.value(a) * rng.range_f(0.85, 1.15);
            let (aq, bq) = small_ratio(r);
            self.history.push(Trade { a, a_qty: aq, b, b_qty: bq, tick: now });
        }
        // Someone may take the player's offers.
        let mut k = 0;
        while k < self.offers.len() {
            let o = &self.offers[k];
            if o.poster == Poster::Player && rng.chance(0.05) {
                // An NPC receives o.give and pays o.want. They accept if it's at least ~fair to them.
                let value_in = self.value(o.give) * o.give_lot as f32;
                let value_out = self.value(o.want) * o.want_lot as f32;
                let appetite = value_in / value_out;
                if appetite >= rng.range_f(0.9, 1.05) {
                    let lots = rng.range_i(1, o.lots as i32) as u32;
                    let get = o.want_lot * lots;
                    let tax = rng.round_stochastic(get as f32 * TAX);
                    storage.add(o.want, get - tax);
                    self.crown_tax.add(o.want, tax);
                    self.history.push(Trade { a: o.give, a_qty: o.give_lot * lots, b: o.want, b_qty: get, tick: now });
                    msgs.push(format!("Board: a trader took {} lot(s) — {} {} in storage", lots, get - tax, o.want.name()));
                    let o = &mut self.offers[k];
                    o.lots -= lots;
                    if o.lots == 0 {
                        self.offers.remove(k);
                        continue;
                    }
                }
            }
            k += 1;
        }
        if self.history.len() > 400 {
            self.history.drain(0..100);
        }
        msgs
    }

    /// Recent trades for an item pair (either direction), newest first.
    pub fn history_for(&self, a: Item, b: Item, n: usize) -> Vec<&Trade> {
        self.history.iter().rev().filter(|t| (t.a == a && t.b == b) || (t.a == b && t.b == a)).take(n).collect()
    }
}
