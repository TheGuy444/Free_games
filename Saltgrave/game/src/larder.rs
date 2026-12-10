//! Food goes off. Fish in the hold loses about 1% a minute (half the catch in about an hour
//! and ten minutes), packed rations keep for hours, and meat, berries and produce in your pack
//! spoil too. **Salt** keeps it: each salt in a hold, store or warehouse cures ten food, which
//! then spoils at a twentieth of the rate, and the salt wears away as it cures (one salt
//! keeping ten lasts about four hours). Salt is sold only by the salt merchant on the Crown stores' barter boards
//! (`economy::Board::stock_salt`).
//!
//! Spoilage runs once a minute over everything that's yours: your ships' holds (afloat and in
//! the hangar), hub storage, cove warehouses and the pack. Each store keeps the spoilage it has
//! built up short of a whole unit, so small stacks go off steadily rather than by the dice.

use crate::items::{Item, Spoiled};
use crate::ship::Faction;
use crate::world::{MsgKind, World};

/// Ticks between spoilage passes (a minute).
pub const SPOIL_EVERY: u64 = 100;
/// Don't tell the captain about rotten fish more than once in this many ticks.
const SPOIL_MSG_GAP: u64 = 600;

impl World {
    pub(crate) fn spoil_tick(&mut self) {
        if self.tick % SPOIL_EVERY != 0 {
            return;
        }
        let t = SPOIL_EVERY as u32;
        let pid = self.player;
        let mut aboard = Spoiled::default();
        for s in self.ships.iter_mut().filter(|s| s.alive && s.faction == Faction::Player) {
            let sp = s.hold.spoil(t);
            if s.id == pid {
                aboard = sp;
            }
        }
        for st in &mut self.captain.storage {
            st.spoil(t);
        }
        for h in &mut self.captain.hangar {
            h.hold.spoil(t);
        }
        for c in &mut self.coves {
            c.warehouse.spoil(t);
        }
        let pack = self.captain.pack.spoil(t);
        if self.tick < self.spoil_msg_at {
            return;
        }
        let mut parts: Vec<String> = aboard.lost.iter().map(|&(i, n)| format!("{} {}", n, i.name().to_lowercase())).collect();
        parts.extend(pack.iter().map(|&(th, n)| format!("{} {} in your pack", n, th.name().to_lowercase())));
        if parts.is_empty() {
            return;
        }
        self.spoil_msg_at = self.tick + SPOIL_MSG_GAP;
        let salted = self.player_ship().map(|s| s.hold.get(Item::Salt) > 0).unwrap_or(false);
        let hint = if salted { "" } else { ". Salt from a Crown store keeps food" };
        self.msg(format!("Spoiled: {}{}", parts.join(", "), hint), MsgKind::Warn);
    }
}
