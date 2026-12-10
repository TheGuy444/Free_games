# Saltgrave crafting guide

How things get made, from a stick on the ground to a galleon. Each rung feeds the next. What's
**in the game** today is marked ✅; what's **planned** is marked 🛠 so the ladder reads whole.

```mermaid
flowchart LR
  subgraph Ground["Ashore, by hand"]
    Branch; Stone; Grass["Grass twine"]
  end
  Branch & Grass --> Wood["Wooden axe & pick ✅"]
  Branch & Stone & Grass --> Axe["Stone axe ✅"]
  Axe --> Fell["Fell trees ✅"]
  Fell --> Pine["Pine timber"]
  subgraph Shores["Hub shores & islands (G)"]
    Hemp; Cotton; Cane["Sugar cane"]; Fish; Iron
  end
  Pine & Hemp & Cotton --> Bench["Workbench ✅<br/>rope · sailcloth · tar · powder · food"]
  Stone --> Pick["Stone pick ✅<br/>iron veins"] --> IPick["Iron pick ✅<br/>copper · tin · sulfur · saltpeter"] --> SPick["Steel pick ✅<br/>deep-vein lode"]
  Pick & IPick & SPick --> Ore["Iron, copper, tin and deep-vein ore,<br/>sulfur, saltpeter"]
  Hunt["Big game ✅<br/>bear · ox · seal · croc · lizard"] --> Tannery
  Branch & Stone & Grass --> Smith["Smith ✅<br/>metal tools · plate · structures"]
  Smith --> Tannery["Tannery ✅<br/>hide & fur armor · packs · bolas"]
  Smith --> Forge["Forge ✅<br/>iron · copper · tin · bronze · steel · shot · cannon"]
  Ore & Iron --> Forge
  Forge -- iron, steel --> Smith
  Bench --> Yard["Shipwright's slip ✅<br/>keel → ribs → planks → deck → masts"]
  Pine --> Yard
  Deep["The Deep: Hardwood, Ironwood,<br/>deep iron, silk, sulfur, saltpeter"] --> Bench
  Deep --> Yard
```

![felling a pine with a stone axe](screenshots/chopping.png)

## The craft menu ✅

**K** anywhere ashore, or **E** at a station. It opens on the tab of the station you stand at
(or on **All** away from one).

The craft menu is the right-hand column of the **inventory screen**, which puts everything you
carry and everything you can make side by side:

![the inventory screen](screenshots/inventory_screen.png)

- **Left, the captain**: a figure wearing your armor, bag and headdress; health, load, slots,
  guard, breath and arrows beside it; the four worn slots (**Head**, **Body**, **Back**,
  **Quiver**) under it, and your Smithing, Tanning and Founding levels. Click the head slot to
  put the Cyclops-eye headdress on or off (the same as **V**).
- **Middle, the pack**: every slot, with use bars on tools, and what the pointer is over
  (name, weight, uses left). Along the bottom, **At hand**: the axe, pick, blade, spear, bow,
  bolas and barrow you'd use now. The game always reaches for the best of each you carry, so
  this row shows which one that is; nothing is equipped by hand.
- **Right, crafting**: everything below, with the picked recipe under the list.

![the craft menu at the Forge](screenshots/forge_menu.png)

- **Tabs**: All here (everything you can reach where you stand), By hand, Smith, Tannery,
  Forge. Each tab shows how many things you can make there right now. A station's tab works
  even when you're not at one, so you can see what it makes and what you'd need.
- **Sorted by what you can do**: *Ready to make* first, then *Short of makings*, then what's
  shut to you: *Can't make here* (you already have one, wrong ground, Crown land),
  *Locked* (captain's level or the station's skill), *Not at the Crown* (past starter tier: a
  station of your own, out of Crown waters) and *At another station*.
- **Each row** shows have/need for every making (`2/2 iron  0/1 charcoal`), green when you have
  it all, red when you're short, or why it's shut.
- **The detail pane** shows the picked recipe in full: the station and skill (and your
  level), its tier, what it does, every making with how many you have and **where they come
  from** (pack, hub storage, cove warehouse, the hold), what it makes and where that goes, the
  time and experience, and exactly why it can't be made.
