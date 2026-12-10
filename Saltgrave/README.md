# Saltgrave — vertical slice demo

A playable slice of the Saltgrave GDD (v3): a single-player stand-in for the MMO's core loop of
**trade, sail out, raid, lose, rebuild**, written in Rust on a small custom engine with a
software 3D renderer and no dependencies beyond a window.

You captain a ship out of the Crown, the safe heart of the world, into the lawless Deep. Fight
and board other ships, fish, dive wrecks and reefs, row ashore to forage, hunt, mine and craft,
claim an island and farm it, refit your ships, run a small fleet, and survive the pirate bands,
the weather and the things that live in the sea and on the islands.

![leaving Vell harbor](docs/screenshots/harbor.png)

## Contents

- [Build and run](#build-and-run)
- [Features](#features): [at sea](#at-sea) · [weather](#weather-and-freak-weather) ·
  [monsters](#monsters) · [pirates](#pirate-bands) · [fishing](#fishing) · [diving](#swimming-and-diving) ·
  [ashore](#ashore-at-the-crown) · [islands](#islands-biomes-and-landforms) ·
  [foraging and hunting](#foraging-fruit-and-hunting) · [weight and food](#weight-haul-and-spoilage) ·
  [mining](#mining-ores-and-pick-tiers) · [crafting](#crafting-stations-and-the-crown-cap) ·
  [tools and armor](#tools-wear-out-armor-and-bags) · [shipbuilding](#building-ships) ·
  [shipmates](#shipmates-and-mutiny) · [your cove](#your-cove-claiming-farms-refits-raids-and-your-fleet) ·
  [trade](#trade-the-chart-and-your-captain)
- [Item table](#item-table)
- [Controls](#controls) · [Settings](#settings) · [Saving](#saving-the-game)
- [The world and its rules](#the-world-and-its-rules)
- [How it's drawn](#how-its-drawn) · [How it sounds](#how-it-sounds) · [Architecture](#architecture) · [Headless tools and screenshots](#headless-tools-and-screenshots)

## Build and run

```sh
cargo run --release                       # opens a 1280x720 window
cargo run --release -- --scale 2 --seed 11
cargo run --release -- --lowres           # world at 640x360 for this run (for slower machines)
cargo test --release                      # rule tests against the simulation
```

Requires a stable Rust toolchain (built with 1.97). Linux needs X11 or Wayland libraries at
runtime (present on any desktop), and building with sound needs the ALSA headers
(`libasound2-dev` on Debian/Ubuntu, `alsa-lib-devel` on Fedora). Without them, build silent
with `cargo run --release --no-default-features`; `--mute` skips the sound device at run time.
`F12` saves a screenshot, `H` shows the controls in game and
`Esc` pauses.

| Crate | External deps | What it is |
|---|---|---|
| `engine` (`sg_engine`) | **none** | software rasterizer with a depth buffer, 3D camera, 5x7 bitmap font, noise, RNG, input, fixed-tick clock, PNG writer, software synth and mixer |
| `game` (`saltgrave`) | **none** | world sim, AI, economy, renderer, HUD and menus |
| `native` | `minifb`, `cpal` | window, keyboard, framebuffer blit, audio output: the only platform code |

Porting to another platform (wasm, SDL, a server) means writing another ~140-line layer like
`native/src/main.rs` that fills `Input`, presents `Canvas::px` and, for sound, feeds
`Game::take_sounds()` to an `sg_engine::audio::Mixer` on its audio callback.

![title](docs/screenshots/title.png)

## Features

### At sea

You stand on your own deck. The camera sits over the captain's shoulder at the wheel and rides
every swell with the ship: the horizon tilts as she rolls and the view lifts and dips as she
pitches (Settings > Camera > Ride the deck sets how much, down to a dead-level horizon). `C`
switches to a chase camera astern, an OSRS-style free camera, or a high overhead view. Hold the
**right mouse button** to look about freely while the ship holds her course: let go and the
view stays where you left it, tap the button to ease it back. Every captain has a **spyglass**,
free from the start and on every new life, and `I` puts it to your eye: a magnified round view
that sees two and a half times as far, naming the ship, monster or island in the middle of it.
Three upgrades at a Smith (long glass, bronze-bound glass, admiral's glass) see further still.

Ships have **weight**. Set sail and she gathers way over a second or two; strike and she carries
it, coasting on. She needs way on to answer the helm, comes round smoothly through each turn and
loses a little speed in it. On screen every hull rides the sea on springs, so she lags, carries
through and overshoots the swell (small hulls lively, a galleon slow and heavy), heels outboard
in a turn and lifts her bow as she gathers way.

The sea has a full **sea state**: wind direction and Beaufort force, gusts you can see coming as
dark patches, a long swell that builds over minutes and outlives the wind, and short chop. Head
seas stop small hulls while big ones shoulder through, leeway sets every hull to leeward, and
full canvas in a gale tears. See [docs/SEA_AND_GUNNERY.md](docs/SEA_AND_GUNNERY.md).

You needn't stand at the wheel the whole way. **Chart a course** (`N`, the chart table by
the wheel, or click the sea on the `M` chart) and the mate sails her there, tacking round the land, and anchors on arrival. Leave
the wheel (`Y`) to walk the deck while she sails, drop anchor (`K`) anywhere, and go over the
side for a swim and a dive. See [docs/VOYAGES.md](docs/VOYAGES.md).

![walking the deck while the mate sails](docs/screenshots/voyage_walking_the_deck.png)

Guns fire only from the sides, as **real 3D shot** that the roll of the sea lays high or low.
Watch the PORT/STBD lamps and time your broadside. Chain shot shreds sails, grape clears decks,
round shot sinks. Shot isn't free: knap it from stones, cast it at a Forge, or have your hands
make it.

**Guns and armor in bronze, iron and steel.** At a Crown hub's shipwright or your own cove's,
recast her guns (they reach further, strike harder, scatter less and reload faster) and plate her
hull (round shot, rams, monsters and heavy seas do less; she's a little slower). The metals come
from copper, tin and iron veins in the islands' rock, smelted at a Forge. Pirates, privateers,
merchants and the Crown's hunters come out of their yards fitted too, and fight by it: a ship
with longer guns stands off out of your reach, one outgunned closes fast, and against a plated
hull a captain chains the rig and boards. Take a steel-gunned pirate and her guns are yours. See
[Ship upgrades](docs/SEA_AND_GUNNERY.md#ship-upgrades-bronze-iron-and-steel).

![sailing into the sun](docs/screenshots/sun_deck.png)

![broadsides in a rough sea](docs/screenshots/broadside_rough_sea.gif)

**Ship damage shows where it lands.** Shot holes ringed with splinters along the side that took
the broadside, smashed rail, canvas holed and ripped and finally hanging in strips. A badly hurt
ship settles and lists toward her lowest holes, smokes from below and burns. Running into another
hull at speed stoves in both (the lighter one worse). See [docs/DAMAGE.md](docs/DAMAGE.md).

| Shot holes | Burning and listing |
|---|---|
| ![shot holes](docs/screenshots/shot_holes.png) | ![burning and listing](docs/screenshots/burning_and_listing.png) |

**Sinking, boarding and loss.** A sunk ship leaves floating crates and a wreck to dive. Board a
slowed ship and fight for her deck with cutlass and guard: win and she's yours, hold and all.
Repel boarders the same way. See [docs/BOARDING.md](docs/BOARDING.md). Lose your own and you
row a longboat; get caught and it's ransom or the plank. There's always a free starter cutter at Vell.

**Death.** The plank is death: you wake at your home Crown hub with an empty pack. Your ship isn't
gone unless she's sunk: whoever took her sails her on with your hold still aboard, and she stays
on your chart until you board her and take her back. Every cove of yours has its colours struck
(a white flag, blinking on the minimap) and is contested for 30 minutes: get your own ship back to
its dock or a pirate band will send a ship to hold it, and rival bands go to war over it.
See [docs/DEATH.md](docs/DEATH.md).

### Weather and freak weather

Wind shifts, swell builds, and storms cross the Deep with a low ceiling of torn cloud, closing
haze, rain and lightning, tearing rigging and scattering ships. Fog banks drift with the wind
and hide ships; currents are fast lanes drawn as moving streaks.

The sea has **freak weather** of its own: **whirlpools** that drag ships round and in toward the
eye, **white squalls** that spike the wind four or five steps out of nowhere, and **rogue
waves**, lone walls of water that knock a ship flat if they catch her beam-on, and can
capsize her. Captains (and your mate) turn into a rogue wave they see coming.
See [docs/WEATHER.md](docs/WEATHER.md).

| A storm coming in | A whirlpool | A rogue wave |
|---|---|---|
| ![storm](docs/screenshots/storm_coming.png) | ![whirlpool](docs/screenshots/whirlpool_overhead.png) | ![rogue wave](docs/screenshots/rogue_wave.png) |

### Monsters

**The kraken** rises only in the worst storms, in open deep water with no land for ~180 m round.
Its arms grip and squeeze the hull and pluck hands off the deck. Some while later a **second set
of arms** comes reaching up the other side: blow them away as they come or it has her in both
sets, heaves, and rolls her clean over. It takes pirates as readily as you, and pirate fleets
berth round its head and fire into it. Killed, it sinks away pale and leaves salvage, always with
its **kraken head** (the one thing the kraken bag needs).

| It grips you | Both sets of arms heaving | A pirate fleet fights it |
|---|---|---|
| ![kraken grips](docs/screenshots/kraken_grips.png) | ![both sets heaving](docs/screenshots/kraken_both_sets_heaving.png) | ![kraken vs pirates](docs/screenshots/kraken_vs_pirates.png) |

**The sea serpent** hunts only on calm nights, out past Crown waters. A long pale back circles
in the dark water, closes, then rears up off one beam to strike over the rail, stove in planks
and snatch a hand. Fire the battery on the side it's reared up on. Now and then it sounds deep
instead and **runs under every ship lying in a row** with its prey, **bucking up under each keel**
in turn, a blow to the bottom planks far worse than a strike over the rail. It gives up at dawn,
when the wind gets up, or in Crown waters. By day, whales roll and spout, dolphins ride your bow
wave, and sharks circle wrecks.

| The serpent rears up | Bucking under a row of keels |
|---|---|
| ![serpent rears](docs/screenshots/serpent_rears_deck.png) | ![serpent bucks](docs/screenshots/serpent_bucks_under_keel.png) |

**The Megalodon** is the most feared thing in the sea: a shark the length of a sloop that roams
the Deep on its own and only ever swims in deep water. It's drawn to **blood in the water** from a
long way off, to ships **fishing** the deep, and to anyone **in the water near the fishing**. When
the **kraken dies** the sea runs red and it always comes, rising up through the blood. It circles
its prey with its fin up, rushes in from below and breaches alongside with its jaws in her, then
sounds and comes round again. It soaks up broadsides (only shot that lands while it's breached
does it real harm), every ship it sinks heals it and sends it into a frenzy after the next one,
and a pirate band of five that stands and fights it is wiped out about 6 times in 10 (the other times it still takes one to three of them down). Run for **shoal
water**: it can't follow you in. Killed, it leaves its **Megalodon teeth**.

**Blood in the water.** Hands cut down by shot or plucked over the side, a ship holed so badly her
wounded bleed out through her, a swimmer a shark has bitten, a ship going down, a monster killed
and the guts thrown back as the crew fish all leave a slick of blood that fades over a couple of
minutes. Sharks smell it, come up from all round and circle it, and a bleeding swimmer is smelled
from much further off.

| Its fin circling you | It breaches alongside | Slain, in its own blood |
|---|---|---|
| ![megalodon fin](docs/screenshots/megalodon_fin.png) | ![megalodon breach](docs/screenshots/megalodon_breach.png) | ![megalodon slain](docs/screenshots/megalodon_slain.png) |

**The ghost ship** sails the late hours (23:00 to 03:00), out past Crown waters. First come long,
low horns far off in the dark; then a pale see-through galleon takes shape out of the mist a
hundred metres off, green lanterns lit and no one at her helm. She fires two or three volleys at
you and any pirates within reach of her guns. Most of it is ghost rounds that burst into cold
mist against the hull, but some of it is real iron. Then her horn sounds once more and she fades
away. She can't be fought, and she keeps her distance however you crack on.

![the ghost ship's broadside](docs/screenshots/ghost_ship_broadside.png)

**The Cyclops** is a land boss. Ashore on an island, now and then, the ground shakes and it
heaves itself up out of a bed of great boulders. It hurls them at the spot you stood on; a
boulder bursts into two halves where it lands, and it throws those too. With no rock left it
tears a tree out of the ground in three heaves and throws that. Every hit is massive, so run when
the rock goes up. Cut it down with blade, spear or bow (twice as hard while it heaves at a tree),
or break its boulders up with an iron pick so it has nothing to throw. Its eye is worth a fortune,
or set it in a **Cyclops-eye headdress** at a Tannery of your own: worn ashore, every beast
within about 22 m bolts from you (`V` takes it off and puts it back on).

| A boulder overhead | Tearing up a tree |
|---|---|
| ![cyclops boulder](docs/screenshots/cyclops_boulder_overhead.png) | ![cyclops tree](docs/screenshots/cyclops_tree_overhead.png) |

Each monster can be switched off, made rarer or commoner, summoned or banished from
**Settings → World**. See [docs/MONSTERS.md](docs/MONSTERS.md).

### Pirate bands

AI pirates muster three at a time on a Crown pier, take a cutter from the dock and sail out to
an island they make home. A bigger hull grows on their beach over time (a Brigantine in ~30
minutes, then a Galleon in ~a day); they row out to crew her and break up the old boat. Up to 15
bands are at sea at once. When a band sets on a ship it decides once whether to **sink her or
take her** (60% take for a real ship with room in its fleet). A medium or large ship that boards
another pirate takes her into its fleet (up to 5 ships), presses some of the beaten crew, puts a
prize crew aboard and sails her home, where the island's pool of idle hands mans her. The fleet's
upgrades and refits queue on the band's one slip.

The **fleet AI** sticks together: shoot any ship of a band and every ship nearby comes about for
you. Bands with a real ship go hunting their rivals. Against the kraken each ship takes its own
berth round the head and lies broadside on; against the serpent they box the hunted ship in so
it rears up between batteries, and hold fire to finish it together. Sink a band's last ship and
its half-built hull is swept off the beach and its island comes free.

**Factions:** bands that claim islands in the same waters either ally or go to war for the
region. A fleet in an alliance that comes under fire sends up a red flare, and every allied fleet
within range comes to its help, so one skirmish can become a full pirate war. Fleets stay at 5
ships and one to an island. Once a day each ship of an alliance's fleet has a 5% chance of
mutiny: an escort breaks away as a band of its own, a flagship takes its whole band out of the
alliance, and either way the mutineers are at war with their old allies.
See [docs/PIRATES.md](docs/PIRATES.md).

**Crown bounties:** sail past a pirate hold to log its coordinates, then post a bounty on it at
any Crown hub's outpost (dock tab 7). Your stake hires a squadron of Crown privateers who sail
out and fight the band. When the band is finished the Crown pays a purse in goods: all of it
if you finished them yourself, half otherwise. See [docs/BOUNTIES.md](docs/BOUNTIES.md).

**Crown stores and privateer companies:** every Crown hub's store holds real stock that the hub,
its general store and the shipyards use up. When a good runs low the Crown posts an order for it
at over the odds (dock tab 8): fill it yourself, or watch the hub's privateer company send a ship
to fetch it. The companies build their own ships out of the store, can be sunk or taken, and go to
war with pirate bands (and bands with them). You can declare war on a company too. See
[docs/PRIVATEERS.md](docs/PRIVATEERS.md).

| A band musters on the pier | Their hull growing on the beach |
|---|---|
| ![muster](docs/screenshots/pirates_muster.png) | ![pirate island](docs/screenshots/pirate_island.png) |

### Fishing

While you sail, **shoals** come up: churned water with fish leaping and **gulls wheeling over
it**. Sail onto one and press `G`: the anchor goes over and the crew line the rails and cast. The
captain can fish too (`R`, then `R` again to strike when the float goes under). Mackerel
inshore, tuna and swordfish out in the Deep. See [docs/FISHING.md](docs/FISHING.md).

![the crew fishing at anchor](docs/screenshots/fishing_anchor.png)

### Swimming and diving

Ashore on an island, walk down the beach into the sea and you swim. Press `Space` to dive and
swim along the seabed among kelp and coral, reef fish, groupers, crabs, octopuses, moray eels,
stingrays, sea turtles, jellyfish and reef sharks. A **breath gauge** runs down while you're
under (more with each Diving level); run out and you black out and lose something from your
pack. Hunt with a **spear**, the only weapon that works under water, grab crabs by hand, and
prise open oysters for **pearls**. See [docs/DIVING.md](docs/DIVING.md).

![the reef](docs/screenshots/dive_reef.png)

### Ashore at the Crown

Dock at a Crown hub (`Enter`) and your ship ties up alongside the pier while you step ashore. You
walk freely over the same 1.5 m tiles ships sail on (they set where you can step, not how you
move). Each hub is a small waterfront town with
the Crown store at the pier head: storage, the barter board, the workbench, the shipwright, the
courier and the **general store**, which sells salt, arrows, weapons, hides and seed for goods.
Beside the store stand the Crown's **Smith**, **Tannery** and **Forge**.

Each hub is a working town, **Crown Cove**, kept to what you come for: the Crown store at the pier
head, the **market** (stalls and a well on the square), the workshops, and the **shipyard**, with
no houses scattered about. Painted **signs** stand at the store, the dock, the market, the
shipyard and each workshop, and a fingerpost at the foot of the street points the way to the
market, the dock and the shipyard; close up, each board's name shows over it. Open the chart near a
hub and a **harbor plan** in its corner marks where everything is, and you. Lamps up the street
light at night, carts and goods stand on the quay, and townsfolk go about their business. Beside
the slip stands the shipyard: a sheerlegs crane, a saw pit, slips where the Crown's privateers
build their own hulls, and stock bays of timber, cordage, sailcloth, ironwork, tar, powder and
victuals that fill and empty with what the Cove's stores really hold. A bare bay flies the Crown's
red "wanted" pennant. See `game/src/cove.rs`.

**The berth is yours.** Ships calling at a hub (haulers, merchants, a pirate band mustering,
privateers putting out) tie up at visitors' berths clear of your **fairway**, the water from your
berth out to sea, and the harbor master warps anything left lying in it out of your way, so you
can always cast off and sail out. See `game/src/world/docking.rs`.

| Crown Cove | The yard, stocked and run low |
|---|---|
| ![waterfront](docs/screenshots/cove_waterfront.png) | ![stock](docs/screenshots/cove_stock_full_low.png) |

| Houses cleared: before and after | Signs up the street | The harbor plan on the chart |
|---|---|---|
| ![houses cleared](docs/screenshots/cove_houses_cleared.png) | ![signs](docs/screenshots/cove_signs.png) | ![harbor plan](docs/screenshots/chart_harbor_plan.png) |

| The pier | The store counter | The general store |
|---|---|---|
| ![pier](docs/screenshots/walk_the_pier.png) | ![store counter](docs/screenshots/store_counter.png) | ![general store](docs/screenshots/general_store.png) |

### Islands, biomes and landforms

Lie off any island, press `L` and you row ashore. Every island has a **biome** (temperate,
boreal, tropical, arid, volcanic) and a **landform** (rolling hills, a ridge, a mesa, a
caldera, twin peaks or low-lying flats), and across it **zones** of ground: beach, dunes, marsh,
meadow, woods, jungle, heath, scrub, highland, peak, ash fields and salt flats. The zones set what
grows, which animals roam, where ore veins lie and how well crops do. Rowing ashore reads you the
land ("a caldera (volcanic), mostly ash field and peak; rich farmland").
See [docs/WORLD_MAP.md](docs/WORLD_MAP.md#island-landscapes).

| A caldera from above | Ashore on a ridge island |
|---|---|
| ![caldera](docs/screenshots/caldera.png) | ![ridge ashore](docs/screenshots/ridge_ashore.png) |

### Foraging, fruit and hunting

Branches lie under the trees, stones in the grass, and tall grass in the meadows is your twine.
Islands carry **apple trees**, **coconut palms**, berry and lime bushes; pick a tree bare and it
fruits again, fell it and its fruit is gone for good. Hunt goats, boars, deer, crabs and turtles,
and out in the Deep **big game** (bears, wolves, wild oxen, elk, seals, crocodiles, jaguars,
monitor lizards and hyenas) for meat, **hides**, **fur**, **sealskin** and **scaled hide**. Each
beast has a temper: most run from you and only fight back when hurt or cornered, but bears,
wolves, jaguars, crocodiles and hyenas come for you on sight, and wolves and hyenas hunt in
packs. Throw a bolas to snare an animal's legs. Lay out a **farm plot**, sow it and it grows food. See [docs/GEAR.md](docs/GEAR.md).

| An apple tree | Felling a pine | A ripe farm plot |
|---|---|---|
| ![apple tree](docs/screenshots/apple_tree.png) | ![chopping](docs/screenshots/chopping.png) | ![plot ripe](docs/screenshots/plot_ripe.png) |

### Weight, haul and spoilage

Every good weighs something: timber and iron are heavy, cloth, shot and food light. A ship hauls
only so much (a cutter 80, a sloop 120, a lugger 180, a galleon 600), so a hold of logs leaves no
room for the catch. On foot you have 20 slots and carry 20 weight (more with a bag), and a log
or a pig of iron is too heavy to shoulder: knock up a **wheelbarrow** to move it. Food
**spoils**: fish loses about 1% a minute (half a catch in about 70 minutes), meat and berries
go off in your pack. **Salt** keeps it, and it's sold only by the salt merchant on the Crown barter boards
and the general store. See [docs/WEIGHT_AND_FOOD.md](docs/WEIGHT_AND_FOOD.md).

### Mining, ores and pick tiers

Swing a pick at any rock for **stone** and, with luck, **iron ore**. Rocks on the Deep islands
can be **ore veins**, streaked with colour by the country they're in: iron, sulfur, saltpeter,
copper, tin and the blue **deep-vein lode** of the big Isles and Strongholds. The picks are a
ladder: a wooden pick only chips stone, a **stone pick** breaks iron veins, an **iron pick**
opens copper, tin, sulfur and saltpeter, and only a **steel pick** opens the deep-vein lode. The
Forge smelts the ore. See [docs/CRAFTING.md](docs/CRAFTING.md#2b-breaking-rock-and-ore-veins-).

### Crafting stations and the Crown cap

Press `K` anywhere ashore to craft by hand: wooden and stone tools, the wheelbarrow, knapped
shot, cloth armor, the grass satchel, bows, arrows and spears. Bigger work needs a station, each
with its own skill that unlocks its recipes:

- **Smith** (Smithing): iron and steel tools, the sword, metal armor, and the Tannery and Forge
  themselves.
- **Tannery** (Tanning): leather, hide, fur and scale armor, the hide pack, the kraken bag, bolas, the Cyclops-eye headdress.
- **Forge** (Founding): smelts ore into iron, copper, tin and deep-vein iron, burns charcoal,
  makes bronze and steel, casts shot and cannon.

Every Crown hub has all three, but **the Crown is capped at the first ship tier**: its stations
make only the starter rows (iron, shot, iron tools, leather, early armor). The Deep metals,
cannon for bigger hulls and late armor are made only at a station **of your own**, put up
anywhere ashore out of Crown waters (the Smith by hand, the Tannery and Forge at a Smith). The
[item table](#item-table) below lists every recipe by where it's made.
See [docs/CRAFTING.md](docs/CRAFTING.md).

| The Crown's Smith | The Forge's menu |
|---|---|
| ![smith](docs/screenshots/smith.png) | ![forge menu](docs/screenshots/forge_menu.png) |

### Tools wear out, armor and bags

**Tools wear out.** Every axe, pick, blade, spear and bow has so many uses in it, shown as a bar
under it in the pack; at zero it shatters. The ladder runs wood (30 uses), stone (80), iron
(200) and steel (400), and better tools work better too.

**Armor** comes in eight suits, one worn at a time: cloth, hide, fur, scale, then the metals as
your picks open them up: **bronze**, iron **mail**, steel **plate** and **deep-iron plate**.
Better armor guards more (boarding strength, less hurt in a fight on deck, less from the
Cyclops) and weighs more.

**Bags** add slots and carry weight, each sewn from the one before: grass satchel, hide pack,
sailcloth rucksack and, at the top, the **kraken bag**, which can't be made without the head of
a slain kraken. **Captain's levels**, earned by everything you do, unlock better gear.
See [docs/GEAR.md](docs/GEAR.md).

![worn tools in the pack](docs/screenshots/worn_tools.png)

### Building ships

Fell trees for pine timber and hand the logs to the shipwright by the slip: lay a keel and the
hull goes up as you bring materials, ribs to planking to masts, until she launches. The Crown
builds only the Cutter and Lugger; real ships (Sloop, Schooner, Brigantine, Frigate, Galleon)
come from island yards in the Deep, capped by the island's tier.

| A lugger on the slip | A lugger and a schooner |
|---|---|
| ![slip](docs/screenshots/slip.png) | ![lugger and schooner](docs/screenshots/lugger_and_schooner.png) |

### Shipmates and mutiny

Two named hands sign on when you cast off in a ship of your own. Keep them fed from the hold
(fish first, before it turns, then rations) or they grow mutinous, and in the end come aft with
cutlasses to take the ship: you fight them at the helm (`Space` swing, `Shift` guard a raised
blade). Lose and they put you in the longboat and sail her off as pirates. Send them ashore
(`O`) to gather stones and knap shot, or to work your cove's fields. See [docs/CREW.md](docs/CREW.md).

![a mutiny at the helm](docs/screenshots/mutiny_fight.png)

### Your cove: claiming, farms, refits, raids and your fleet

Plant your flag on an island in the Deep (`P`, with the materials in the hold) and it's your
**cove**, with a warehouse that can be plundered if it falls. You pay for everything; the
pirates don't.

- **Fields** grow grain, hemp, cotton and cane, each better in some biomes and on some ground.
- **Refits** by your own shipwrights: double planking, an enlarged hold, a racing rig, wide
  gunports and copper sheathing, two levels each, the second wanting metals off your Forge.
- **Raids**: pirate bands come for half your warehouse, your ripe crops and any ship left
  moored. A stockade and a shore battery help.
- **Your fleet**: up to two consorts sail with you (three ships against a band's five), follow
  you or guard the cove, and their crews eat from their own holds.

See [docs/HOLDINGS.md](docs/HOLDINGS.md).

| Fields on your isle | The Refits tab |
|---|---|
| ![cove fields](docs/screenshots/cove_fields.png) | ![refits](docs/screenshots/refits_tab.png) |
| **Sailing in company** | **Raiders at your cove** |
| ![sailing in company](docs/screenshots/sailing_in_company.png) | ![raiders](docs/screenshots/raiders_ashore.png) |

### Trade, the chart and your captain

There is no money: the Crown barter board at each hub trades goods for goods, with a small tax in
kind, and NPC traders post and fill offers. `M` opens the chart of the known seas: islands you
haven't sailed to are unexplored haze until you log them, and it shows your coordinates
([docs/BOUNTIES.md](docs/BOUNTIES.md)). `Tab` opens the
captain's log with your 14 skills (Navigation, Lookout, Command, Gunnery, Cutlass, Diving,
Fishing, Logging, Mining, Farming, Shipwrighting, Founding, Smithing, Tanning), your record and
the demo objectives.

| The chart | The captain's log |
|---|---|
| ![chart](docs/screenshots/chart.png) | ![captain's log](docs/screenshots/captain_log.png) |

## Item table

Everything you can make or buy, grouped by where it's made. At a station, rows are split into
what the Crown's own stations make (the starter tier) and what needs a station of your own.
Generated from the data tables; to refresh it after changing a recipe, run
`cargo run --release --example itemtable -- --write README.md`.

<!-- items:begin -->
<!-- Generated by `cargo run --release --example itemtable -- --write README.md` from crafting::CRAFTS, world::RECIPES and gear::WARES. Edit those, not this block. -->

#### By hand

Made anywhere from what you carry: press `K` anywhere ashore.

| Item | Made from | Captain's level |
|---|---|---|
| Wooden axe | 2 branch, 1 grass twine | 1 |
| Wooden pick | 2 branch, 2 grass twine | 1 |
| Stone axe | 2 branch, 1 stone, 2 grass twine | 1 |
| Stone pick | 2 branch, 2 stone, 3 grass twine | 1 |
| Farm plot | 4 branch, 2 stone, 3 grass twine | 1 |
| Wheelbarrow | 6 branch, 2 stone, 3 grass twine | 1 |
| Round shot x2 | 3 stone | 1 |
| Grapeshot x3 | 2 stone, 2 grass twine | 1 |
| Grass satchel | 8 grass twine, 1 branch | 1 |
| Sailcloth rucksack | 3 sailcloth, 2 rope, 2 hide | 10 |
| Cloth armor | 2 sailcloth, 3 grass twine | 2 |
| Bow | 2 branch, 3 grass twine | 2 |
| Spear | 2 branch, 1 stone, 2 grass twine | 2 |
| Arrows x10 | 2 branch, 1 stone, 1 grass twine | 2 |
| Salted meat x3 | 3 meat, 1 salt | 1 |
| Smith (station) | 2 pine timber, 6 stone, 4 grass twine | 2 |

#### Smith

An anvil and a bench: metal tools, blades, plate armor, and stone and wood structures. Trains and unlocks with **Smithing**.

*At the Crown's stations and your own*

| Item | Made from | Captain's level | Smithing |
|---|---|---|---|
| Iron axe | 2 iron, 1 branch | 3 | 1 |
| Iron pick | 2 iron, 1 branch | 3 | 2 |
| Sword | 3 iron, 1 hide | 5 | 4 |
| Long glass (spyglass upgrade) | 3 copper, 1 leather | 3 | 3 |
| Bronze-bound glass (spyglass upgrade) | 3 bronze, 1 leather, 1 pearl | 6 | 5 |
| Admiral's glass (spyglass upgrade) | 2 steel, 2 bronze, 2 pearl | 10 | 8 |
| Tannery (station) | 3 pine timber, 2 rope, 2 stone | 2 | 1 |
| Forge (station) | 12 stone, 2 pine timber, 1 iron | 3 | 2 |

*Only at a station of your own (the Crown is capped)*

| Item | Made from | Captain's level | Smithing |
|---|---|---|---|
| Steel pick | 2 steel, 1 branch, 1 leather | 6 | 9 |
| Bronze armor | 4 bronze, 2 leather | 7 | 6 |
| Mail armor | 5 iron, 2 leather | 8 | 9 |
| Plate armor | 4 steel, 2 hide | 10 | 12 |
| Deep-iron plate | 4 deep-vein iron, 2 steel, 2 leather | 14 | 16 |

#### Tannery

A frame for stretching skins and a tanning pit: hide and fur armor, packs, bolas. Trains and unlocks with **Tanning**.

*At the Crown's stations and your own*

| Item | Made from | Captain's level | Tanning |
|---|---|---|---|
| Hide pack | 4 hide, 4 grass twine | 5 | 1 |
| Bolas x2 | 3 stone, 1 hide | 2 | 2 |
| Hide armor | 5 hide, 2 grass twine | 4 | 3 |
| Leather (tan leather) | 2 hide, 1 branch | 2 | 1 |
| Leather (tan sealskin) | 1 sealskin | 2 | 2 |

*Only at a station of your own (the Crown is capped)*

| Item | Made from | Captain's level | Tanning |
|---|---|---|---|
| Fur armor | 4 fur, 2 hide | 6 | 6 |
| Scale armor | 4 scaled hide, 2 leather | 8 | 8 |
| Cyclops-eye headdress | 1 cyclops eye, 2 leather, 1 hide, 4 grass twine | 8 | 5 |
| Kraken bag | 1 kraken head, 2 silk canvas, 4 rope | 20 | 5 |

#### Forge

A stone furnace and bellows: smelts ore, makes steel, casts shot and cannon. Trains and unlocks with **Founding**.

*At the Crown's stations and your own*

| Item | Made from | Captain's level | Founding |
|---|---|---|---|
| Charcoal x3 | 2 pine timber | 1 | 1 |
| Iron | 2 iron ore, 1 charcoal | 1 | 1 |
| Round shot x6 | 1 iron | 1 | 1 |
| Grapeshot x6 | 1 iron | 1 | 1 |
| Chain shot x4 | 1 iron, 1 rope | 1 | 3 |

*Only at a station of your own (the Crown is capped)*

| Item | Made from | Captain's level | Founding |
|---|---|---|---|
| Deep-vein iron | 2 deep-vein ore, 2 charcoal | 8 | 10 |
| Copper | 2 copper ore, 1 charcoal | 3 | 3 |
| Tin | 2 tin ore, 1 charcoal | 3 | 3 |
| Bronze x2 | 2 copper, 1 tin, 1 charcoal | 4 | 5 |
| Steel | 2 iron, 2 charcoal | 5 | 8 |
| Cannon (found a cannon) | 6 iron, 1 pine timber | 1 | 1 |
| Cannon (found a bronze gun) | 4 bronze, 1 pine timber | 6 | 6 |

#### Hub workbench

Ship's stores and food, worked in bulk from hub storage at the workbench in any Crown store.

| Item | Made from | Trains |
|---|---|---|
| Rope | 2 hemp | Shipwrighting |
| Sailcloth | 2 cotton | Shipwrighting |
| Pine tar | 2 pine timber | Shipwrighting |
| Powder x6 | 2 saltpeter, 1 sulfur, 1 pine timber | Founding |
| Rum | 3 sugar cane | Farming |
| Rations x2 (pack rations) | 3 fish | Fishing |
| Rations x2 (bake ship's biscuit) | 1 sugar cane, 1 fish | Farming |
| Rations x2 (bake hardtack) | 3 grain | Farming |

#### Crown general store

Bought, not made: paid in goods from hub storage or the moored hold.

| Item | Costs | Captain's level |
|---|---|---|
| Salt x2 | 3 pine timber | 1 |
| Arrows x20 | 2 pine timber | 1 |
| Bow | 3 pine timber | 2 |
| Spear | 2 pine timber, 1 iron | 2 |
| Iron axe | 2 iron, 1 pine timber | 3 |
| Sword | 4 iron, 1 pine timber | 5 |
| Hide x2 | 4 fish | 1 |
| Wheelbarrow | 4 pine timber | 1 |
| Salted meat x4 | 4 fish, 1 salt | 1 |
| Grain x4 | 2 pine timber | 1 |
<!-- items:end -->

## Controls

**At sea**

| Key | Action |
|---|---|
| A/D | the wheel: tap for a touch of helm, hold to put it hard over. She sails any heading, comes round slower in big hulls and with no way on, and keeps swinging a moment after you let go |
| W/S | more / less sail (furled, half, full): she gathers way and carries it, she doesn't jump to speed |
| ←/→ · ↑/↓ | look about · look up at the sails / down at the deck |
| hold right mouse | look about freely with the mouse; the ship holds her course. Let go and the view stays there; tap the button to ease it back |
| I | raise / lower the spyglass (every captain has one): arrows or right mouse swing it, wheel or PageUp/PageDown draw it out (2x to 8x), Esc lowers it. You see 2.5x as far through it, up to 4.5x with its upgrades (not through fog) |
| C | camera: deck (default) → follow → free → overhead |
| Q / E | fire port / starboard broadside (time it to the roll: watch the PORT/STBD lamps) |
| Space | fire whichever side bears |
| 1 2 3 | round / chain / grape shot |
| B | board a slowed ship (or cut loose); seize an enemy captain's longboat |
| G | gather at an islet, dive a wreck, drop anchor on a shoal (look for the gulls), or fish over the side |
| R | at anchor on a shoal: cast your own rod · strike when the float goes under · reel in |
| P | plant a flag on an unclaimed island (15 Pine + 10 Hemp in the hold for an Islet) |
| F | signal flare for the inbound courier (in the Fringe, just outside Crown waters) |
| Esc > Crown escort | at sea in Crown waters: an escort out to the Deep; in the Fringe: an escort home to harbor |
| T / U / X | prize alongside: take command / plunder hold / scuttle · T alongside a consort: shift your flag to her |
| J · V | a derelict ship of yours alongside joins your fleet (3 ships at most) · consorts follow you / guard your cove |
| Enter | dock at any of the four Crown hubs, or at your own cove |
| L | drop anchor and row ashore on the island you're lying off |
| N | chart a course: pick a port, island or spot on the chart and the mate sails her there ([docs/VOYAGES.md](docs/VOYAGES.md)) |
| Y | leave the wheel and walk the deck (the mate holds her course) |
| K | let go / weigh the anchor (anchored, you can go over the side for a swim) |
| O | shipmates: stay with the ship / make shot / work your cove's fields |
| Space · Shift | in a boarding or a mutiny: swing your cutlass · guard a raised blade |
| Z · PageUp/PageDown | deck camera near / default / far · nudge it |
| M · Tab · H | chart · captain's log · help |
| Esc | cast off / pause menu |

**On foot**

| Key | Action |
|---|---|
| W A S D | walk freely in any direction (relative to the camera) · hold Shift to run |
| arrows | swing the camera round you |
| hold right mouse | look about with the mouse while you stand your ground; let go and the view stays there, tap to ease it back |
| I | raise / lower the spyglass: you stand still and look (see At sea) |
| E | the thing in front of you: pick up a branch or stone, pull grass, pick fruit, chop a tree, mine a rock, hunt or throw a bolas, work a plot, use a station, enter the store, talk to the shipwright, take the helm, row back to your ship |
| K | craft: by hand, plus the recipes of any station you're standing at (Shift+Enter makes several) |
| O | shipmates ashore: gather and knap shot / stay aboard |
| Space | in the sea: dive / come up (E spears, grabs or opens an oyster) |
| E (on your deck at sea) | take the wheel · chart table · capstan (anchor) · go over the side at a rail · in the water by her side: climb back aboard |
| V | take off / put on the Cyclops-eye headdress |
| Esc | pause menu (in the store: back outside) |

**In port:** `1-6` or `Q/E` switch tabs, `↑/↓` select, `←/→` move goods (Shift = 10), `Enter`
act, `R` restock supplies, `X` unload cargo, `N` post a barter offer.

## Settings

`Esc` opens the pause menu: **Resume, Settings, Save game, Load game, Controls, Quit to desktop**.
Settings are saved as you change them, in `saltgrave.cfg` next to where you run the game.

The settings screen has six tabs. `Q`/`E`, `Tab` or `PageUp`/`PageDown` switch tabs, `↑/↓`
choose, `←/→` change, `Enter` toggles or runs. The mouse works too: hover to choose, click a tab,
click a row to change it (right-click steps back), click along a slider to set it, and the wheel
scrolls. Each tab ends with **Reset this tab to defaults**, and the line under the list says what
the chosen setting does.

| Tab | Setting | Range |
|---|---|---|
| Display | Graphics quality | **Low** 640x360, **High** 1280x720 (default), **Ultra** 1920x1080 with a finer swell mesh |
| | Brightness | 50% to 150% (a gamma curve on the world; menus and HUD stay as they are) |
| | Frame rate limit | 30, 60 (default), 120, 144 fps or no cap |
| | Show frame rate | fps, frame time and resolution, top left |
| | Window size, Borderless window | 640x360 to 2560x1440; borderless at your screen's size plays like fullscreen |
| | Rain, Lightning flashes, Storm darkening, Sun and glare, Night darkness | on/off, or off / soft / full |
| | Atmosphere: filmic color, bloom, sun shafts and soft corners | off / soft / full (default) |
| Audio | Master, Music, Effects, Ambience, Interface | 0 to 100% in tenths |
| | Mute when the window is behind | off by default |
| Controls | Mouse look speed, Arrow key look speed | 0.25x to 3x |
| | Invert mouse up/down, Key hints (the reminders along the bottom) | on/off |
| Camera | Starting camera | Deck (first person), Follow (astern), Free (OSRS), Overhead (`C` still cycles them) |
| | Deck camera distance | near … far. In play, `Z` steps near / default / far and `PageUp`/`PageDown` nudge it |
| | Field of view | 50 to 90 degrees on deck and on foot (64 as designed) |
| | Ride the deck: how much the view rolls and pitches with your ship | level … 100% (60% as designed) |
| World | Freak weather; Kraken, sea serpent, Cyclops, ghost ship and Megalodon | on or off, and how often |
| Debug | Debug menu: a panel in play (F3 folds it) with the clock, monsters called on you, pirates, teleport by the chart, god mode, goods and gear, the weather, and a chart that shows every ship and monster | on/off |

![settings](docs/screenshots/settings.png)

### Saving the game

The whole game is saved: your captain, pack, skills and hub storage, every ship at sea and its
hold, your fleet, your coves and their 30-minute contests, ships you've lost to a band, the
pirate bands, their fleets, alliances and wars, bounties, your island log, the weather, the time
of day, and any monster that's up, mid-fight.

- **Esc > Save game** saves to `saltgrave.sav`; **Esc > Load game** loads it (the game you leave
  is autosaved first, so nothing is lost).
- The game **autosaves** to `saltgrave_auto.sav` when you quit (however the window closes) and
  every 5 minutes of play.
- The title screen shows the latest save: **Enter** continues it, **N** starts a new game.

How saves work, and what to do when you add state: [docs/SAVES.md](docs/SAVES.md).

| Low (640x360) | Ultra |
|---|---|
| ![low](docs/screenshots/quality_low.png) | ![ultra](docs/screenshots/quality_ultra.png) |

## The world and its rules

**World and zones.** A seeded, capped world with **the Crown at its heart**: four Crown hubs
(Aldmere, Vell, Castavara, Cindermark) share one safe core of shallow water, each on its own
island with a real-scale harbor town. Everything outside is **the Deep**, lawless in every
direction, divided into named regions (Timberlands, Iron Coast, Smoking Isles, Guano Keys…) and
archipelagos of Islets, Isles and Strongholds. The **Fringe** near the Crown is busy and cheap,
the **Reaches** hold the Isles and every Stronghold, the outer **Wilds** are expedition country,
and the **Storm Wall** caps the world. Archipelagos open in **waves** from under the fog. The
same generator builds the full GDD-scale server world (~180 claimable islands, ~33 min from hub
to the Storm Wall) or the 10 km demo. See [docs/WORLD_MAP.md](docs/WORLD_MAP.md).

![the world at launch](docs/maps/server_wave1.png)

- **Crown waters**: no PvP. Guns are lashed and nobody can attack you.
- **Shallows set the cap**: deep-draft hulls (the Galleon) can't cross the shallows and must use
  the buoyed **shipping lane**, which is open PvP the whole way in.
- An NPC **galleon convoy** periodically runs a lane to trade.

**Death and loss.** A sunk ship's cargo splits 25% floating as wreckage crates, 25% left in the
hull for divers and 50% lost; the hull is always lost. Boarding works only on a slowed ship,
and you fight it on deck; win and you take the whole ship and hold. Lose your ship and you row; a pirate who catches you
offers ransom or the plank. A ship taken from you is never deleted: take her back. Dying opens a
30-minute contest for your coves (see [docs/DEATH.md](docs/DEATH.md)).

**Courier fleet.** An outbound drop at a random point in the Deep with ~60 s of cover, from a hub's
courier desk or, at sea in Crown waters, **Esc > Crown escort out to the Deep**. Inbound by flare
(`F`) or **Esc > Crown escort home to harbor** anywhere in the Fringe (the band just outside the
Reef Line, where the courier drops you). Either way the escort comes alongside in ~5 s; it won't
come while you're grappled, sinking, overboard or have been hit in the last ~30 s, and turns back
if a fight starts while it's on its way. One trip per cooldown (shared both ways), light holds only.

**Economy (no currency).** Storage at every hub that can't be raided, but goods don't teleport
between hubs. Each hub has its own barter board and prices, with item-for-item offers in escrow,
partial fills, and a ~1% tax in kind. Sinks are shot and powder, crew food, repairs, ship loss
and the tax.

**Building.** Raw goods come in three grades: **starter** (pine, hemp, cotton, cane, iron sand),
**Deep** (hardwood, iron, copper, tin, sulfur, saltpeter) and **rare** (ironwood, deep-vein iron,
silk canvas). The island's tier caps its yard: Islet → Brigantine, Isle → Frigate (needs
ironwood), Stronghold → Galleon (needs deep-vein iron and silk).

**Skills.** 14 OSRS-style skills trained by doing, never lost on death, each with small,
horizontal bonuses. **Demo objectives** (`Tab`) walk you through the loop.

**Demo scaling.** Timers are scaled for a 20-minute session: courier cooldown 4 min, lane flag
30 s, skills train at 3×, and the fog lifts on a new wave every 15 minutes. These are constants
at the top of `game/src/world/mod.rs`; the world sizes are `WorldSpec::demo()` and
`WorldSpec::full()` in `game/src/atlas.rs`.

**Not in this slice yet:** multiplayer and netcode, deck melee beyond the mutiny, siege timers
and cove upkeep, player-run exchanges, the Man-o'-War, autosail, and cartography.

## How it's drawn

Everything is real 3D in a software renderer: per-pixel sea and sky, lit island meshes, and
procedural low-poly ships, crew, creatures and props as clipped, depth-buffered triangles
(`game/src/render/`).

- **Resolution.** The world is drawn at 1280x720. The HUD is laid out on a 640x360 grid so the
  3D stays sharp and the pixel font stays chunky.
- **Swells you can see.** Round the camera the sea is a smooth-shaded mesh built from the same
  wave field the ships float on and the guns feel, so a hull sits *in* the water. Each vertex is
  lit by the slope round it, crests glow green-blue where light shows through them, and the
  water mirrors the sky more the flatter you look across it (Fresnel), so the far sea melts
  into the horizon.
- **Smooth-shaded islands.** Hills are lit per corner and hazed by each corner's own distance,
  so slopes read as rounded and distant land fades without seams.
- **A real stride.** On foot, legs swing from the hip and bend at the knee, the lifted foot
  clears the ground and the planted one doesn't slide; the body rises and dips with each
  step, a runner leans in and pumps their arms, and the camera eases over bumps.
- **Weather and night.** Drifting cumulus in fair weather; a storm brings a low ceiling of torn
  cloud and closing haze. By night the stars and moon come out and every ship shows a lantern.
- **Under water.** Diving switches to a tinted, fogged seabed with kelp, coral and reef life.
- **Damage.** Holes, torn canvas, fire and list are drawn on each hull from its damage state.
- **Afloat.** Hulls roll on past the slope of the sea and pitch into the swells on springs,
  and the deck camera rides that motion, horizon and all; the sea and sky are drawn level and
  turned with the view. A bow driving down into a sea throws sheets of spray and mist.
- **Atmosphere.** Models are lit warm where the sun strikes and cool in the shade; a cold
  green-slate sea and a grey-blue haze soften the distance early. Over the finished frame, a
  bloom pass lets bright things glow, light pours from the sun in shafts, and a filmic grade
  (a gentle S-curve, a little color drained, cool shadows and warm highlights, falling corners)
  gives a moody northern look (`render/post.rs`).

## How it sounds

There are no sound files: every sound is made in code by a small synth in the engine
(`engine/src/audio.rs`), from oscillators, filtered noise, envelopes, pitch glides and an echo
off the water. `game/src/audio/` decides what plays, from the world's events, from what the
captain does, and from watching the world each frame, and places it by distance and bearing
from the camera. Four volume sliders sit under the master: **effects**, **ambience**,
**music** and **interface**.

- **Ambience.** Wind that rises and gusts with the Beaufort force, surf that swells and falls,
  rain and a low roar under the storm, the roar of a nearby whirlpool, the water rushing past
  your hull as she gathers way, and your timbers creaking in a seaway. Under water it all goes
  thick and dull.
- **The Crown harbours.** A murmur of voices on the quay, gulls over the pier, the shipwright's
  hammer at the slip, moored hulls creaking, a bell now and then; the shop door's bell.
- **The islands.** Each country has its own voice, by day and by night: songbirds in the
  temperate woods, parrots and jungle birds in the tropics, crows in the north and on the burnt
  ground (and the volcano grumbling), cicadas in the dry scrub; frogs, owls and crickets at night.
- **Beasts.** All fourteen have their own voice: the goat's bleat, the boar's grunts, the
  crab's clicking, the turtle's hiss, the deer's bark, the bear's growl, the seal's "ork", the
  ox's bellow, the crocodile's rumble, the lizard's hiss, the wolf's howl, the jaguar's rasping
  "saw", the elk's bugle and the hyena's whoop. Each calls now and then, cries out when it bolts,
  snarls when it turns on you, yelps when struck and falls with a thump; bites, kicks and
  gorings land with their own sound.
- **Sea life.** Whales blow when they surface and sing (best heard under water), dolphins
  chatter and splash as they leap at the bow, gulls cry over the shoals.
- **Guns.** A broadside is a ragged roll of reports with a rumble under it; shot thuds into
  timber, glances off, or plunges into the sea. Each side's guns rumble as they're run out
  loaded. Steel clashes at the rail when you board, after the grapples and the boarders' roar.
- **Your ship.** Canvas shaking out and lines running through the blocks as sail is made or
  taken in, the anchor cable roaring out (or weighed link by link), iron shot knocking as you
  change it, the keel grinding aground, sails ripping, fenders and lines coming alongside.
- **Weather.** Thunder follows each lightning flash, sooner and sharper the nearer the storm.
  A rogue wave roars before it arrives and a squall comes in on a rising gust.
- **Monsters.** The ghost ship's long low horns echo out of the dark, her crew wails as she runs
  out her guns, whispers drift off her while she lies there, and she sighs into the mist. The
  kraken heaves up out of the deep, its arms slap onto the hull, she groans in its grip, and it
  groans when hit. The serpent hisses as it circles, screams as it rears and sounds with a great
  splash. The Cyclops roars awake, shakes the ground with every stride, strains and tears roots
  as it wrenches up rocks and trees, grunts as it hurls them and bellows when struck. The
  Megalodon is all water: a deep pulse as its fin breaks the surface, a surge as it rushes in,
  then the breach and the crunch of timber. Each dies with a long groan.
- **On foot.** Footsteps on sand, earth, rock, cobbles, planks and in the shallows (heavier
  running); swimming strokes, ducking under, bubbles, a gasp as you come up, your heart pounding
  when your breath runs short. The axe biting and the tree coming down, the pick ringing and ore
  breaking free, hammer on anvil at the Smith, scraping hides at the Tannery, the Forge's
  bellows, a spade in the soil, the bow's twang, the spear's thrust, the bolas whirling, blows
  landing or missing, prising an oyster, oars, hauling yourself aboard, your grunt when you're hurt.
- **Fishing.** The cast and the float landing, the float bobbing under, the reel and the fish
  flapping on deck as you or your hands land one.
- **The ship's company.** The ship's bell rings the watches; the bosun's pipe when you give the
  hands an order; an angry crowd and the alarm bell at a mutiny, the alarm when your cove is
  raided, a slow knell when you die.
- **Music.** The title has its own sea song. In play the score is made up as you go, in the mood
  of where you are, with long rests so the sea is heard: a fiddle over a drone at sea, a slow
  flute at night, a plucked dockside jig in harbour, a marimba ashore, slow sliding tones under
  water. When a monster, a boarding, a mutiny or a beast comes for you, a low ostinato and drums
  take over until it's done.
- **The interface.** Soft clicks as you move through menus and tabs, a chime to confirm, a dull
  blip when something can't be done, a falling tone for bad news, coins and goods for a trade,
  paper for the chart and the map, the shop bell, and two bells as you set sail from the title.

`cargo run --release --example soundboard` renders every sound, cue, beast, ambience and mood
of music to WAV files in `shots/sounds/`, to hear them without playing.

## Architecture

```
engine/      zero-dep engine: gfx.rs (triangles, polys, blending, text), math.rs (Dir8, Iso, noise),
             clock.rs (fixed tick accumulator), input.rs, rng.rs (SplitMix64), font.rs, png.rs,
             audio.rs (synth voices, ambience beds, echo, mixer)
game/src/
  world/     authoritative tick: mod.rs (World, World::step and the order systems run in),
             movement.rs, battle.rs, boarding.rs, salvage.rs, courier.rs, docking.rs, building.rs
  events.rs  what the world tells the client each tick
  items.rs   the item registry: one ItemDef row per good
  sea.rs, weather.rs, freak.rs   sea state, storms and fog, whirlpools / squalls / rogue waves
  gunnery.rs, combat.rs, damage.rs   3D ballistics, broadsides, visible damage and ramming
  monsters/  kraken.rs, serpent.rs, cyclops.rs, ghost_ship.rs; MonsterCfg
  sealife.rs, reef.rs, wildlife.rs   whales and sharks, reef life, land animals and big game
  ai/        NPC captains: roles.rs (ROLES: one row per role, her brain and doctrine; merchants,
             lane hauler and escort, longboats), tactics.rs (shared blocks: targets, engage by
             Doctrine, station keeping), nav.rs (A*, wind-aware steering), population.rs
  pirates.rs pirate bands: muster, home island, growing hulls, fleets and fleet tactics
  prizes.rs  sink or take, how boardings between pirates end, prize crews and island hand pools
  crew.rs    shipmates, hunger, mutiny, work ashore
  fishing.rs, diving.rs   shoals and rods; swimming, breath and oyster beds
  forage.rs  gathering, carrying, felling, fruit trees, hunting, farm plots
  mining.rs  rocks, ore veins and the pick ladder
  crafting.rs one recipe table (CRAFTS), the stations, armor
  tools.rs   tool wear
  upgrades.rs ship upgrades: GUNS and PLATES (stock, bronze, iron, steel), NPC OUTFITS
  gear.rs    bags, weapons, salting, captain's level, the general store
  holdings.rs your cove: fields, refits, raids, defences, your fleet
  larder.rs  food spoiling and salt
  shipyard.rs the Crown slipway
  atlas.rs, terrain.rs, landscape.rs   world layout, the rasterized map, landforms and zones
  economy.rs barter boards, escrow, tax, NPC traders
  clock.rs, settings.rs, menu.rs, skills.rs, ship.rs, walk.rs
  save/      saving and loading the game (format, which state is saved)
  render/    the frame, cameras, water, weather, underwater, HUD, chart, fx,
             models/ (ship, people, props, sealife, scars), monsters/ (kraken, serpent, cyclops, ghost_ship)
  game/      client: mod.rs (Game, frame loop), sailing.rs, on_foot.rs, dock.rs (input -> intents),
             screens.rs, dock_panels.rs (menus and panels), saving.rs (save, load, autosave)
  audio.rs   what plays when: world events and weather to synth commands, placed by the camera
native/      minifb window, cpal sound output (sound.rs)
```

Adding an item, recipe, system, monster, panel or setting: see
[docs/ADDING_FEATURES.md](docs/ADDING_FEATURES.md).

The simulation is **deterministic and server-shaped**. The client only produces `Intent`s, the
world consumes them once per 0.6 s tick, and rendering interpolates between the previous and
current tick. `cargo test` includes a determinism check. Swapping the in-process world for a
remote one is a matter of sending intents over a socket.

## Headless tools and screenshots

`game/examples/` drives the real game with synthetic input and writes PNGs, so every screenshot
in this README can be regenerated: `cargo run --release --example <name> -- <out_dir>`.

| Example | Captures |
|---|---|
| `shots`, `tour` | the core loop: title, harbor, store tabs, courier, a fight, chart, captain's log |
| `lookshots` | the sun, a storm coming in, the kraken from the deck, each graphics preset, the menus |
| `seashots` | sea states and broadsides, plus frame sequences (the GIF above) |
| `deckshots` | the deck camera on each hull size |
| `seafeel` | the look and the ship's motion: the harbor, a fair day into the sun, a beam sea rolling her, the chase view, a storm (for before/after comparisons) |
| `damageshots` | shot holes, torn canvas, a serpent's breach, sucker marks, fire and list, ramming |
| `freakshots` | whirlpools, rogue waves and white squalls |
| `soundboard` | not pictures: every sound and ambience as WAV files in `shots/sounds/` |
| `walkshots` | stepping ashore, the pier, the store, the town, back to the helm |
| `gaitshots` | the stride from the side: walking, then running, down the pier |
| `forageshots` | gathering, crafting an axe, felling a tree, a hull growing on the slip |
| `gearshots` | fruit trees, crafting bags and weapons, the general store |
| `wildshots` | the Crown shipwright, rowing ashore, wildlife, a farm plot, the new hulls |
| `beastshots` | the new big game, and the fierce beasts coming for you |
| `landshots` | one island of each landform, from the deck, from above and ashore |
| `craftshots`, `toolshots` | the Smith, Tannery and Forge and their menus; worn tools |
| `crewshots` | shipmates aboard, a mutiny, hands ashore knapping shot |
| `headshots` | the captain's and a hand's heads close up from four sides (hair, hat, bandana) |
| `holdingshots` | your cove's fields, its Fields, Refits and Defences tabs, your fleet, a raid |
| `diveshots` | wading in, diving, the reef, an oyster, blacking out |
| `fishshots` | gulls over a shoal, fishing at anchor, the captain's rod |
| `pirateshots` | a band mustering, building on their island, rowing out, swept away |
| `krakenshots`, `monstershots` | the kraken rising and slain by a fleet; its second set of arms rolling a ship; the serpent bucking under a row of keels |
| `serpentshots` | dusk, a calm night, the serpent circling, rearing, striking and slain; whales, dolphins, sharks |
| `ghostshots` | the ghost ship's horns in the dark, rising out of the mist, a volley at you and a pirate, from your deck, fading away |
| `cyclopsshots`, `headdressshots` | the Cyclops waking, throwing boulders and trees, a hit, breaking a boulder, the kill; the Cyclops-eye headdress |
| `mapshots`, `chart` | hubs, biomes, Strongholds, fog, the Storm Wall; sea charts per wave |
| `itemtable` | not a capture: prints the [item table](#item-table), or rewrites it in place with `-- --write README.md` |

Also `gunlab` (fires thousands of broadsides and tabulates how they fall), `fleetlab` (pirate
fleets against the monsters), `boardlab` (band against band: how many ships are sunk, taken or
get away), `pirateworld` (the pirate world left to run for hours), `reel`
(frames for a video), `simcheck` (ASCII map and a soak) and `bench` (frame time).
