# Saving and loading

The whole game is saved, not just the settings. A save is the world's **seed** plus everything
that has changed since the seed made the world. Loading makes the world fresh from the seed
(terrain, islands, the hubs' grounds, the sea's exposure grids) and lays the saved state over
it, so nothing the seed makes again is stored. A save of a long game is a few hundred KB and
takes a couple of milliseconds to write; loading takes about as long as starting a new game.

## In play

| | |
|---|---|
| **Esc > Save game** | Saves to `saltgrave.sav` (next to `saltgrave.cfg`) |
| **Esc > Load game** | Loads `saltgrave.sav`. The game you leave is autosaved first |
| Autosave | `saltgrave_auto.sav`, when you quit (menu or window close) and every 5 minutes of play |
| Title screen | Shows the latest save (day, time, where you are, level): **Enter** continues it, **N** starts a new game |

Saves are written to a `.tmp` file and moved into place, so a crash mid-save never spoils the
save that was there.

## What's saved

Everything on `World`, as listed in `game/src/save/world.rs`:

- **Ships and captains**: every ship (hull, sails, crew, hold, damage and scars, refits, fire),
  the AI captains' plans and paths, shot in flight, volleys, boardings, wrecks, crates.
- **You**: name, skills, level, charms, pack (bag, armor, quiver, tool wear), hub storage at
  every hub, laid-up hulls, objectives, where you are (sailing, docked, ashore, captive), your
  crew and their mood, a charted course, the anchor.
- **Holdings**: coves and their warehouses, fields, defences, raids under way, your fleet and
  its orders, island owners and stock, the props you've put up, your crafting stations, hulls on
  the slip.
- **Death**: contested coves with their 30-minute clocks and contenders, lost ships (who has
  them, hold and all).
- **Pirates**: bands, their members, builds, musters, swept builds, prize decisions, alliances,
  wars, signal flares, mutinies.
- **The Crown**: barter boards (offers, history, tax), bounties and their privateers, the island
  log, the stores' stock, Crown orders, and the privateer companies (their ships, the hulls on
  their slips, their credit and their wars). A save from before the stores came in loads with
  the stores and companies fresh from the seed.
- **The world**: time of day, the fog and the waves opened, the storm, wind, swell and chop,
  whirlpools, squalls and rogue waves, the hubs' grounds (felled trees, picked fruit, animals),
  the reef, sea life, shoals.
- **Monsters**: the kraken, serpent, Cyclops (and its boulders) and ghost ship, mid-fight, and
  how many you've killed.
- **Dice**: every random number generator, so a loaded game plays on exactly as the saved one
  would have. `game/tests/save_load.rs` checks this: it saves, loads, runs both games side by
  side and checks they never part.

Not saved: **settings** (the kraken switch and the other monster settings come from
`saltgrave.cfg`, as before), **tuning** (`cfg` on the pirate, prize, faction, estate, bounty,
supply and death systems: a loaded game uses this build's numbers), and what only lasts a tick (events, keys
held).

The client also saves where you're standing: on foot ashore, swimming, or on deck.

## The format

Binary, built on two traits in `game/src/save/mod.rs`:

- `Persist`: a value saved whole and made fresh on load (a ship, a band, a contest).
- `Patch`: a value the seed makes again, with only what changes saved and laid back over it on
  load (the terrain, the sea, the hubs' grounds), or that carries tuning the save shouldn't
  freeze (the pirate and estate systems' `cfg`).

It's built to survive the game changing under it:

- **Structs are saved by field name.** Each struct's field names are written once, in a table at
  the front of the file; each field's bytes carry their length. A field an old save doesn't have
  takes its default (zero, empty, `None`); a field the game has dropped is skipped; reordering
  fields changes nothing.
- **Enums are saved by variant name**, so adding or reordering variants is safe. A variant's own
  values are in order.
- **Goods, skills, beasts, bags and crops are saved by name**, so an item added anywhere in
  `ITEMS` doesn't shift anything.
- A save from a **newer** build is refused with a clear message, and so is one whose seed makes
  a different world in this build (if world generation changes).

### Versions

`save::FORMAT` is the format's version, written in every save. The rules above absorb most
changes, so it only needs bumping when one can't be: a field that changes meaning or units, a
variant whose values change, a list that becomes a map. Then bump `FORMAT`, and in that type's
loader branch on `In::format()` to convert old saves.

Two things are saved by position and need care: fixed arrays indexed by an enum (a ship's
`refits` by `Refit`: add new refits at the end) and an enum variant's values.

## Adding state

The compiler keeps the save complete: every field of `World`, and of every struct it saves, is
listed in `save/` as saved or not saved, and a new one won't compile until it's listed.

- **A new field on a saved struct**: add its name to the struct's `persist_struct!` line in
  `save/types.rs`. Old saves load with it at its default. If it shouldn't be saved, put it under
  `skip { field = value }`.
  Numbers, `bool`, `String`, `Vec2`/`Vec3`, lists, maps and `Option`s have a default; a field
  whose type is one of the game's own structs or enums has none, so an older save without it is
  refused. Make such a field an `Option`, or give its type a default (`fallback <expr>` at the
  end of its `persist_struct!` line, as `Vec2` has).
- **A new struct or enum**: one line in `save/types.rs`, next to its neighbours:
  `persist_struct!(module::Name { a, b, c });` or `persist_enum!(module::Kind { A, B(x), C { y } });`.
  A plain enum with an `ALL_...` list can use `persist_listed!` and never needs touching again.
- **A new system on `World`** (a monster, a feature's state struct): add the field to the list in
  `save/world.rs`: the first group if it's saved whole, `patch` if the seed makes it and only
  part changes, `unsaved` if it's a setting, tuning or only lasts a tick.
- If something's state comes from the seed, use `patch_struct!` and list those fields as
  `unsaved`.

The side-by-side test in `game/tests/save_load.rs` compares whole saves, so it watches new
state on its own; add the field to its `diff` too so a failure names it.
