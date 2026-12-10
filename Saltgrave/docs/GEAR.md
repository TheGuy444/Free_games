# Fruit, hunting, bags, weapons and the general store

What you find, hunt, carry and fight with ashore, and how you grow into better gear.
Code: `game/src/gear.rs` (bags, weapons, level, the general store), `game/src/forage.rs`
(fruit trees and bushes, animals, the pack) and `game/src/crafting.rs` (every recipe, the
stations, armor). Tests: `game/tests/gear.rs` and `game/tests/crafting.rs`.

![an apple tree on Vell](screenshots/apple_tree.png)

## Fruit

| Where | What | How |
|---|---|---|
| Apple trees (broadleaf trees outside the tropics, about 2 in 5) | Apples | **E** at the tree picks one. A tree holds 4 and ripens another every ~2.4 minutes. |
| Coconut palms (tropical islands, about 1 in 3 palms) | Coconuts | the same |
| Berry bushes (every island, a few on the hubs) | Berries | **E** at the bush; it fruits again in a few minutes |
| Lime bushes (tropical and arid islands) | Limes | the same |

**Fell a fruit tree and its fruit is gone for good.** E picks fruit while there's any on the
tree; once it's picked bare, E with an axe chops it. The stump grows back into a tree in time,
but a barren one. The prompt warns you before you swing.

Fruit goes aboard (or into hub storage) as Rations: 2 apples or 2 limes or 2 handfuls of
berries to a ration, 1 coconut to a ration. It spoils in the pack, coconuts slowest.

## Hunting, meat and hides

Goats, boars, deer, crabs and sea turtles roam every island. Out in the Deep there is **big
game** too, each in its own country (`wildlife::BEASTS`, one row per beast):

| Beast | Where | Temper | Tough | Drops |
|---|---|---|---|---|
| Goat | uplands, heath, scrub | wary | 2 | 2 meat, 1 hide, 1 fur |
| Boar | woods, jungle, marsh | wary | 3 | 3 meat, 1 hide |
| Deer | temperate and northern woods (skittish) | wary | 2 | 3 meat, 2 hide, 1 fur |
| Crab | beaches | wary | 1 | 1 meat |
| Sea turtle | beaches | timid | 4 | 4 meat |
| **Bear** | northern and temperate woods and uplands | **fierce** | 6 | 5 meat, 2 hide, 3 fur |
| **Wolf** | northern and temperate woods, heath, uplands (packs) | **fierce** | 3 | 2 meat, 1 hide, 2 fur |
| **Wild ox** | temperate and northern meadows and heath | wary | 5 | 5 meat, 3 hide |
| **Elk** | northern woods, bogs and heath | wary | 5 | 6 meat, 3 hide, 1 fur |
| **Seal** | northern beaches (slow ashore) | wary | 3 | 3 meat, 2 **sealskin** |
| **Crocodile** | tropical marshes, beaches, jungle | **fierce** | 5 | 3 meat, 2 **scaled hide** |
| **Jaguar** | tropical jungle, woods, marsh | **fierce** | 4 | 2 meat, 1 hide, 2 fur |
| **Monitor lizard** | dry and volcanic scrub, dunes, ash | wary | 2 | 1 meat, 1 **scaled hide** |
| **Hyena** | dry scrub, dunes, uplands (packs) | **fierce** | 3 | 2 meat, 1 hide, 1 fur |

Big game stays off the Crown hubs. Every country has something to skin for the Tannery.
Hunt them with:

| Weapon | Damage | Lands | Reach |
|---|---|---|---|
| Stone axe | 1 | 60% | next to it |
| Iron axe | 1 | 70% | next to it |
| Sword | 2 | 75% | next to it |
| Spear | 2 | 70% | a step further (works under water too) |
| Bow (uses an arrow a shot) | 2 | 65% | a bowshot, ~1.6 tiles |

| Spear, **thrown** (R) | 3 | 65% | a throw, ~1.1 tiles |

Each captain's level adds 1% to the chance a blow lands (to at most 95%). A kill puts its
meat in your pack and whatever skins it carries (the table above): **hide**, what bags and
sword grips are made of; **fur**; **sealskin**, which the Tannery cures to leather without
bark; and **scaled hide**, for scale armor. Crabs and turtles have no hide worth taking.
Every skin weighs 1, like a hide.

