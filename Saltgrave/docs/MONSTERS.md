# Monsters

Each monster is a module in two places: its **behaviour** in `game/src/monsters/` (simulated,
deterministic) and its **look** in `game/src/render/monsters/`.

| Monster | Behaviour | Look |
|---|---|---|
| Kraken | `game/src/monsters/kraken.rs` | `game/src/render/monsters/kraken.rs` |
| Sea serpent | `game/src/monsters/serpent.rs` | `game/src/render/monsters/serpent.rs` |
| Cyclops (ashore) | `game/src/monsters/cyclops.rs` | `game/src/render/monsters/cyclops.rs` |
| Ghost ship | `game/src/monsters/ghost_ship.rs` | `game/src/render/monsters/ghost_ship.rs` |
| Megalodon | `game/src/monsters/megalodon.rs` | `game/src/render/monsters/megalodon.rs` |

The Megalodon is the exception to every rule: anything that bleeds into deep water may bring it, a dead kraken above all. The kraken and the serpent never meet: one wants the heart of a storm, the other a flat calm at
night. The Cyclops never leaves the land. Gentler sea life (whales, dolphins, sharks) is under [Sea life](#sea-life) below.

`MonsterCfg` (in `World.monsters`) holds the knobs the settings menu turns: whether each monster
appears on its own, and how often.

**The monster table.** `monsters::MONSTERS` has one row per monster: its names, settings key,
dice, where in the tick it runs, how AI captains answer it, and what the HUD, the music, the
spyglass, the chart and the debug panel ask of it. Adding a monster: see
[ADDING_FEATURES.md](ADDING_FEATURES.md#add-a-creature-or-monster).

**Their dice.** Every monster rolls only its own dice: `World::kraken_rng`,
`World::serpent_rng`, `Giants::rng`, `Ghosts::rng` and `Megalodons::rng`. None of them touch
the shared dice (`World::rng`: the AI, combat, pirates and markets) or the wild dice (ground
cover and sea life), so whether a monster is switched on, how often it comes, or what it rolls
in a fight never changes anyone else's luck. `tests/monster_dice.rs` enforces it. (A fight
still changes the world the honest way: ships that turn to fight it fire their guns.)

**When more than one wants the same ship.** Each AI ship works out every monster's answer
every think: each one runs out the guns that bear on its own monster. The helm (where she
steers, how much sail) goes to the monster with the highest `AiAnswer::priority`:

| Priority | Monster | Why |
|---|---|---|
| 30 | Megalodon | It can take a whole band: a ship it's after runs from it whatever else is up. |
| 20 | Sea serpent | It strikes again and again until driven off, so her band boxes it in first. |
| 10 | Kraken | It holds one ship and can't chase. |

The Cyclops (ashore) and the ghost ship (she fires and fades) have no AI answer.

**Who gets drawn in.** Ships at sea go about their own business, and a fight with a monster
starts wherever one of them comes near it, with or without you there. Who it can come for, who
comes about to fight it and from how far, and who bears away from it are one row per crew and
monster in `engage::ENGAGEMENTS` (`game/src/engage.rs`):

| Crew | Kraken | Sea serpent | Megalodon |
|---|---|---|---|
| Pirates | prey; for her band from 40, for anyone from 16 | prey; for her band from 40 | prey; for her band from 40 |
| Privateers | prey; for her company from 40, for anyone she isn't at war with from 16 | prey; for her company from 40, for a friend from 14 | prey; for her company from 40, else bears away inside 30 |
| Your consorts | for your fleet from 40 | for your fleet from 40 | prey; for your fleet from 40 |
| Merchants, haulers, Crown escorts | not prey | not prey; bears away inside 24 | prey; bears away inside 30 |

So a company lugger on a supply run in a storm can have the kraken rise under her, and a
company sloop passing within 16 comes about and fights it off her. A privateer won't fight it to
save a pirate her company is at war with: she lets it have her. Pirates will fight the kraken
off anyone. Bearing away ranks under every fight. A ship the monster is already after always
fights back (or runs, by the monster's own rules). `tests/engage.rs` checks the table and plays
these out.

## The kraken

**When.** Only in the heart of a storm (force ≥ 9), only in **open deep water** (no land within
~180 m all round, `World::open_deep`). Each tick, every candidate ship (the player while sailing,
and every pirate and privateer: its `prey` rows) has a small chance (`RISE_CHANCE`, scaled by `MonsterCfg::kraken_rarity`) to
draw it up. Its dice are its own (`World::kraken_rng`), so neither its rolls nor its settings
shift the rest of the simulation.

**What it does.** It rises (`Rising`), wraps its arms round the hull (`Gripping`): squeezing the
hull every tick and plucking crew off the deck. If her hull falls under 30% or it holds on long
enough, it rolls her over and takes her down (`Diving`).

**Fighting it.** Broadsides fired from within range hurt it (12 + 4 per gun). A pirate it grips
fires both batteries into its arms; her band-mates come from up to 40 off (other pirates and
friendly privateers from 16: see "Who gets drawn in" above), each to her own berth round its head, and lie broadside on to fire into it (see
[PIRATES.md](PIRATES.md#fleet-tactics)). At 0 hp it dies (`Dying`): it goes pale, its
arms stop writhing, it sinks away and leaves a crate of salvage, always with its **kraken head** in it (the one thing the kraken bag needs: see [GEAR.md](GEAR.md)). `World.krakens_slain` counts
them.

**How it looks.** A faceted head with glowing slanted eyes looms off the bow quarter
(`kraken_head_uv`, which `kraken_body` matches so shots land where you see it); a ring of eight
arms arches out of the sea round her; two great arms reach right over the deck; more grip the
rail. White water and spray where each breaks the surface. While it's on you, your crew crouch
at the guns and the log shouts "Everyone to stations!".

**Settings and debugging.** Under **Esc → Settings → World**: whether it rises on its own,
how often (rare / as designed / often / every storm), **Summon the kraken** (works only in open
deep water) and **Banish the kraken**.

## The sea serpent

**When.** Only at night (full dark, 21:00 to 05:00 on the clock; see `game/src/clock.rs`), only
on calm water (wind force 3 or less, no storm), out of Crown waters, and with no land within
~60 m (`World::serpent_water`). Each tick, every candidate ship (the player while sailing, and
every pirate and privateer) has a small chance (`RISE_CHANCE`, scaled by `MonsterCfg::serpent_rarity`) to draw
it. Its dice are its own (`World::serpent_rng`), so it never shifts the rest of the simulation.

**What it does.** A long pale back breaks the surface ~110 m off (`Surfacing`), then circles
closer in humps (`Stalking`, about 18 s). It rears up off one beam (`Rearing`, the log says
which: "off the port beam! Fire [Q]!"), strikes over the rail (`Striking`: stoves in the hull
for 6 + 7% of her hull, and as often as not snatches a hand off the deck), and goes under
(`Sounding`) to come up again, as often as not on the other beam. After seven strikes it's
glutted and goes back down; a small boat may not last that long.

**Fighting it.** Only a broadside fired out over the side it's on, from within ~75 m, hurts it,
and how much depends on when: full damage (10 + 4 per gun) while it's reared up alongside,
under half while it's circling, almost nothing once it's sounded. Below 30% of its 120 hp it
screams and flees; at 0 it floats up pale and dead (`Dying`) and leaves a crate (fish, silk,
deep iron, rum). `World.serpents_slain` counts them. A pirate it's hunting heaves to while her
band-mates box her in off both beams; they hold fire while it's under and wait to fire
together for a killing volley (see [PIRATES.md](PIRATES.md#fleet-tactics)).

**It gives up** at first light, when the wind gets up past force 4.5 or a storm comes in, or if
you run into Crown waters. Crack on for home, or wait for the dawn.

**How it looks.** A long pale body rolling through the water in humps, curling round as it
circles, a crest of dark spines down its back and cold green lights pulsing along its flanks
(they shine through the night). Reared up: an S of neck out of the white water, a wedge of a
head with swept-back horns, glowing eyes, and its jaws hinged open on rows of fangs, wide when
it strikes. Dead, it floats belly-up and grey. While it's on you, your crew crouch at the guns.

![the serpent rears up off the port beam](screenshots/serpent_rears_deck.png)
![from astern](screenshots/serpent_rears.png)

**Settings and debugging.** Under **Esc → Settings → World**: whether it hunts on its own,
how often (rare / as designed / often / every calm night), **Summon the sea serpent** (only at
night, on calm water, out of Crown waters) and **Banish the sea serpent**. **Day and night →
Skip to night** and **Weather → Calm the sea** set the stage.
`cargo run --release --example serpentshots -- out` captures dusk, the night, the serpent
circling, rearing, striking and slain, and the sea life.

## The Cyclops

A land boss: a one-eyed giant that sleeps among the rocks of the islands.

**When.** Only while you're ashore on an island (not at a Crown hub). Each tick there's a small
chance (`WAKE_CHANCE`, about once in 40 minutes ashore, scaled by
`MonsterCfg::cyclops_rarity`) that the ground shakes and it heaves itself up a couple of dozen
paces off, in a bed of three **great boulders**. Its dice are its own (`Giants::rng`), so it never
shifts the rest of the simulation.

**What it does.** It throws things at the spot you stood on when it let go:

1. **Great boulders.** It lumbers to the nearest one, wrenches it up, raises it over its head
   (the banner flashes "ROCK UP! Run!") and hurls it. Where it lands it **bursts into two
   halves**.
2. **The halves.** It picks those up and throws them too. A half smashes to gravel and is gone.
3. **Trees.** With no rock left within reach, it wraps its arms round the nearest tree and heaves
   three times (the ground cracks, the roots tear, it rips it out roots and all), then swings it
   back over its shoulder and throws it. An uprooted tree leaves a torn pit and grows back in
   about twice the time a felled one does.
4. **Its foot.** Stand right under it with its hands empty and it stamps on you, once, then goes
   back to fetching something to throw. With a rock in its hands it backs off a few strides first.

**Damage.** Everything it does hurts a lot. You have 100 health while it's on you:

| What | Damage (before armor) |
|---|---|
| Great boulder | 60 |
| Boulder half | 35 |
| Uprooted tree | 50 (lands across a wider patch) |
| Stamp | 30 |

Armor takes 5% off per point of guard (deep-iron plate takes 40% off). A dark patch on the ground
shows where a throw will come down; a rock takes 2 to 4 seconds to land, so running clear works.
At 0 health you're knocked senseless and come to by your boat, with something gone from your pack
(never your tools), and it lumbers off. Your health mends once it's gone.

**Fighting it.** Blades, spears and arrows (`World::strike_cyclops`, one blow a tick; a bolas won't
go round its legs). It has 150 hit points in the same blows a hunted beast takes (a sword does 2; the biggest beast
ashore has 6),
and a blow lands twice as hard while it's heaving at a tree with its back to you. With a sword at
its legs it takes about a minute (some 100 ticks); without armor it knocks you senseless about one
fight in ten, in plate it doesn't. A spear (60 uses) wears out before it's down: bring spares. Or take its
ammunition away: the boulders are rock like any other (`World::mine_boulder`):

| Rock | Pick it takes | Stones in it |
|---|---|---|
| Great boulder | iron pick or better | 6 |
| Boulder half | stone pick or better | 3 |

Each piece is stone, or iron ore at the pick's usual rate, and trains Mining. A broken-up rock is
one less for it to throw. Boulders it leaves lying about stay to be mined (at most 24 across the
islands, the oldest going first).

**Loot.** Kill it and you take its **Cyclops eye** (a light, precious good: worth a great deal to a
trader, or set in a headdress that sends every beast running: see
[GEAR.md](GEAR.md#the-cyclops-eye-headdress)), 4 meat and 3 hides, and a lot of captain's
experience. `Giants::slain` counts them.

**It gives up** if you row back out to your ship, or keep more than about 90 m off for half a minute.

**How it looks.** A hulking giant in a hide loincloth, taller than the trees, with one great amber
eye under a heavy brow. It strides, rears back as it heaves at a trunk, holds a rock over its
head or a tree back over its shoulder, and roars as it throws. Gravel and dust fly where a rock
lands, splinters and clods where a tree does.

![rock up](screenshots/cyclops_boulder_overhead.png)
![the halves](screenshots/cyclops_boulder_burst.png)
![heaving at a tree](screenshots/cyclops_heaves_at_a_tree.png)
![tree up](screenshots/cyclops_tree_overhead.png)

**Settings and debugging.** Under **Esc → Settings → World**: whether it wakes on its own, how
often (rare / as designed / often / every landing), **Wake a Cyclops near me** (ashore only) and
**Send the Cyclops away**. `cargo run --release --example cyclopsshots -- out` captures it waking,
each throw, the tree, a hit, breaking up a boulder and the kill.

## The ghost ship

**When.** Only in the late hours (23:00 to 03:00 on the clock), only while you're out at sea,
and never in Crown waters. Each tick in those hours there's a small chance (`RISE_CHANCE`, about
one night in three, scaled by `MonsterCfg::ghost_ship_rarity`) that she comes; once she has, not
again for a day. Her dice are her own (`Ghosts::rng`), so she never shifts the rest of the
simulation.

**What she does.**

1. **Horns.** Long, low horns sound far off across the black water (about 8 s, two blasts; the
   log says which way they come from, and a green glow swells low over the water there). There's
   no sound in the game yet: each blast is pushed as `Event::Horn` for the client to play one day.
2. **Out of the mist.** A pale galleon takes shape ~110 m off (`APPEAR_R`): see-through,
   grey-green timber, rotten grey canvas, cold green lanterns, nobody on deck. She lies broadside
   on to you, and keeps her distance however you crack on (no wind drives her).
3. **Two or three volleys.** Every few seconds she fires on every ship within reach of her guns
   (`FIRE_R`, ~125 m): you, pirates, merchants, privateers and your consorts alike, the nearest
   three, her eight guns shared between them.
   About three balls in four are **ghost rounds**: pale green, they burst into cold mist against
   a hull (or the sea) and harm nothing. The rest are **real iron** and hole a ship like any other
   round shot. The log tells you the first of each that strikes you.
4. **Gone.** Her horn sounds once more and she fades away. If no one is in reach for half a minute
   she goes without firing.

She can't be fought: she isn't a ship in the world, so shot goes straight through her. Hove to, a
starting cutter typically loses 0 to 40% of her hull to a visit; a bigger hull shrugs it off.

![the ghost ship's broadside, from your deck](screenshots/ghost_ship_broadside.png)

**Settings and debugging.** Under **Esc → Settings → World**: whether she sails on her own,
how often (rare / as designed / often / every late night), **Sound the ghost ship's horns** (any
time at night, out at sea, out of Crown waters) and **Send the ghost ship away**.
`cargo run --release --example ghostshots -- out` captures the horns, her rising, a volley, the
view from your deck, and her fading.

## The Megalodon

A shark the length of a sloop (~22 m), out of the abyss under the Deep. Not clever, just almost
impossible to hurt, and it keeps coming back from below until nothing is left afloat round it.

**Where.** Only ever in deep water (terrain under `DEEP`, out of the harbors and Crown waters:
`World::megalodon_water`). It never comes into the shallows, so a ship that makes shoal water gets
away: it circles the edge for a while (`SPURNED_TICKS`) and gives up on her for a good while. A
ship that gets `LOST_R` ahead of it has outrun it too.

**When.** It's a creature in the world, not an event. While you're out sailing in the Deep there's
a small chance a tick (`RISE_CHANCE`, about once in two hours at sea, scaled by
`MonsterCfg::megalodon_rarity`) that it comes up 40 to 70 off; **five times likelier while you're
fishing deep water**, and likelier still with blood in the water round you. Once up it roams on
its own for about half an hour (`LIFETIME`), then goes back down unless it's mid-hunt, and it's
~20 minutes before it can come on its own again. **A dead kraken always calls it**: the kraken's
death puts 150 of blood in the sea, and about 18 s later (`KRAKEN_CALL_TICKS`) the Megalodon comes
up through it (if it's already up somewhere, it turns for the spot). Its dice are its own
(`Megalodons::rng`), so it never shifts the rest of the simulation.

**What draws it,** sensed every few ticks while it roams (score falls off with distance):

| Lure | How far | Weight |
|---|---|---|
| You in the water near a ship fishing | `SWIMMER_FISHING_R` (45) | 160 |
| You in the water anywhere else | `SWIMMER_R` (18) | 80 |
| A ship at anchor fishing in deep water | `FISHING_R` (70) | 50 |
| A ship bleeding (hull under 50%, hands aboard) | 40 | 40 |
| A blood slick | `blood::megalodon_reach` (20 + 12·√amount: ~170 for a dead kraken) | 10 + amount |
| Any ship in deep water | `NOTICE_R` (14) | 15 |

Otherwise it wanders: somewhere 30 to 80 off in deep water, then somewhere else.

**How it hunts.** It circles its prey with its fin up (`Stalking`), rushes in from below
(`Charging`), and breaches alongside with its jaws in her (`Striking`): a bite of 16 + 18% of her
hull (25% more once it's below 35% of its strength) and a hand or two, she's stopped dead and
rolled. Then it sounds (`Sounding`) and comes round again. A longboat it bites in two. A swimmer
loses 90 breath to a bite (a reef shark takes 24) and is left bleeding. Every ship it sinks heals
it 6% and sends it into a **frenzy**: it turns straight on the nearest other ship within 30, runs
anything under sail down (`FRENZY_HUNT`) and circles for less time between bites. Glutted after
seven ships (`GLUT`; longboats it bites in two don't count), it goes back down.

**Fighting it.** 460 hit points (the kraken has 300), and its hide lets only 55% of a broadside
through even square on. How much depends on how much of it is out of the water:

| It's | Shot that reaches it |
|---|---|
| Breached alongside, jaws in her | 100% |
| Cruising, circling, feeding (back and fin awash) | 35% |
| Rising | 30% |
| Rushing in | 20% |
| Sounded, or going down | 5% |

So fire on the breach. Whoever shoots it, it turns on. Pirates (and your consorts) fight it when
it's on one of theirs: the ship it's after holds a steady course while her band-mates come from up
to `RALLY_R` (40) off and fire as their guns bear; a ship on her own runs for it. Pirates don't
wait for the breach, so most of their shot only bruises it. Tuned to Jesse's target over 90 trial
fights against a band of five (three brigantines, two cutters) that stands and fights
(`game/tests/megalodon.rs`): it wipes the band out about 6 times in 10 (57 of 90: all five sunk,
or all but one that ran for the shoals), and the other times it still takes 1 to 3 of them down
(30 of 90, the band killing it in 21 of those). Killed, it rolls belly up and sinks in a cloud of blood and leaves a crate: 3 to 6
**Megalodon teeth** (light, precious: 200 apiece to a trader), iron, cannon, rum, silk and pearls
from what it had swallowed. `Megalodons::slain` counts them.

**How it looks.** A great grey torpedo with a pale belly, a fin as tall as a man cutting the water
with a bow wave and wake, a crescent tail sweeping side to side. Breaching, the fore half of it is
up out of the white water, pitched up, jaws wide on rows of white teeth. Dead, it rolls belly up,
goes pale and sinks. While it's on you, your crew crouch at the guns.

![its fin circling](screenshots/megalodon_fin.png)
![it breaches alongside](screenshots/megalodon_breach.png)

**Settings and debugging.** Under **Esc → Settings → World**: whether it roams on its own (a
dead kraken calls it while this is on), how often, **Call up the Megalodon** (out in deep water
round you) and **Send the Megalodon down**. `cargo run --release --example megshots -- out`
captures blood and sharks, its fin circling, the breach, and the kill.

## Blood in the water

`game/src/blood.rs` (looks: `draw_slick` in `game/src/render/monsters/megalodon.rs`). Slicks on
`World::blood`; no dice are rolled, so blood never shifts the simulation.

| What bleeds | Blood |
|---|---|
| A hand lost to anything that goes through `apply_damage` (shot, the serpent, the Megalodon), boarding losses, the kraken plucking a hand | 2 a hand |
| A ship under 50% hull with hands aboard (her wounded) | up to 0.8 every 5 ticks, a trail behind her |
| A swimmer bitten by a shark or the Megalodon | 3, then 0.6 every 5 ticks for ~36 s while they're in the water |
| A ship going down | 4 + 0.5 a hand aboard |
| Fish gutted as the crew fish (chum) | 0.35 a catch, 0.7 for the captain's |
| The serpent killed / the Megalodon killed / the kraken killed | 30 / 60 / 150 |

Blood spilled near a slick joins it; slicks fade (half gone in ~100 s); blood on land soaks away.
**Sharks** smell a slick from `blood::shark_reach` (6 + 2.5·√amount) and leave off cruising to
circle it fast and tight; more of them come up (up to six cruising instead of three) with blood
in the water round you; and a bleeding swimmer is smelled from 10 off instead of 4. The
Megalodon smells it from much further (above).

## Sea life

`game/src/sealife.rs` (looks: `game/src/render/models/sealife.rs`). Creatures live only round
the player while sailing: spawned in nearby, let go once they're ~600 m astern, rolled on
`World::wild_rng`.

- **Whales**: pods of one to three, out in open deep water (and under force 8), drifting along,
  breathing every ~40 s: a blow of spray as they come up, a long dark back rolling through, the
  flukes lifting as they sound.
- **Dolphins**: by day only, in a working breeze (force 1 to 6), a pod of three to six comes
  and rides your bow wave, leaping, either side of the stem. Hove to, they mill round you. A
  visit lasts a minute and a half to three minutes; then the pod peels away and runs off, and
  it's fifteen to thirty minutes before another comes. They leave as night falls.
- **Sharks**: two or three circle every wreck near you. Diving a wreck they're circling, now
  and then one takes a diver (a hand off your crew). Out in the deep water a shark or two
  cruises by now and then (up to three at once, fewer at night); they let a ship under way go
  by, but one lying still (hove to, or at anchor) draws them in to circle her a little off the
  hull. At anchor over a shoal they come far more often, and now and then one tears a fish off
  a line (it comes out of the shoal, not your hold). `World::sharks_about(p, r)` counts the
  sharks in the water near a point, for anything that puts a person over the side.

![whales off the bow](screenshots/whales.png)

On the islands, alongside the goats, boars and crabs: **sea turtles** hauled out on warm beaches
(tropical, arid and volcanic; slow, 4 meat) and **deer** in temperate and northern woods
(skittish: they bolt from further off, and quick; 3 meat).

## Adding a monster

1. `game/src/monsters/<name>.rs`: its state on `World`, when it appears, its tick (call it
   from `World::step`), and how it's fought. Add its knobs to `MonsterCfg`.
2. `game/src/render/monsters/<name>.rs`: `draw_<name>(r: &mut R3, ...)`, called from
   `Renderer::objects`. Reuse `models::{tube, bezier, blob}` for organic shapes.
3. Rows for it in `menu.rs` (settings and debug actions), and tests in `game/tests/`.
