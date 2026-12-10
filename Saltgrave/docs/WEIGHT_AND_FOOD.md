# Weight, haul and food

Hauling isn't free: what you load into a ship or carry ashore is limited by **weight**, and
food you stow goes off unless you salt it.

## Weight

Every good has a weight per unit (`Item::weight`):

| Weight | Goods |
|---|---|
| 10 | Cannon |
| 6 | Deep-vein ore |
| 5 | Ironwood, Deep-vein iron |
| 4 | Hardwood, Iron, Steel |
| 3 | Pine timber, Iron ore |
| 2 | Rum, Rope, Sailcloth, Pine tar, Sulfur, Saltpeter |
| 1 | everything else: fibre, cane, fish, rations, salt, powder, shot |

## A ship's haul

A hull's `hold` is the weight she can haul. Stowing anything (the store, plunder, the catch,
what you row back aboard) stops at that limit.

| Hull | Haul |
|---|---|
| Cutter | 80 |
| Sloop | 120 |
| Schooner | 150 |
| Lugger | 180 |
| Brigantine | 260 |
| Frigate | 320 |
| Galleon | 600 |

The courier carries at most 150 (a Schooner's haul).

## On foot

The pack has 20 slots, and you can carry only **20** weight in it (branches, stones,
the stone axe, meat, hides, furs, leather, sealskin, scaled hide and coconuts weigh 1, an
iron axe, sword, iron or steel pick 2; twine, berries,
apples, limes and produce next to nothing). A bag adds slots and weight, from the grass
satchel (+4 slots, +6) to the kraken bag (+20, +36): see [GEAR.md](GEAR.md). Any single thing of
weight 3 or more (a log, iron) is **too heavy to shoulder**: you need a **wheelbarrow**,
made by hand (K) from 6 branches, 2 stones and 3 twine. With a barrow in your pack you can
move logs and carry up to **48** (plus what your bag adds). The barrow itself weighs nothing (you push it) but takes a
slot. Felling stops when the next log won't fit, with a word on why.

## Spoilage

Once a minute (`larder::SPOIL_EVERY`) food goes off everywhere that's yours: your ships'
holds (afloat and laid up), hub storage, cove warehouses and the pack.

- **Fish** loses about 1% a minute: half a catch in about 70 minutes (three days at sea).
- **Rations** lose about 0.2% a minute: half in about six hours.
- **Meat, berries, produce** in the pack go off at about 1%, 0.6% and 0.4% a minute; apples
  and limes about 0.2%, coconuts slower still. **Salted meat** (3 meat + 1 salt, by hand) goes
  off at a twentieth of fresh meat's rate.

Real minutes of play (a day at sea is 24). Half-lives, unsalted and fully salted:

| Food | Unsalted | Salted | Was (unsalted / salted) |
|---|---|---|---|
| Fish, meat | 69 min | 23 h | 14 min / 2.3 h |
| Rations | 5.8 h | 4.8 days | 1.9 h / 19 h |
| Berries | 1.9 h | | 23 min |
| Produce | 2.9 h | | 35 min |
| Apples, limes | 4.8–5.8 h | | 58–69 min |

What 100 fish in the hold come to (salted = 10 salt with them, which wears as it works):

| After | Unsalted | Salted | Was unsalted | Was salted |
|---|---|---|---|---|
| 15 min | 86 | 99 | 47 | 93 |
| 30 min | 74 | 98 | 22 | 86 |
| 1 h | 55 | ~94 | 5 | ~74 (salt gone) |
| 2 h | 30 | ~80 | 0 | ~4 |

A small catch keeps too: 20 fish lose their first one after about 5 minutes (it was 1).

Each store keeps the spoilage it has built up short of a whole unit, so small stacks go off
steadily rather than by the dice, and the world's random rolls aren't touched.

## Salt

One **salt** in a hold, store or warehouse keeps **10 food**, which then spoils at a
twentieth of the rate. Too little salt for the food keeps that share of it. Salt wears away as
it cures (one salt keeping ten food lasts about four hours); with no food to keep, it lasts
forever.

Salt is sold **only in Crown waters**: each Crown store's barter board always has the salt
merchant (Odo Saltmarsh, salter) offering salt for fish, and for the hub's own starter good.
Buy him out and he's back on the next board tick. No other trader deals in salt, no island
yields it and nobody starts with any. The store's restock (R) takes a little salt aboard
from storage with the rations, and unloading cargo (X) leaves it aboard.

## The crew

The hands eat **fish first** (it goes off fastest) and keep the rations for when the catch
runs out. Spoiled food is simply gone, so an unsalted hold of fish can run dry faster than
the crew can eat it, and a hungry crew grows mutinous (see [CREW.md](CREW.md)).
