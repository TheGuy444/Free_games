# Balance notes (parked)

A balance pass over everything up to #29, run headless from a Cutter at the Crown up to a
Frigate (the top hull of the third yard tier: Crown, Islet, Isle). These notes list each issue,
the numbers behind it, the change proposed, and where it lives in the code. **None of the
changes are applied on `main`.** They're built and tested on the `balance-pass` branch, parked
until more features are in, when the pass will be rerun.

Line numbers are as of `main` at #30.

## How to measure

`game/examples/progresslab.rs` (on the `balance-pass` branch) runs each check against the real
`World`: `cargo run --release --example progresslab -- <section>`, where section is `xp`,
`census`, `market`, `speed`, `kraken`, `kraken_fleet`, `serpent`, `cyclops`, `duel` or `bands`.
Times below are game minutes (100 ticks of 0.6 s). Map seed 7.

## The issues, most important first

### 1. Your own Forge and Tannery can't be built in normal play (done)

A station of your own only reads the pack. Nothing puts ship's goods in the pack away from a
hub: crafting at a hub sends goods to storage, and rowing aboard or walking into the store
empties every good out of the pack. The Forge costs 1 iron and the Tannery 2 rope, so neither
can go up. Everything behind them is blocked too: cannon for the Sloop and up, steel, bronze, the
kraken bag, fur and scale armor, the Cyclops-eye headdress. The tests pass because they put the
iron in the pack directly. This is also the known "stations away from the Crown only draw from
the pack" issue.

Where:
- `game/src/gear.rs:170` `gear_have`: counts stores only at a hub
- `game/src/crafting.rs:945` `craft_refuse` and `:1030` `make_craft`: pay and deliver (`:1050` sends goods to hub storage only)
- `game/src/crafting.rs:488` (Tannery), `:500` (Forge), `:742` (Found a cannon) costs
- `game/src/forage.rs:358` `unload_goods`, called from `game/src/game/on_foot.rs:296` and `:610`
- `game/src/game/screens.rs:635` craft menu counts

Proposed: at a station of your own, ship's goods also come from the hold of the ship you rowed
ashore from and, on your cove's island, from the cove warehouse (first). Goods made on your
cove's island go into the warehouse.

Done as proposed (`World::craft_stores`). Ship's goods made ashore elsewhere go to the anchored
hold, or the pack when she's full. Tests: `game/tests/crafting.rs`, the `ashore_*` and
`a_forge_of_your_own_*` tests, put nothing in the pack but stones and twine.

### 2. The barter board sells every Deep and capped good (kept by design)

Traders fill a player offer with a 5% chance a tick whenever it's about fair, in any barterable
good. At Vell, with cotton posted at 1.05x fair, 10 of each wanted:

| Wanted | Cotton each | Filled after 1 min | After 5 min |
|---|---|---|---|
| Cannon | 17 | 9 | 10 |
| Ironwood | 5 | 8 | 10 |
| Hardwood | 2 | 10 | 10 |
| Iron | 2 | 10+ | 10+ |
| Deep-vein iron | 5 | 2 | 9 |
| Silk canvas | 6 | 1 | 9 |
| Copper | 3 | 2 | 6 |

