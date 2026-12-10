# Shipmates, hunger and mutiny

Once you've built a ship of your own, you don't sail her alone. Two named hands sign on at the
Crown dock. They eat, they work, and if you let them starve they come aft with cutlasses to
take the ship from you. Code: `game/src/crew.rs` (the sim), `game/src/render/crew.rs` (on deck,
ashore, the HUD). Rules: `game/tests/crew.rs`. Captures: `cargo run --release --example crewshots -- out`.

![two shipmates aboard](screenshots/shipmates_aboard.png)

## Signing on

Launch a hull from a shipwright's slip (or a cove yard), then cast off from any Crown hub: two
hands come up the gangway from the dock and sign on. The free starter cutter doesn't bring any.
Lose a hand (or both, to a mutiny) and the dock makes the number back up to two the next time you
cast off from a Crown hub.

The **SHIPMATES** panel under the sea panel shows each mate's belly, what they're doing, and the
crew's mood once it turns.

## Hunger

| | |
|---|---|
| A full belly lasts | about 9 minutes (900 ticks); 1.6x faster while working ashore |
| They eat when | their belly drops below half |
| They eat | from the hold first: **Fish** (fills 35) before it spoils, then **Rations** (50), then **Grain** from your fields (20) |
| In port | they also eat from hub storage, or your cove's warehouse |

Food is a table, `crew::FOODS`: a new food (a fresh catch, say) is one line there.

Hungry hands (belly under 20) grow discontent slowly; starving ones (empty) fast. You're warned
as it builds: hungry and nothing to eat, starving, talk of mutiny below decks, then a ringleader
watching the helm. Fed hands calm down again.

## Mutiny

When discontent boils over and you're at the helm, they rise. The wheel and the guns are out of
your hands until it's settled.

![mutiny: a blade raised](screenshots/mutiny_blade_up.png)

| Key | |
|---|---|
| **Space** | swing your cutlass at the nearest mutineer in reach |
| **Shift** (hold) | guard |
| **F** / **R** | loose an arrow / throw your spear, if you carry them ([BOARDING.md](BOARDING.md#the-bow-and-the-spear)) |

- The mutineers come aft from forward of the mast, one behind the other.
- When one is on you he **raises his blade** (BLADE UP! on the panel), and it falls the next tick.
  Guard it and you turn it aside and he's **open**: your next swing lands for sure, and harder.
  Don't, and it cuts you three times in four.
- Your swings land 70% of the time (more with Cutlass), knock him back a step and break his swing.
- You have 12 health; each mutineer has 7. A blow does 2 (plus Cutlass level / 25 for you).

![fighting at the helm](screenshots/mutiny_fight.png)

**Win** and they throw down their cutlasses and go back to work, discontent wiped clean. They're
still hungry, though: feed them or it starts over.

**Lose** and they put you over the side in the longboat and sail your ship off under the black
flag, as pirates with the AI of any other. Your hands are gone with her. Row for Crown waters.

The same fight decides boardings you're part of: see [BOARDING.md](BOARDING.md).

Mutinies only start at the helm. If you're ashore or in port when it boils over, they bide their
time until you're back aboard.

## Cannonballs aren't free

You start with powder but **no shot**, and the free cutter brings none. Shot is knapped, cast,
or taken:

| Make | From | Where |
|---|---|---|
| 2 Round shot | 3 stones | by hand, anywhere ashore (**K**) |
| 3 Grapeshot | 2 stones + 2 grass twine | by hand, anywhere ashore (**K**) |
| 6 Round / 6 Grape | 1 Iron | the **Forge** (one by every Crown store, or build your own out of Crown waters: [CRAFTING.md](CRAFTING.md)) |
| 4 Chain shot | 1 Iron + 1 Rope | the Forge, at Founding 3 |

Shot you make by hand rides in your pack and goes into the hold when you row back aboard. At a
Crown hub, shot (and anything else made from ship's goods) goes straight into hub storage.
Plunder, salvage and the kraken's crate still turn up shot too.

## Giving the hands work

By default the hands stay with the ship. **O** switches their order between *with the ship*,
*making shot* and *farming* (docked at your cove they work its fields: see [HOLDINGS.md](HOLDINGS.md)):

- **Ashore on an island** (you rowed in with **L**): they row in with you, jog to the stones
  scattered over the island, pick them up, and knap every 3 into 2 round shot. They use up the
  island's stones like you do (stones come back in a few minutes). Working makes them hungrier.
  When you row back aboard, they come with you and stow what they made in the hold.
- **Docked at your cove** (base management): they cast 6 round shot at the cove's workbench
  from each Iron in the warehouse (one cast every 12 seconds), and keep themselves fed from the
  warehouse.
- Anywhere else they stay aboard and mind the ship.

![hands ashore gathering stones](screenshots/hands_ashore.png)