- **Find**: **F** and type to filter by name, making, station or description ("iron",
  "hide", "armor"). **Enter** keeps the filter, **Esc** clears it.
- **R** shows only what you can make now.

| Keys | |
|---|---|
| W/S or ↑/↓, PageUp/PageDown | pick |
| A/D, ←/→, Tab, 1–5 | station tab |
| Enter or E | make it |
| Shift+Enter | make five in a row |
| F | find (type, Backspace, Enter, Esc) |
| R | ready only |
| Esc or K | close (Esc clears a search first) |
| Mouse | click a tab, the find box or *ready*; click a row to pick it, double-click to make it; the wheel picks; the Make and ×5 buttons |

![searching for iron](screenshots/craft_menu_search.png)

## 1. By hand, ashore

You carry a **pack of 20 slots**, one thing per slot (as in OSRS), more with a bag (a grass
satchel first, up to the kraken bag: see [GEAR.md](GEAR.md)), plus a quiver for arrows. Walk onto something and press
**E** to pick it up. Press **K** anywhere ashore to open the craft menu.

| Find | Where | Comes back |
|---|---|---|
| Branch | under the trees of every hub | a few minutes after you take it |
| Stone | in the grass, more on high ground | a few minutes after you take it |
| Grass twine | tall pale grass in the open meadows (pull it, it twists into twine) | a few minutes after you take it |
| Berries | berry bushes on every island (and a few on the hubs) | the bush fruits again in a few minutes |
| Limes | lime bushes on tropical and arid islands | the bush fruits again in a few minutes |
| Apples, coconuts | apple trees and coconut palms ([GEAR.md](GEAR.md)) | one ripens every ~2.4 min; **fell the tree and they're gone for good** |

| Make | From | Time | Does | |
|---|---|---|---|---|
| Wooden axe | 2 branches + 1 grass twine | 2 ticks | fells trees, slowly; 30 uses | ✅ |
| Wooden pick | 2 branches + 2 grass twine | 2 ticks | chips plain rock for stone, never ore; 30 uses | ✅ |
| Stone axe | 2 branches + 1 stone + 2 grass twine | 3 ticks (~2 s) | fells trees | ✅ |
| Farm plot | 4 branches + 2 stones + 3 grass twine | 5 ticks | a bed laid out where you stand; grows food | ✅ |
| Stone pick | 2 branches + 2 stones + 3 grass twine | 4 ticks | breaks rock and iron veins, nothing harder (§2b) | ✅ |
| Cloth armor | 2 sailcloth + 3 grass twine | 5 ticks | guard 1, weighs nothing (level 2) | ✅ |
| Smith | 2 pine timber + 6 stones + 4 grass twine | 8 ticks | put up a Smith where you stand (§4b, level 2) | ✅ |
| Spear | 2 branches + 1 stone + 2 grass twine | 4 ticks | reaches past a blade; the only weapon under water ([DIVING.md](DIVING.md)) | ✅ |
| Grass satchel | 8 grass twine + 1 branch | 4 ticks | +4 slots, +6 weight; first of the bags ([GEAR.md](GEAR.md)) | ✅ |
| Bow, arrows, sailcloth rucksack | see [GEAR.md](GEAR.md) | | hunt, carry more | ✅ |
| Salt meat | 3 meat + 1 salt | 3 ticks | 3 salted meat that keeps ten times as long | ✅ |
| Torch | 1 branch + pine tar | 1 tick | light on the island at night | 🛠 |
| Campfire | 3 branches + 2 stones | 3 ticks | cook fish into rations without a hub | 🛠 |
| Round shot ×2 | 3 stones | 4 ticks | stone cannonballs, stowed in the hold when you row back | ✅ |
| Grapeshot ×3 | 2 stones + 2 grass twine | 3 ticks | a twine net of stone chips | ✅ |

Making something takes a few ticks standing still: walk away and you stop. **Shift+Enter**
makes five in a row while you have the makings.

## 2. Felling trees ✅