## Beasts that fight back

Every beast has a **temper** (`wildlife::Temper`), and that decides what it does when you come
near (the AI is `Land::roam` in `wildlife.rs`):

- **Timid** (sea turtles) only ever run, whatever you do to them.
- **Wary** beasts (goats, boars, deer, crabs, wild oxen, elk, seals, monitor lizards) run from
  you first. They turn and fight when you **hurt** one, **snare** it with a bolas (it can't run,
  but it can still snap at you), or chase it into a **corner** where it can't run any further.
  A wary beast that's badly hurt and has room to run breaks off and flees again.
- **Fierce** beasts (bears, wolves, jaguars, crocodiles, hyenas) come for you **on sight**: get
  within a step or two and it charges, and keeps at you till one of you is down. Crocodiles
  wait for you to come close; wolves notice you furthest off.
- **Packs**: when one wolf or hyena turns on you, the rest of its pack close by join in.

A beast that turns on you gives you a moment's warning (a message, and its name over a
strength bar at the top of the screen with your own health under it), then bites, kicks or
gores every couple of seconds while it's in reach. How hard depends on the beast: a crab's
pinch is 2, a goat's butt 4, a boar's tusks 7, a wolf 8, an ox or elk 10 to 12, a jaguar 12, a
bear 14 and a crocodile 16, out of 100. **Armor** takes the edge off, as it does against the
Cyclops. Your health ashore is the same one the Cyclops knocks about: it mends slowly once
nothing is hurting you, and at nothing you're knocked out and come to by your boat, short
something from your pack.

To get away, put distance between you: a fierce beast gives up once you're well off or it's
strayed too far from home, and you run faster than all of them. Going back aboard settles
everything. The Cyclops-eye headdress (below) cows them all: within its reach every beast
bolts, unless it's cornered.

| The new big game: elk, wolf, bear, jaguar, hyena | The fierce ones come for you |
|---|---|
| ![new beasts](screenshots/b01_new_beasts.png) | ![they come for you](screenshots/b02_they_come_for_you.png) |

## Salting meat

Fresh meat goes off in the pack in about 20 minutes. **K → Salt meat** rubs 3 meat down with 1
salt into 3 **salted meat**, which keeps ten times as long and goes aboard as 1 ration each.
Salt comes from the Crown: the salt merchant on the barter board, or the general store, which
puts it straight in your pack. At a hub, the salt in storage or your moored hold counts too.

## Captain's level

