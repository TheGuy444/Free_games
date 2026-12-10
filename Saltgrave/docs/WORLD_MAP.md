# The world map

Saltgrave's world is one seeded, capped ocean with the Crown at its heart. Leave Crown waters in
any direction and you're in the open world; keep sailing and the sea gets wilder until the Storm
Wall stops you. Land appears outward in waves over the first months (the Minecraft feel), inside a
size that is fixed from day one (the EVE shape).

![the server world, wave 2 of 4](maps/server_wave2.png)

*The full server world (seed 7) with two of four waves open. Fog marks archipelagos still to come.
Regenerate with `cargo run --release --example chart -- docs/maps 7`.*

## Principles

1. **The Crown is the heart, not a corner.** All four Crown hubs share one safe core in the middle
   of the map. Every direction out of it is open water.
2. **You're never at the edge.** The prizes (Isles and Strongholds) sit in the middle of the Deep,
   in the Reaches. The outer Wilds are expedition country: rare finds, rough seas, nothing worth
   garrisoning. The rim is a storm, not a destination.
3. **Travel goes around, not just out.** A great clockwise current, the Wheel, runs through the
   Reaches, with a counter-current further out and spokes between the Crowns. Crossing to the far
   side of the world is a sweep around the middle, not a trip along the edge.
4. **It grows, then stops.** Archipelagos open in waves, innermost first. After the last wave the
   map is complete and stays that size. Its size and island count are tuned to the population.
5. **Where you sail sets what you can build.** Small hulls need Crown goods. Big hulls need goods
   that only the Deep's richer islands yield, and a yard on an island big enough to build them.

## The layers

Distances are measured as `u`, the fraction of the way from the Reef Line (the edge of Crown
waters) to the Storm Wall. Times are for the full server world at a typical ~1.5 tiles/s.

| Layer | u | Sail from the Reef Line | What's there | Who lives there |
|---|---|---|---|---|
| **Crown Shoals** | < 0 | (hub to reef ~2–3 min) | the 4 hub islands and 8 lanes, nothing else | New players, traders, everyone in port |
| **Fringe** | 0–0.2 | 0–6 min | Islets, rocks, the courier drop band | Small crews, scouts, gankers |
| **Reaches** | 0.2–0.72 | 6–22 min | Archipelagos of Isles and every Stronghold; the Wheel | Mid-size crews and alliances |
| **Wilds** | 0.72–0.97 | 22–30 min | Sparse Islets with rare deposits; the Undertow; big seas | Expeditions, the seasonal Maelstrom |
| **Storm Wall** | ≥ 0.97 | ~31 min | Breakers and a permanent storm | Nobody |

Hub to the far edge is about 33 minutes, matching the GDD's 25–35 minute target.

## The Crown

- **One safe core, four Crowns.** Aldmere, Vell, Castavara and Cindermark each hold a quarter of the
  Shoals: their hub island, and their stretch of the Reef Line,
  shaped by their hazard (Aldmere's fog-bound gaps, Vell's sandbars, Castavara's coral heads,
  Cindermark's scattered black rock).
- **No small islands in Crown waters.** The hubs are the only land in the Shoals. Each works its
  starter goods on its own shores: gather them along the hub's coast, outside the town.
- **Each hub has its own outline.** Aldmere is long and cut by fjords, Vell wraps two arms round its
  harbor, Castavara is three broad lobes, and Cindermark is a volcanic cone trailing a lava spit.
  Each has a level stone quay round the harbor, the Crown store at the head of the pier, the
  market on the square and the shipyard by the slip (no other houses), with signs to each. Near a
  hub, the chart shows a plan of its harbor in the corner.
- **Two shipping lanes per hub** run from its harbor out through the reef. Each takes its own
  line: the pair share a skew, then each bends on its own and reaches its own distance out past
  the reef, so no two hubs' lanes look alike. They are the only
  deep water in the Shoals, so they're the only way in for Frigates and Galleons. They're open PvP
  the whole way to the harbor boom, as in the GDD.
- **Moving goods between hubs.** Small hulls cross the Shoals safely. Big hulls can't: to haul bulk
  from one hub to another they leave by one lane and come back in by another, through the Fringe.
  Each hub's barter board prices goods differently (its own starter good is cheap; other Crowns'
  starter goods are dear), so that haul is worth making. A lit "Crown Circuit" lane between hubs
  is an easy addition if the Fringe run turns out too punishing.