A Frigate plus an Isle claim is about 490 cotton: 40 to 60 minutes of crew gathering at the
Crown, with no pick, Forge or Deep. That gets around the Crown cap (#27) and the ore ladder
(#23, #24).

Where:
- `game/src/economy.rs:276` player offers filled for any good
- `game/src/economy.rs:182` trader offer lot sizes (2 to 8 of anything)
- `game/src/items.rs` `ITEMS`: the `barter` flag on each row

Proposed: traders fill your offers only in Crown stock (starter goods plus rope, sailcloth,
tar, powder, rum, rations, shot, salt, fish). Deep and rare goods, metals past iron and cannon
come only from a trader's own offer, at most 2 lots.

Decided against (Jesse): buying Deep goods at the Crown is fine. What matters is that nothing
in Crown waters crafts with them: the Crown's stations stay capped at starter tier, its slip at
Cutters and Luggers, and no station or cove of yours goes up there. Test:
`deep_goods_bought_at_the_crown_are_no_use_until_you_leave_its_waters`.

### 3. Captain's level gates nothing

Raw experience to a level, after the x3 demo rate (`game/src/skills.rs:41`): level 5 = 130,
10 = 385, 14 = 703, 20 = 1,490. All skill experience feeds the captain's level 1:1, and crew
gathering pays 12 a unit, so one 48-unit hemp gather at Vell (about 2 minutes) is level 12.
Level 20, the kraken bag's gate, is 124 gathered units. A Cyclops kill pays 250.

Where:
- `game/src/world/mod.rs:552` `World::xp` calls `gain_exp(amount)` in full
- `game/src/gear.rs:157` `gain_exp`
- `game/src/world/salvage.rs:110` crew gathering pays 12 a unit

Proposed: skill experience counts toward the captain's level at a quarter. Experience earned as
the captain (picking up, crafting by hand, hunting, the Cyclops) stays whole. The same gather then
gives level 5 or 6.

### 4. The Cyclops is trivial (done: 150 HP)

30 fights each:

| Plan | Armor | Killed | Knocked out | Time | Health lost |
|---|---|---|---|---|---|
| Sword at its legs | none | 30 | 0 | 29 ticks | 30 |
| Sword at its legs | plate | 30 | 0 | 29 ticks | 20 |
| Spear at its legs | none | 30 | 0 | 30 ticks | 30 |
| Bow, circling at 1.3 | none | 30 | 0 | 32 ticks | 0 |

Where: `game/src/monsters/cyclops.rs:38` `CYCLOPS_HP`, `:480` `strike_cyclops`, `:537` its 250
experience.

Proposed: 30 to 90 HP. Measured on the branch it takes about 70 ticks, but still never knocked
anyone out, so it may want a stamp at the legs or more throws as well.

Done: `CYCLOPS_HP` is 150. Same 20-seed sim, at its legs: sword, no armor, 18 killed and 2
knocked out, about 100 ticks, 36 health lost; sword in plate, 20 killed, 100 ticks, 25 lost; bow
at its legs, 13 killed and 7 knocked out, 124 ticks. A spear's 60 uses run out first.

### 5. Your consorts never fight the kraken or the serpent

Kraken under your ship alone, every loaded battery fired, 40 rises each:

| Hull | Guns | Killed | Sunk |
|---|---|---|---|
| Cutter | 2 | 0 | 40 |
| Lugger | 1 | 0 | 40 |
| Sloop | 3 | 12 | 28 |
| Schooner | 4 | 15 | 25 |
| Brigantine | 5 | 10 | 30 |
| Frigate | 7 | 40 | 0 |
| Galleon | 8 | 40 | 0 |

Only pirate band-mates rally to it. The lone Cutter losing is accepted as intended.

Where: `game/src/monsters/kraken.rs:218` and `:285`, `game/src/monsters/serpent.rs:284` and `:353`
(all check `Faction::Pirate`).

Proposed: consorts fight both monsters the way band-mates do. Measured on the branch, a ship
with two consorts killed the kraken 40 of 40 times, even three Sloops, which may be too easy.

The sea serpent looks right as it is: no hull kills it alone, every hull from a Sloop up drives
it off losing 21 to 28% hull, and a Cutter sinks 6 times in 40.

### 6. Pirate Brigantines come before the player can answer them

Band fleets with you tied up at home: 13 Cutters at 15 minutes, 7 Brigantines at 45, 13 at 60,
15 at 120. Duels, your hull sailed by the consort AI against one pirate, 12 each:

| Pirate | Your Cutter | Sloop | Schooner | Brigantine | Frigate |
|---|---|---|---|---|---|
| Cutter (3 hands) | win 10 / lose 0 | 10 / 0 | 12 / 0 | 11 / 0 | 12 / 0 |
| Brigantine | 0 / 12 | 0 / 11 | 1 / 9 | 6 / 1 | 11 / 0 |

A Cutter (66 units a minute) and a Sloop (64) outrun a Brigantine (56), so running works.

Where: `game/src/pirates.rs:72` `medium_build_ticks`.

Proposed: 30 to 60 minutes.

### 7. Crew gathering makes mining optional (open question)

Crew gathering on an Iron or Deep-iron deposit stows finished ingots, 1 per 4 ticks, so the
pick ladder and the Forge aren't needed for iron, and deep iron (a deposit on 2 open islands)
doesn't need the steel pick.

Where: `game/src/world/salvage.rs:75` (`Work::Gather`) and `:108` (stows the deposit's item).

Option: gather ore (iron ore, deep-vein ore) instead, smelted at a Forge 2 to 1. Not built on
the branch.

## Other numbers worth keeping

- **Rocks at the Crown:** Vell, Aldmere and Castavara have none; Cindermark has 7. The stone
  pick only has iron veins to break in the Deep.
- **Open veins:** iron 67 on 18 islands, sulfur 58, saltpeter 27, deep lode 16 on 5 islands,
  copper 11 on 7, tin 7 on 5. Nearest to Vell: iron and sulfur 131 units, tin 207, copper 239,
  saltpeter 263.
- **Sailing, units a minute at full sail:** Cutter 66, Schooner 67, Sloop 64, Lugger 59,
  Brigantine 56, Frigate 51. The nearest Deep island is about 2 minutes from Vell.
- **Tool wear:** an iron pick's 200 swings bring up about 90 ore at a vein for 2 iron, so wear
  past stone is light. Wood (30) and stone (80) bite early, as intended.
- **Bags:** satchel, hide pack and rucksack all come in the first 10 minutes at the Crown. The
  kraken bag is gated by the head. A cannon weighs 10, so a 68-weight pack carries 4 or 5.
- **Island stock:** crew gather 1 unit per 4 ticks while it lasts, then each island refills
  1 per 20 ticks (`game/src/world/salvage.rs`), so a deposit gives about 5 a minute once drained.