The captain has a level of their own (OSRS's experience table, shown on the pack, the craft
menu and the Captain's log). **Everything earns it**: every skill's experience counts toward it
in full, and so do picking things up and fruit (1–2), felling logs, hunting (8 + 4 per point
of the animal's toughness), and making things. Better bags and weapons need a higher level.

## Bags: the pack and its limit

On foot you have **20 slots** and can carry **20 weight**. A bag adds both; it takes no slot.
Each bag is sewn from the one before it, so you climb the ladder in order:

| Bag | Where | Level | Made from | Slots | Weight |
|---|---|---|---|---|---|
| (none) | | | | 20 | 20 |
| Grass satchel | by hand | 1 | 8 grass twine, 1 branch | 24 | 26 |
| Hide pack | Tannery (Tanning 1) | 5 | your grass satchel + 4 hide, 4 grass twine | 28 | 32 |
| Sailcloth rucksack | by hand | 10 | your hide pack + 3 sailcloth, 2 rope, 2 hide | 32 | 40 |
| Kraken bag | Tannery (Tanning 5) | 20 | your rucksack + **1 kraken head**, 2 silk canvas, 4 rope | 40 | 56 |

A wheelbarrow still lets you move logs and adds its 28 on top of whatever your bag gives.

The **kraken head** comes up with the salvage every time a kraken is slain (see
[MONSTERS.md](MONSTERS.md)). It's a ship's good (weight 10) that nobody trades, so the only way
to the kraken bag is to kill one, haul its head ashore, and cure the bag at a Tannery of your own
out in the world (the Crown's Tannery makes starter goods only), with the head, silk and rope in
your pack.

## The Cyclops-eye headdress

Kill a Cyclops (see [MONSTERS.md](MONSTERS.md#the-cyclops)) and its eye can be set in a
headdress at a Tannery of your own (Tanning 5, captain's level 8): **1 Cyclops eye, 2 leather,
1 hide, 4 grass twine**. It goes straight on your head and takes no slot. While you wear it
ashore, every beast within about 22 m bolts from you, whatever it is: goats, boars, deer, even
bears and wolves, which won't charge you while you wear it. That's more than a bowshot, so it's no hat to hunt in. **V** takes it off and puts it
back on. The Cyclops itself isn't impressed.

![the Cyclops-eye headdress](screenshots/hd01_headdress.png)

## Weapons and tools to make

| Make | Where | Level | From |
|---|---|---|---|
| Stone pick | by hand | 1 | 2 branches, 2 stones, 3 grass twine. Breaks rock for stone and iron ore |
| Bow | by hand | 2 | 2 branches, 3 grass twine |
| Spear | by hand | 2 | 2 branches, 1 stone, 2 grass twine. The only weapon that works under water (docs/DIVING.md) |
| Arrows ×10 | by hand | 2 | 2 branches, 1 stone, 1 grass twine (into your quiver; arrows take no slot) |
| Iron axe | Smith (Smithing 1) | 3 | 2 iron, 1 branch. Fells trees faster than stone (+20% a swing) |
| Iron pick | Smith (Smithing 2) | 3 | 2 iron, 1 branch. Bites rock faster, turns up more ore, breaks deep-vein lodes |
| Steel pick | Smith (Smithing 9) | 6 | 2 steel, 1 branch, 1 leather. The best pick (weight 2) |
| Sword | Smith (Smithing 4) | 5 | 3 iron, 1 hide |
| Bolas ×2 | Tannery (Tanning 2) | 2 | 3 stones, 1 hide |

All of these are on the **K** craft menu. What you make by hand is always there; stand at a
Smith, Tannery or Forge and its recipes come first. Ship's goods (iron, sailcloth, rope, silk,
salt, the kraken head) come from your pack first, then, when you're at a Crown hub, from hub
storage and the hold of your ship at the berth. See [CRAFTING.md](CRAFTING.md) for the stations.

**Throwing the spear.** **R** throws your spear at the nearest beast in a throw (about 1.1
tiles, more than twice a thrust's reach): it hits a point harder than a thrust and a little
less surely, and it takes a use off the spear like any blow. Bring the beast down and you pull
the spear out of it. Otherwise it stays where it came down, standing in the ground: walk over
and **E** picks it up again, as worn as it went (it's saved with the island, so it waits for
you). Throw your only spear and you're bare-handed till you fetch it; carry a spare and it
comes out fresh. A throw on a spear's last use shatters it. You see arrows, thrown spears and
bolas fly, and a missed arrow sticks in the ground a few seconds.

| A spear thrown at a turtle | It stands where it fell till you fetch it |
|---|---|
| ![spear in flight](screenshots/spear_in_flight.png) | ![spear lies where it fell](screenshots/spear_lies_where_it_fell.png) |

The bow and the spear fight on deck too: see [BOARDING.md](BOARDING.md#the-bow-and-the-spear).

**Bolas.** Throw one at an animal within about three steps (E): if it lands, the animal's legs
are tangled and it can't run for about half a minute, so you can close in with a blade. A
thrown bolas is gone. You won't waste a second one on an animal that's already tangled.

**Fur.** Goats, deer and bears give fur as well as their hide. The Tannery makes fur armor from it.

**Leather.** The Tannery tans 2 hides and a branch (bark for the pit) into 1 leather, or 1
sealskin into 1 leather with no bark. Leather goes into scale armor and the steel pick's grip.

## Tools wear out

Every axe, pick, blade, spear and bow has so many uses in it (`tools::TOOLS`), shown as a bar
along the bottom of its slot in the pack: green, then yellow below half, red when it's nearly
gone. Each swing or shot takes one (a bow wears per arrow; a bolas is thrown away anyway). At
zero it **shatters** and you make another. Carry a spare and it comes out fresh: only the first
of a kind in your pack is the one in use.

| Tool | Uses |
|---|---|
| Wooden axe, wooden pick | 30 |
| Spear | 60 |
| Stone axe, stone pick | 80 |
| Bow | 120 |
| Iron axe, iron pick | 200 |
| Sword | 250 |
| Steel pick | 400 |

![worn tools in the pack, each with its use bar](screenshots/worn_tools.png)

## Armor

You wear one suit at a time. It takes no slot, but it weighs against what you can carry.
Better armor guards more: each point of guard adds 3% to your boarding party's strength and
takes 8% off every cutlass blow that lands on you in a fight on deck. You can't put on a worse
suit over a better one.

| Armor | Where | Level | From | Guard | Weight |
|---|---|---|---|---|---|
| Cloth armor | by hand | 2 | 2 sailcloth, 3 grass twine | 1 | 0 |
| Hide armor | Tannery (Tanning 3) | 4 | 5 hide, 2 grass twine | 2 | 1 |
| Fur armor | Tannery (Tanning 6) | 6 | 4 fur, 2 hide | 3 | 2 |
| Scale armor | Tannery (Tanning 8) | 8 | 4 scaled hide, 2 leather | 4 | 3 |
| Bronze armor | Smith (Smithing 6) | 7 | 4 bronze, 2 leather | 5 | 4 |
| Mail armor | Smith (Smithing 9) | 8 | 5 iron, 2 leather | 6 | 4 |
| Plate armor | Smith (Smithing 12) | 10 | 4 steel, 2 hide | 7 | 5 |
| Deep-iron plate | Smith (Smithing 16) | 14 | 4 deep-vein iron, 2 steel, 2 leather | 8 | 6 |

The metal suits follow the metals as your picks open them up: bronze from the copper and tin an
iron pick breaks, mail from iron, plate from steel, and deep-iron plate from the lode only a
steel pick opens (see [CRAFTING.md](CRAFTING.md) §2b).

![the craft menu](screenshots/craft_bags.png)

## The Crown general store

Tab **6** in every Crown store. Goods come out of hub storage (then your moored hold), and
what you buy goes in your pack. There's still no money: it's priced in goods.

| Ware | Costs | Level |
|---|---|---|
| Salt ×2 (to your pack) | 3 Pine timber | |
| Arrows ×20 | 2 Pine timber | |
| Bow | 3 Pine timber | 2 |
| Spear | 2 Pine timber, 1 Iron | 2 |
| Iron axe | 2 Iron, 1 Pine timber | 3 |
| Sword | 4 Iron, 1 Pine timber | 5 |
| Hides ×2 | 4 Fish | |
| Wheelbarrow | 4 Pine timber | |
| Salted meat ×4 | 4 Fish, 1 Salt | |

Bags aren't sold: you make them.

### The spyglass

Every captain has one, free: from a new game and again after every death, so nobody buys or
makes the first one. It takes no pack slot. A Smith (a Crown hub's does it too) makes it over
three times, each from the one before, and each sees further:

| Glass | Sees | From | Smithing | Level |
|---|---|---|---|---|
| Brass spyglass | 2.5x | free | | |
| Long glass | 3.0x | 3 Copper, 1 leather | 3 | 3 |
| Bronze-bound glass | 3.6x | 3 Bronze, 1 leather, 1 Pearl | 5 | 6 |
| Admiral's glass | 4.5x | 2 Steel, 2 Bronze, 2 Pearl | 8 | 10 |

The upgrade is kept when you die, like what you wear. A spyglass left in the pack from an older
save is the free one now and is cleared from the pack on load.

`I` puts it to your eye at the helm, on deck or ashore, and takes it down (so does Esc). The view
goes round and magnified (4x to start; the wheel or PageUp/PageDown draw it from 2x to 8x), the
arrows or the right mouse button swing it (finer the further it's drawn out), and below the
lens are the bearing and whatever is in the middle of it: a ship by name, a monster, or an island,
with how far off it is. While it's up you see **2.5x as far** (more with an upgrade), so ships out there show that
you'd never make out by eye, but fog beats it. On foot you stand still to look; at the helm she
holds her course and A/D still steer. Code: `game/src/spyglass.rs`.

![the general store](screenshots/general_store.png)