- **Calm water.** The harbors and the reef fringe break the sea, so the Shoals stay gentle for new
  players (see SEA_AND_GUNNERY.md).

![the four hubs and their lanes](maps/crown_hubs.png)

## Regions and archipelagos

The Deep is divided into named **regions**, like EVE's nullsec regions: 16 at server scale, 8 in the
demo. Each region faces one Crown and has an **archetype** that sets what its islands look like and
yield:

| Archetype | Islands | Common goods | Rare good |
|---|---|---|---|
| Timberlands | temperate forest | Hardwood, Hemp, Pine | Ironwood |
| Hemp Moors | temperate moor | Hemp, Hardwood, Iron | Ironwood |
| Mangrove Mire | tropical swamp | Hardwood, Cane, Saltpeter | Ironwood |
| Iron Coast | boreal, pine and granite | Iron, Pine, Hardwood | Deep-vein iron |
| Smoking Isles | volcanic, black sand | Sulfur, Iron | Deep-vein iron |
| Black Shoals | volcanic reefs | Iron, Sulfur, Hemp | Deep-vein iron |
| Cane Isles | tropical | Cane, Cotton, Hardwood | Silk canvas |
| Guano Keys | arid white rock | Saltpeter, Cotton, Cane | Silk canvas |

Each region holds several **archipelagos** (EVE's constellations): clusters of islands with open
sea between them. Every Stronghold anchors an archipelago, so an alliance that takes one has
neighbors to defend and a natural territory to grow into.

Because every archetype appears in at least two regions on the server, no single alliance can corner
a rare good, but each one is concentrated enough to fight over.

## Islands

| Tier | Server (launch → full) | Demo | Size (tiles) | Deposits | Yard builds up to | Claim with (in the hold) |
|---|---|---|---|---|---|---|
| Crown hub | 4 | 4 | 24 r (240 m), shaped | its Crown's starter goods, worked on its shores (exchange, store, storage, workbench) | Cutter, Lugger | — |
| Islet | 41 → 112 | 84 | 3.9–5.5 r | 1 common (Wilds: often a rare) | Brigantine | 15 Pine, 10 Hemp |
| Isle | 25 → 52 | 30 | 6.3–8 r | 2 common, sometimes a little rare | Frigate | 25 Hardwood, 10 Rope, 5 Iron |
| Stronghold | 6 → 16 | 10 | 9.8–12 r | its region's rare + 2 common, rich | Galleon (and Man-o'-War) | 40 Hardwood, 20 Rope, 15 Iron, 2 Cannon |
| Rock | 360 | 90 | 1–2 r | — | — | can't be claimed: landmark, hazard |

Sizes are in world units (~10 m). The grid everything moves on is finer: see "Scale" below.

Deposit **richness** peaks in the middle of the Reaches and thins toward the Fringe and the Wilds,
which is what draws alliances to the middle of the map. Richness scales an island's stock and how
often each good turns up when your crew gathers.

## What islands feed: the shipbuilding chain

```mermaid
flowchart LR
  subgraph Crown["Crown hub shores"]
    Pine; Hemp; Cotton; Cane; IronSand["Iron (sand)"]
  end
  subgraph Deep["Deep islands"]
    Hardwood; Iron; Sulfur; Saltpeter
  end
  subgraph Rare["Strongholds, rich Isles, the Wilds"]
    Ironwood; DeepIron["Deep-vein iron"]; Silk["Silk canvas"]
  end
  Hemp --> Rope; Cotton --> Sailcloth; Pine --> Tar["Pine tar"]
  Saltpeter --> Powder; Sulfur --> Powder; Pine --> Powder
  IronSand --> Cannon; Iron --> Cannon; Iron --> Shot
  Cane --> Rum; Cane --> Rations
  Pine --> Sloop; Rope --> Sloop; Sailcloth --> Sloop; Cannon --> Sloop
  Hardwood --> Brigantine; Iron --> Brigantine; Tar --> Brigantine
  Ironwood --> Frigate; Brigantine -.same stores, more.-> Frigate
  DeepIron --> Galleon; Silk --> Galleon; Ironwood --> Galleon
```