With an axe in your pack, stand at a tree and press **E**. Each swing has a chance to take a log
(about 1 in 5 with a wooden axe, 1 in 3 with stone, 1 in 2 with iron; better with Shipwrighting). A tree gives **3 logs** and then comes down to a stump,
which grows back in about 9 minutes.

- Every tree in the Crown hubs (pine, palm and the young oaks) cuts as **Pine timber**. Old-growth
  **Hardwood** is a Deep good: felling it will mean an island out past the Reef Line 🛠.
- Logs ride in your pack. Walk into the **store at the pier head** and they're handed in to your
  hub storage automatically. From there they go to the workbench, the shipwright, or your hold.

✅ **Tool tiers and wear.** Wood, stone, iron (`tools::AXES`): each fells faster and lasts longer.
Every swing wears the axe, and at zero it shatters (the use bar under it in the pack; see
[GEAR.md](GEAR.md#tools-wear-out)).

## 2b. Breaking rock and ore veins ✅

With a pick, stand at a rock on any island and press **E**. Each swing that bites breaks off a
**stone** or, with luck, a lump of **iron ore** (heavy: it needs a wheelbarrow). A rock gives 4
pieces and is then picked clean until it weathers out again (~9 minutes). A **wooden pick** only
chips stone. An **iron pick** (Smith) bites more often and turns up more ore, a **steel pick**
more still, and so does your **Mining** skill, which this trains. Every swing wears the pick. The
Forge smelts the ore into iron.

The picks are a ladder: **a stone pick breaks iron veins and nothing harder**. Smelt that iron
into an iron pick and it opens copper, tin, sulfur and saltpeter; make steel from the iron and the
steel pick opens the deep-vein lode. Swing at a vein your pick can't break and it tells you which
pick it takes.

Some rocks on the Deep islands are **ore veins**, streaked with colour (`mining::ORES`, one row
per vein). A vein gives its own ore most swings and holds more pieces before it's picked clean.
Which rocks are veins follows the island's country and the ground the rock stands on:

| Vein | Gives | Where | Pick | Pieces |
|---|---|---|---|---|
| Iron vein (rust streaks) | Iron ore (wt 3) | uplands, summits, heath, scrub, ash, any country | stone | 8 |
| Sulfur vent (yellow) | Sulfur (wt 2) | volcanic ash, summits and uplands | iron | 6 |
| Saltpeter crust (white) | Saltpeter (wt 2) | dry scrub, dunes and uplands | iron | 6 |
| Copper vein (green) | Copper ore (wt 3) | uplands, summits and scrub in arid, tropical, temperate and volcanic countries | iron | 7 |
| Tin seam (grey) | Tin ore (wt 3) | uplands, heath and summits in northern, temperate and volcanic countries | iron | 6 |
| Deep-vein lode (blue) | Deep-vein ore (wt 6) | summits, uplands and ash of the big Isles and Strongholds, in the north, temperate and volcanic countries | steel | 6 |

| Pick | Where | Bites | Plain-rock ore | Vein bonus |
|---|---|---|---|---|
| Wooden pick | by hand | 25% | none | can't break veins |
| Stone pick | by hand | 35% | 25% | +0% |
| Iron pick | Smith (Smithing 2) | 55% | 45% | +10% |
| Steel pick | Smith (Smithing 9) | 70% | 55% | +15% |

Each Mining level adds 1% to the bite and to plain-rock ore (½% to a vein's).

## 3. Food for the crew ✅

Every voyage your crew eats Rations (or Fish). Ashore you can feed them three ways:

| Source | How | Gives | Goes aboard as |
|---|---|---|---|
| **Wild berries** | E at a berry bush | a handful (the bush fruits again later) | 2 handfuls = 1 Ration |
| **Hunting** | E at an animal with an axe or sword, or from a bowshot with a bow (it shies away: run, Shift) | Goat 2 meat · Boar 3 · Deer 3 · Turtle 4 · Crab 1, and hides | 1 meat = 1 Ration |
| **Fruit** | E at an apple tree, coconut palm or lime bush | one fruit (a handful of limes) | 2 apples or limes = 1 Ration, 1 coconut = 1 Ration |
| **Farm plot** | build it (K), sow it, wait, harvest | 4–7 produce a harvest | 1 produce = 1 Ration |

![a ripe farm plot](screenshots/plot_ripe.png)

**Farming, step by step.**
1. **K → Farm plot** lays out a bed on the ground in front of you, on any island or hub.
2. **E** at the bed sows it with **2 berries** as seed. Any **grass twine and branches** you carry
   are dug in as **compost** (up to 6).
3. The crop grows: sprouts, then leaves, then ripe gourds. With no compost that takes about 7
   minutes; each compost cuts the time by 8% and adds to the yield.
4. **E** when it's ripe to harvest. The bed lies fallow again, ready to re-sow.

Food goes into the hold as Rations when you row back aboard, or into hub storage when you walk
into the store. What doesn't fit in the hold stays in your pack.

## 4. The workbench (in the store) ✅

At a Crown hub store, or your own cove. Goods come out of hub storage and go back into it, in
bulk (Shift: ×5). Metal work moved to the Forge (§4b).

| Recipe | Makes | From | Skill |
|---|---|---|---|
| Twist rope | 1 Rope | 2 Hemp | Shipwrighting |
| Weave sailcloth | 1 Sailcloth | 2 Cotton | Shipwrighting |
| Boil pine tar | 1 Pine tar | 2 Pine timber | Shipwrighting |
| Mill powder | 6 Powder | 2 Saltpeter, 1 Sulfur, 1 Pine timber | Founding |
| Distil rum | 1 Rum | 3 Sugar cane | Farming |
| Pack rations | 2 Rations | 3 Fish | Fishing |
| Bake ship's biscuit | 2 Rations | 1 Sugar cane, 1 Fish | Farming |
| Bake hardtack | 2 Rations | 3 Grain | Farming |

Shot isn't handed out free: you knap it from stones by hand, cast it at a Forge from iron, or
send your shipmates ashore to knap it for you. See [CREW.md](CREW.md).

## 4b. Crafting stations: Smith, Tannery and Forge ✅

More advanced things need a station and a skill. Every Crown hub has a **Smith**, a **Tannery**
and a **Forge** standing just behind the store. You can also put up your own anywhere ashore out
of Crown waters: the Smith by hand, then the Tannery and the Forge at a Smith (they're its stone
and wood structures). Nothing of yours goes up on Crown land.

**The Crown is capped at the first ship.** Its stations make starter-tier things only, marked ⚓
in the tables below: charcoal, iron, shot, iron tools and the sword, leather, bolas, hide armor and
the hide pack. Everything past that (copper, tin, bronze, steel and deep-vein iron, cannon for the
bigger hulls, the later armor, the kraken bag) is made only at a station of your own, out in the
world. The Crown's menu still lists those rows, marked "not at the Crown". So the Sloop and up are
harvested for and built away from the safe zone; you can still sail them home to dock.

Walk up to one and press **E** (or **K**): the craft menu opens with that station's recipes
first, then what you make by hand. Each station has its own skill, trained by working there.
A recipe shows **locked** until you have the captain's level and the skill level it needs, and
when a level-up opens new recipes the message says which.

Ship's goods come from your pack first, then from the stores in reach: at a Crown hub, its
storage and your moored hold; ashore on an island you rowed to, your cove's warehouse (if it's
your cove) and then the hold of your ship anchored off the beach (your hands ferry it up in the
boat). So iron and rope in the hold put up a Forge and a Tannery out in the world. Ship's goods
you **make** (iron, charcoal, steel, cannon) go to hub storage, your cove's warehouse, or the
anchored hold; only when she's full do they come to your pack.

**Buy anything at the Crown, make it count outside.** The barter board trades every barterable
good, Deep goods, metals and cannon included. But nothing in Crown waters works them past the
first ship: its stations make starter goods only, its slip lays Cutters and Luggers only, and no
station or cove of yours goes up there. Haul what you bought out to a station of your own (the
hold counts, above) to make anything of it.

![the Forge behind the store at Vell](screenshots/forge.png)

**Smith** (Smithing)

| Make | From | Smithing | Level |
|---|---|---|---|
| Iron axe ⚓ | 2 Iron, 1 branch | 1 | 3 |
| Iron pick ⚓ | 2 Iron, 1 branch | 2 | 3 |
| Sword ⚓ | 3 Iron, 1 hide | 4 | 5 |
| Long glass (spyglass upgrade) ⚓ | 3 Copper, 1 leather | 3 | 3 |
| Bronze-bound glass (spyglass upgrade) ⚓ | 3 Bronze, 1 leather, 1 Pearl | 5 | 6 |
| Admiral's glass (spyglass upgrade) ⚓ | 2 Steel, 2 Bronze, 2 Pearl | 8 | 10 |
| Steel pick | 2 Steel, 1 branch, 1 leather | 9 | 6 |
| Bronze armor | 4 Bronze, 2 leather | 6 | 7 |
| Mail armor | 5 Iron, 2 leather | 9 | 8 |
| Plate armor | 4 Steel, 2 hide | 12 | 10 |
| Deep-iron plate | 4 Deep-vein iron, 2 Steel, 2 leather | 16 | 14 |
| Tannery (structure) ⚓ | 3 Pine timber, 2 Rope, 2 stones | 1 | 2 |
| Forge (structure) ⚓ | 12 stones, 2 Pine timber, 1 Iron | 2 | 3 |

**Tannery** (Tanning)

| Make | From | Tanning | Level |
|---|---|---|---|
| Hide pack ⚓ | your grass satchel + 4 hide, 4 grass twine | 1 | 5 |
| Bolas ×2 ⚓ | 3 stones, 1 hide | 2 | 2 |
| Hide armor ⚓ | 5 hide, 2 grass twine | 3 | 4 |
| Kraken bag | your rucksack + 1 kraken head, 2 silk, 4 rope | 5 | 20 |
| Cyclops-eye headdress | 1 Cyclops eye, 2 leather, 1 hide, 4 grass twine | 5 | 8 |
| Fur armor | 4 fur, 2 hide | 6 | 6 |
| Tan leather ⚓ | 2 hide, 1 branch (bark) | 1 | 2 |
| Tan sealskin (1 leather) ⚓ | 1 sealskin | 2 | 2 |
| Scale armor | 4 scaled hide, 2 leather | 8 | 8 |

**Forge** (Founding)

| Make | From | Founding | Level |
|---|---|---|---|
| 3 Charcoal ⚓ | 2 Pine timber | 1 | 1 |
| 1 Iron ⚓ | 2 Iron ore, 1 charcoal | 1 | 1 |
| 6 Round shot ⚓ | 1 Iron | 1 | 1 |
| 6 Grapeshot ⚓ | 1 Iron | 1 | 1 |
| 1 Cannon | 6 Iron, 1 Pine timber | 1 | 1 |
| 4 Chain shot ⚓ | 1 Iron, 1 Rope | 3 | 1 |
| 1 Steel (the alloy) | 2 Iron, 2 charcoal | 8 | 5 |
| 1 Deep-vein iron | 2 Deep-vein ore, 2 charcoal | 10 | 8 |
| 1 Copper | 2 Copper ore, 1 charcoal | 3 | 3 |
| 1 Tin | 2 Tin ore, 1 charcoal | 3 | 3 |
| 2 Bronze | 2 Copper, 1 Tin, 1 charcoal | 5 | 4 |
| 1 Cannon (bronze) | 4 Bronze, 1 Pine timber | 6 | 6 |

⚓ = made at the Crown's stations too. The structures are built at a Smith but put up only out of
Crown waters.

Copper and bronze also go into the cove's ship refits ([HOLDINGS.md](HOLDINGS.md#refits)).

![the Smith's metal armor](screenshots/tools_smith_menu.png)

![the Smith's recipes on the craft menu](screenshots/smith_menu.png)

Armor, bolas and fur are covered in [GEAR.md](GEAR.md).

## 5. The shipwright's slip ✅

Every Crown hub has a slipway on the quay beside the pier, and a shipwright standing by it. Walk
up and press **E**.

1. **Lay the keel.** Pick a hull and he lays her keel. You don't need the materials up front.
   **The Crown builds only starter hulls, Cutters and Luggers**: enough to get you off the ground.
   Everything bigger comes from an island yard in the Deep.
2. **Feed her.** Each time you press Enter he takes whatever she still needs: first from your
   pack (logs you just felled), then hub storage, then the hold of your moored ship.
3. **Watch her go up.** The hull on the slip grows with what you've delivered: keel and stem
   (0–12%), ribs stern to bow (to 55%), planking strake by strake (to 85%), then deck and masts.
4. **Launch.** The last delivery slides her down the ways into your hangar. Take her out from the
   store's Shipwright tab.

One hull per slip at a time. Bigger hulls need a claimed island's yard (Islet → Sloop, Schooner
and Brigantine; Isle → Frigate; Stronghold → Galleon).

![a sloop on the slip, planked](screenshots/slip.png)

| Hull | Costs | Where the hard parts come from |
|---|---|---|
| Cutter ⚓ | 20 Pine timber, 6 Rope, 4 Sailcloth | all Crown goods: fell trees, twist hemp, weave cotton |
| Lugger ⚓ | 26 Pine timber, 8 Rope, 6 Sailcloth | Crown goods; a slow, beamy trader with a big hold (100) |
| Sloop | 40 Pine timber, 12 Rope, 8 Sailcloth, 3 Cannon | + iron for the guns |
| Schooner | 45 Pine, 15 Hardwood, 16 Rope, 12 Sailcloth, 4 Tar, 4 Cannon | the fastest fighting hull; a little Deep hardwood |
| Brigantine | 50 Hardwood, 10 Iron, 20 Rope, 16 Sailcloth, 6 Tar, 4 Cannon | Hardwood from the Deep |
| Frigate | 70 Hardwood, 20 Ironwood, 20 Iron, 30 Rope, 24 Sailcloth, 10 Tar, 6 Cannon | Ironwood from rich Isles and Strongholds |
| Galleon | 90 Hardwood, 40 Ironwood, 20 Deep iron, 40 Rope, 24 Sailcloth, 12 Silk, 16 Tar, 8 Cannon | the Wilds' rare goods |

⚓ = built at the Crown hubs.

## 6. A first hour, start to finish

1. Step ashore at Vell. Pick up two branches and a stone, and pull two handfuls of tall grass.
2. **K → Stone axe.** Fell three or four trees (about 10 logs).
3. Talk to the shipwright by the slip and lay the keel of a Cutter. Hand him your logs: she starts
   going up. Bring the rest from storage.
4. Gather Hemp and Cotton along the shore (**G** from your ship, or 🛠 on foot).
5. At the workbench: twist rope and weave sailcloth for her. When she has 20 timber, 6 rope and 4
   sailcloth she launches. Add iron for guns and you're on your way to a Sloop and the Deep.

## Design notes

- **No currency, still.** Everything here is a thing in the world. Felled timber is barter stock on
  the board like anything else.
- **Hands first, then tools, then yards.** Each rung is quick to reach but keeps paying off. Hand
  crafting stays useful (spare axes, fires on a far island), so it doesn't become a forgotten tutorial.
- **Safe waters stay safe but bounded.** The Crown gives you everything for small hulls and
  nothing past them: its slip lays Cutters and Luggers, its stations make starter goods, and no
  station of your own goes up on its land. Anything bigger means the Deep, which is where the PvP
  and the islands worth claiming are. Nobody camps the safe zone to outfit a frigate.
- Data lives in code: every recipe made on foot, the stations and armor in
  `game/src/crafting.rs` (`CRAFTS`, `STATIONS`, `ARMORS`); the beasts and what they drop in
  `game/src/wildlife.rs` (`BEASTS`); the picks and ore veins in `game/src/mining.rs`
  (`PICKS`, `ORES`); workbench recipes and hull costs in
  `game/src/world/building.rs` (`RECIPES`, `build_cost`); the slip in `game/src/shipyard.rs`.
  Adding an item to make is one item row (`items::ITEMS`) and one recipe row. See
  [ADDING_FEATURES.md](ADDING_FEATURES.md).