| Hull | Built at | Costs |
|---|---|---|
| Cutter | any hub (also free) | 20 Pine, 6 Rope, 4 Sailcloth |
| Lugger | any hub, Islet cove | 26 Pine, 8 Rope, 6 Sailcloth |
| Sloop | any cove | 40 Pine, 12 Rope, 8 Sailcloth, 3 Cannon |
| Brigantine | Islet cove and up | 50 Hardwood, 10 Iron, 20 Rope, 16 Sailcloth, 6 Tar, 4 Cannon |
| Frigate | Isle cove and up | 70 Hardwood, 20 Ironwood, 20 Iron, 30 Rope, 24 Sailcloth, 10 Tar, 6 Cannon |
| Galleon | Stronghold | 90 Hardwood, 40 Ironwood, 20 Deep-vein iron, 40 Rope, 24 Sailcloth, 12 Silk, 16 Tar, 8 Cannon |

Worked goods are made at a hub workbench (in the demo; cove workshops are the obvious next step):
rope (2 Hemp), sailcloth (2 Cotton), pine tar (2 Pine), powder (2 Saltpeter + Sulfur + Pine → 6),
shot, cannon (6 Iron + Pine), rum (3 Cane) and rations (fish, or cane and fish).

What this sets up:

- **Starter hulls are Crown-made, and only starter hulls.** A new player can build a Cutter or
  Lugger from Crown goods alone. The Crown's stations stop at starter goods too (no cannon, steel
  or bronze), so the Sloop and everything bigger are harvested for and built out in the world.
- **Brigantines need the Deep.** Hardwood and iron come from Fringe and Reaches islands, so a
  first cove is what turns a small crew into a real one.
- **Frigates and Galleons need the Reaches.** Ironwood, deep-vein iron and silk come from
  Strongholds, rich Isles and Wilds expeditions. Big hulls are what alliances build, and they are
  why Strongholds get fought over.
- **Every fight burns powder.** Saltpeter (Guano Keys, Mangrove Mire) and sulfur (Smoking Isles,
  Black Shoals) are constant demand, so even unglamorous islands matter.
- **Every hub is short of something.** Each Crown has one starter good. The others arrive by ship.

## Currents

- **The Wheel** (u ≈ 0.46): a clockwise ring through the Reaches in six arcs with gaps. It's the
  fast way round the middle of the world, and the natural ambush line.
- **The Undertow** (u ≈ 0.8): a counter-clockwise ring through the Wilds.
- **Spokes**: four streams between the Crowns from the Fringe to the Wheel, alternately outbound
  and inbound.

Wind against any of them kicks up steep chop (see SEA_AND_GUNNERY.md).

## Waves and the cap

Archipelagos are ranked by distance from the Reef Line, with a little jitter so the frontier isn't a
perfect ring, and split into four waves (28 / 26 / 24 / 22% of them). About three in eight
Strongholds are forced into the launch wave, so alliances have something to fight over from day one.
Lone islets follow the same distance cuts. Uncharted archipelagos sit under permanent fog and
can't be claimed or worked until their wave opens.

| Server, seed 7 | Claimable open | Islets / Isles / Strongholds |
|---|---|---|
| Launch (wave 1) | 72 | 41 / 25 / 6 |
| Wave 2 | 103 | 59 / 33 / 11 |
| Wave 3 | 154 | 86 / 52 / 16 |
| Wave 4 (the cap) | 180 | 112 / 52 / 16 |

Charts for each wave: [1](maps/server_wave1.png) · [2](maps/server_wave2.png) ·
[3](maps/server_wave3.png) · [4](maps/server_wave4.png). The demo opens waves 1–2 at start and lifts
the fog on another every 15 minutes of play (GDD: every few weeks).

## How it's generated

Generation runs at two levels, like a chunked voxel world:

1. **The atlas** (`game/src/atlas.rs`): a few hundred objects (Reef Line, hubs, lanes, regions,
   archipelagos, islands with deposits and waves, currents) generated whole from the seed in about
   12 ms at server scale. Deterministic, so every server process agrees.
2. **Terrain** is a pure function of position (`Atlas::height`) over the atlas plus noise. A server
   generates 64×64 chunks only where ships are (~1.2 ms per chunk); the full 6560² world is never
   built at once. The demo evaluates every 10 m cell of its 1024² map (10 km across) up front, in
   parallel, in about a third of a second.

## Scale

- **One tile is 1.5 m**, a person's step. Ships and people share that grid: a cutter is ~12 tiles
  long, a sloop ~17, a galleon ~32. Ships still move in whole tiles on 0.6 s ticks with 8 facings,
  and a hull's footprint is its real shape, so she can lie alongside a pier or another ship.
- **Terrain is stored per 10 m cell** and read smoothly between cells; the fine grid is never
  stored. NPC route planning also runs on the 10 m cells; steering and collision use the tiles.
- **The demo world** is 10 km across: the Reef Line ~1.1 km from the center, the Storm Wall ~4.9 km
  out, ~5 minutes' sail between them at a fair breeze. The full server spec is ~65 km.

`WorldSpec::full()` and `WorldSpec::demo()` are the same structure at two scales: change counts and
radii there to tune population and travel times.

![the demo world](maps/demo.png)

## In the demo

- All four Crown hubs are dockable, each with its own storage (goods don't teleport), barter board,
  workbench, shipwright and courier. You start at Vell; walking the plank returns you to your home hub.
- The zone banner names the region and band you're in; the chart (`M`) shows waves, fog, currents,
  your coordinates, and the islands in your log with their owners, pirate holds and goods.
  Islands you haven't sailed to are unexplored haze (see [BOUNTIES.md](BOUNTIES.md)).
- NPC crews hold the open Strongholds, guarded by shore batteries.
- Isle coves can lay down Frigates; Stronghold coves Galleons.
- Ships laid up in a hub's yard can only be taken out at that hub.

## Open questions for the GDD

- **This changes the GDD's geography.** The GDD puts the four Crowns at the corners and the
  Strongholds in the center. This layout puts the Crowns at the center and the Strongholds in the
  middle ring.
- **Hub-to-hub hauling.** Is "out one lane, in another" the right price for bulk trade between
  Crowns, or should a flagged Crown Circuit link the hubs?
- **Courier band.** The GDD drops couriers 5–10 minutes out, which at server scale is u ≈ 0.16–0.32,
  the inner Reaches. That's lively but may land new players among Isles.
- **Wave cadence and size.** Four waves, ~72 claimable islands to 180. Tie the waves to population
  instead of the calendar?
- **Region identity.** Region names and archetypes are procedural. Hand-authoring the 16 server
  regions (fixed names, lore, landmark islands) would make the map memorable.
- **The Wilds.** Rare deposits there respawn slowly. Should that be where the Maelstrom spawns, or
  where wrecks and treasure maps lead?

## Island landscapes

Every island has a **landform** and, across it, **zones** of ground. Both come from the island's
seed and biome (`game/src/landscape.rs`), so a server computes them chunk by chunk like heights.

| Landform | Where it turns up | Shape |
|---|---|---|
| Rolling hills | everywhere (every Islet that isn't a mesa or lowland) | gentle hills to a rounded middle |
| Ridge | boreal, temperate, tropical, volcanic | one long spine, steep either side |
| Mesa | arid, boreal, temperate | thin beach, cliffs, broad flat top |
| Caldera | volcanic Isles and Strongholds | high rim round a sunken crater floor |
| Twin peaks | volcanic, tropical, boreal | two summits and a saddle |
| Low-lying flats | tropical, arid, temperate | barely above the tide: beaches, marsh, salt pans |

Zones: beach, dunes, marsh, meadow, woods, jungle, heath, scrub, highland, peak (snow in the
north, black rock on volcanoes), ash fields and salt flats. They set the ground color, and what
grows on it: woods and jungle are thick with trees, marshes stand in reeds, heath carries gorse,
the dry Keys grow cactus, and peaks and ash are rock-strewn.

**Zones loop into the other systems:**

- **Farming.** `Terrain::fertility_at(p)` is the zone's soil times the biome's climate (volcanic
  ash and tropical meadow best, about 1.4; heath and scrub poor; beach, salt and peaks grow
  nothing). A hand plot grows faster and yields more on rich ground, and can't be laid on
  barren ground. `Terrain::island_fertility(i)` gives the average for a whole island.
- **Foraging.** Berries grow in meadows, woods, heath, jungle and marsh; tall grass in the open;
  limes in warm meadows, jungle and scrub.
- **Animals.** Crabs and turtles keep to the sand, deer to woods, meadow and heath, goats to the
  heights and scrub, boar to woods, jungle and marsh.
- **Sizing up an island.** Rowing ashore reads you the land, e.g. "a caldera (volcanic), mostly
  ash field and peak; rich farmland" (`Terrain::describe_land`).

![a caldera from above](screenshots/caldera.png)
![a ridge island of woods and meadow](screenshots/ridge_ashore.png)

Regenerate with `cargo run --release --example landshots -- out_dir`.
