# Pirate bands

Pirate bands are AI crews that start small at the Crown and build their way up out in the Deep.
They're the only pirates in the game: the old ones that spawned anywhere near you are gone.
The code is in `game/src/pirates.rs`, the rules are checked in `game/tests/pirates.rs`, and
`cargo run --release --example pirateshots -- out_dir` renders the screenshots below.

## Life of a band

1. **Muster at the Crown.** A crew of three walks down the pier at a Crown hub and takes a
   little **Cutter** (the "3-man rig") from the dock. They're in harbor, so nobody can touch them
   yet.

   ![muster](screenshots/pirates_muster.png)

2. **Pick a home.** Before they cast off they choose an island: an Islet, Isle or Stronghold out
   in the Deep that's charted, isn't yours, isn't another band's, and has deep enough water off its
   dock to float the big hull. They sail out to it.
3. **Build.** On arrival they lay a keel on the beach. The hull grows on the slip **over time,
   with no materials needed**: keel, ribs, planking, deck, masts, the same stages as the Crown
   shipwright's slip.

   ![slip](screenshots/pirate_galleon_on_the_slip.png)

4. **Territorial.** While it builds they patrol the waters round their island and now and then
   range much further out. They pick fights with **you or any pirate flying another band's
   colours** (including the old free-roaming pirates), except their allies (see
   [Factions](#factions-and-pirate-wars)), and only take on ships they reckon they
   can beat unless they're already being shot at. They give up a chase that drags them too far
   from home.
5. **Swap boats.** When the hull is finished they sail home. The old boat is broken up and its
   timbers (75% of her build cost) go into the new hull's hold along with whatever she carried.
   The new ship comes off the slip with her magazine full. If she needs a bigger crew, extra
   hands come down from the island and **row out to her** until she's fully manned. Then they set
   sail again, and the next keel goes down.

   ![crew rows out](screenshots/pirates_row_out.png)

6. **Fleets by conquest.** Every band starts solo, one ship. A band ship that's a medium or large
   hull and boards another pirate **takes her into its fleet**, so fleets grow by conquest and mix
   hull sizes, up to **5 ships**. A small rig can't spare a prize crew, and a full fleet has no
   room, so in those cases they strip the prize's hold and scuttle her. Fleet ships keep station
   off the flagship and join its fights. Whether they try to take a ship at all, and how they man
   her, is under [Sink or take](#sink-or-take) below.
7. **One island, one slip, a queue.** A band only ever has the island it first picked. Upgrades
   for every ship in the fleet queue for that one slip, flagship first, one hull at a time. When
   a ship's hull is ready, she sails home to swap.
8. **Losses.** Lose a ship and the strongest one left leads. If the hull on the slip was for the
   lost ship, it goes to the next ship that needs that hull, or else it's swept away.
9. **Refit at home.** A ship that's badly knocked about (hull or crew under 55%, sails worse),
   or down to her last couple of broadsides, breaks off and makes for home. She lies off the
   dock while the island patches her hull and sails, fills her magazine and rows out fresh
   hands from its [pool](#manning-a-prize) (the small rig only ever carries her three), then
   puts to sea again. She'll still turn and fight anyone who shoots at her band on the way.
10. **Bounties.** Log a band's island and you can post a bounty on it at any Crown outpost:
   Crown privateers sail out to fight them, and the Crown pays you when the band is finished
   (see [BOUNTIES.md](BOUNTIES.md)). Bands fight privateers like any rival. Bands and the
   Crown's privateer companies declare war on each other too (see [PRIVATEERS.md](PRIVATEERS.md)).
11. **Death.** When the band's last ship is sunk or taken, the band is finished. The hull on their
   slip is cancelled: a wave rolls up the beach, lifts the slip and the half-built hull, and they spin
   out to sea and go under in a swirl of foam and bubbles.

   ![swept](screenshots/pirates_swept_away_1.png)
   ![swept](screenshots/pirates_swept_away_2.png)

## Fleet tactics

- **Stick together.** Escorts join the flagship's fight, and if anyone shoots at *any* ship of
  the band, every ship within `rally_radius` comes about for the attacker, even one limping
  home to refit.
- **The kraken.** The ship it grips runs out both batteries and fires into the arms as each
  loads (they're on every side of her). Her band-mates come from anywhere within 40 (other
  pirates from 16), each takes her own berth round its head on the far side from the gripped
  ship, so they don't foul each other, lies broadside on ~4 off and fires as the guns bear
  on its head or the arms round her.
- **The sea serpent.** The ship it's hunting heaves to (there's no outrunning it) while her
  band-mates box her in: one off each beam a little way out, the next pair ahead and astern,
  so wherever it rears up alongside her it's between batteries. Nobody fires while it's under
  or circling with too little time to reload before it rears. When one more hit would only
  drive it off, they hold fire, if there are guns enough near to kill it and the ship it's on
  can take another strike, and fire together to finish it.

- **Hunting rivals.** Once a band has a real ship (Brigantine or bigger), half its excursions
  go looking for trouble off the nearest rival band's island instead of at random.

## Sink or take

The code is in `game/src/prizes.rs` and the rules are checked in `game/tests/prizes.rs`.

**The decision.** The first time a band sets on a ship, it decides once, for the whole fleet,
whether to sink her or take her:

| Band | Chance they try to take her |
|---|---|
| Has a medium or large ship, room in the fleet | 60% |
| ...and she's a bigger hull than one they already sail | +15% (75%) |
| Fleet full (5 ships): she'd only be stripped and scuttled | 25% |
| Only a small rig | 10% |
| Can't spare her a prize crew | half of the above |

Free-roaming pirates outside a band keep the old rule (board once she's slowed and they
outnumber her 5 to 4).

**Out to sink her.** Round shot until she goes down. They never grapple, except a ship with no
crew left or a captain in a longboat.

**Out to take her.** Chain shot until she's slowed, then grape to thin her crew, holding round
shot once her hull is under 35% so she doesn't sink under them. They grapple once she's slowed
and they have 5 hands for every 4 of hers. They give up and sink her instead if two minutes go
by without a grapple, if their own hull falls under 45%, or if their boarders are thrown back.

**The boarding.** The crews fight it out on deck, as before. Between pirates, a crew that's lost
half its hands and is outnumbered 3 to 2 **strikes its colours**, and boarders who've lost 60% of
theirs and are outnumbered **cut the grapples** and fall back to their own ship. A boarding
with you aboard either ship is fought on deck, by you: see [BOARDING.md](BOARDING.md).

### Manning a prize

1. **Pressed men.** Half the hands who struck join the winners.
2. **A prize crew.** She needs 30% of her complement aboard to sail (8 for a Brigantine, 15 for a
   Galleon, at least 2). Pressed men go first, then hands drafted from the ship that took her,
   then from the band's other ships within 25, best-manned first. No ship gives up hands below
   60% of her own crew, which keeps her above the 55% that sends a ship home. If there still
   aren't enough, she sails with what she has.
3. **Home to be manned.** The prize joins the fleet already making for home, where she lies off
   the dock to be patched and manned like any ship refitting.
4. **The island's pool.** Every band's island keeps a pool of idle hands: drifters out of the
   Crown who wash up there. Ships refitting at home, and new hulls coming off the slip, are
   manned from it one hand at a time.

   | Island | Most idle hands | When the band settles | Refills |
   |---|---|---|---|
   | Islet | 30 | 15 | empty to full in 30 min |
   | Isle | 50 | 25 | empty to full in 30 min |
   | Stronghold | 80 | 40 | empty to full in 30 min |

5. **Laid up.** If the pool runs dry, a ship lies off home until she's fully manned, or until
   she's 70% manned and the pool is still empty, when she puts to sea short-handed.

NPC bands still pay no wages and need no food. The pool is their only cost, and it's what stops a
band from manning five Galleons straight off: a fleet of five Galleons needs 250 hands, about
three hours of a Stronghold's drifters.

### What it does

`cargo run --release --example boardlab -- 24` puts two band fleets to sea within sight of each
other, 24 seeds each, and counts what becomes of the beaten side's ships. Most even duels end
with both sides breaking off to refit (hull or crew under 55%), so "got away" is high there.

| Match | Beaten ships sunk | Taken into fleet | Taken, stripped, scuttled | Got away | Winner's ships lost | Hands pressed | Least-manned ship after |
|---|---|---|---|---|---|---|---|
| Brig v Cutter | 25% | 62% | 0% | 12% | 0 | 0.3 | 52% |
| Brig v Brig | 21% | 8% | 0% | 71% | 0 | 0.3 | 69% |
| 2 Brig v Brig | 71% | 29% | 0% | 0% | 0.04 | 1.0 | 66% |
| Galleon v Brig | 12% | 58% | 0% | 29% | 0 | 2.6 | 54% |
| Galleon v Galleon | 17% | 4% | 0% | 79% | 0 | 0.4 | 72% |
| 3 fleet v 2 fleet | 47% | 43% | 2% | 8% | 0.12 | 2.3 | 42% |
| 5 fleet v 3 fleet | 82% | 4% | 11% | 3% | 0.54 sunk, 0.12 taken | 1.4 | 66% |

Across a 4-hour `pirateworld` run (seeds 3, 7 and 11), bands set out to take about 40% of the
ships they fought (most fights are cutters, which rarely try). About 40% of those attempts
turned into sinking her instead. 10 to 19 prizes were kept per run. Island pools did nearly all
the manning, about 600 hands a run, against 9 to 11 pressed and 24 to 33 drafted. Ships waited
on a dry pool for 0.4 to 18 ship-minutes a run.

## The pirate world

Up to 15 bands are at sea at once, each a fleet of at most 5 ships. When the last ship of a band
is sunk or taken (say four sunk and the fifth captured), the band is finished, its island is
free again for any band to claim, and new bands keep mustering at the Crown hubs and building
up from a cutter. `cargo run --release --example pirateworld -- 120 3` leaves the pirates to
it for two sim hours (about 6 s) and logs the bands at sea, every band wiped out and whether
its island came free, along with how the fights ended and where the hands came from. Seed 3,
four hours (`-- 240 3`): 42 bands mustered, 15 at sea at once, 33 rival pairs came to blows, 19
prizes kept and 2 scuttled, the biggest fleet 5, 27 bands wiped out, and 17 of their islands
claimed again by new bands. (Before the prize rules this read 68 prizes in two hours, but most
of those came from one bug: a band ship kept grappling the prize it had just taken, so the same
ship joined the fleet over and over while the winner's crew bled away. Band ships now drop any
target that isn't hostile, and a prize can only join a fleet once.)

### Monster trials

`cargo run --release --example fleetlab -- 12` raises each monster under the flagship of
fleets of one to five ships (a Brigantine leading, then Cutter, Brigantine, Cutter,
Brigantine, the mix a band takes by conquest; plus a lone Cutter), 12 seeds each, and reports
how they do. The kraken is fought in a force 9.5 storm, the serpent on a calm night.

Kraken (before these tactics: 1 ship lost every time, 2 ships lost 92% of the time):

| Fleet | Slain | It took a ship | Fight (s) | Ships lost | Hull lost | Crew lost |
|---|---|---|---|---|---|---|
| 1 Cutter | 83% | 17% | 22 | 0.17 | 71% | 44% |
| 1 | 100% | 0% | 12 | 0 | 19% | 11% |
| 2 | 100% | 0% | 10 | 0 | 13% | 8% |
| 3 | 100% | 0% | 8 | 0 | 7% | 1% |
| 4 | 100% | 0% | 10 | 0 | 10% | 2% |
| 5 | 100% | 0% | 9 | 0 | 8% | 1% |

Sea serpent (before: every fleet size only drove it off, never killed it):

| Fleet | Slain | Driven off | Fight (s) | Ships lost | Hull lost | Crew lost |
|---|---|---|---|---|---|---|
| 1 Cutter | 0% | 100% | 47 | 0 | 34% | 22% |
| 1 | 0% | 100% | 35 | 0 | 11% | 7% |
| 2 | 42% | 58% | 36 | 0 | 6% | 2% |
| 3 | 58% | 42% | 29 | 0 | 2% | 3% |
| 4 | 58% | 42% | 30 | 0 | 3% | 0% |
| 5 | 83% | 17% | 29 | 0 | 1% | 0% |

The rules are checked in `game/tests/pirate_fleets.rs`.

## Factions and pirate wars

The code is in `game/src/factions.rs` and the rules are checked in `game/tests/factions.rs`.
Fleets keep their limits: **5 ships to a fleet, one fleet to an island**. A faction is a pact
between fleets, not a bigger fleet.

1. **Neighbours.** When a band reaches its island and claims it, it settles things with every
   band already settled within `region_radius` (60) of it, nearest first. Each pair either
   **allies** or **goes to war for the region**, even odds. Bands already at war stay at war.
2. **Alliances.** Two bands that ally found an alliance, named for the founder's island
   ("the Brethren of ..."). A band that allies with a member joins it. A band only ever
   belongs to one alliance, so a band from one alliance can't ally with a band from another:
   they go to war instead. Allies never fire on, board or hunt each other.
3. **Wars.** A war is between sides: war on one member of an alliance is war on all of them,
   and a band that joins an alliance takes up its wars (and brings its own). A band at war
   sends about a third of its patrols (`war_hunt_chance`) into the waters off the nearest
   enemy island to look for a fight. Bands that are neither allied nor at war still fight when
   they meet, as before.
4. **Signal flares.** When a ship of a band in an alliance is hit by an enemy (you included),
   the band sends up a red flare over her (at most one every 45 s). Every allied fleet with a
   flagship within `flare_radius` (60) of it, and patrolling or outbound, comes about and makes
   for the flare at full sail, its escorts in company, and engages whoever the flare is against
   once in reach. A flare burns for 90 s, or until the ship they're fighting is sunk or taken.
   Fleets that answer can be hit and send up flares of their own, which is how one skirmish
   pulls in whole alliances.
5. **Mutiny.** Once a day (every 2400 ticks, 24 minutes) every ship in an alliance's fleet rolls
   a **5% chance of mutiny**. Ships of bands outside any alliance never roll. The fight on deck
   costs her a fifth of her hands, and then:
   - **An escort breaks away.** The mutineers hoist their own colours as a new band ("the
     *ship* mutineers"), leave the fleet and make for the nearest unclaimed island, where they
     settle like any band. They're at war with the whole alliance they left, so their old
     fleet-mates will usually turn on them before they get clear. If there's no island left to
     claim, she turns free pirate.
   - **The flagship rises.** The crew throw over their captain's pact: the whole band leaves
     the alliance and is at war with its old allies. An alliance down to one band dissolves.

   Mutineers can found a band past `max_bands`; no new band musters at the Crown until the
   count is back under it.

Across 4-hour `pirateworld` runs (seeds 3, 7 and 11): 4 to 12 alliances formed, the biggest 3
or 4 bands, and many broke up again (1 to 9 dissolved); 4 to 14 wars were
declared; 8 to 21 flares went up and were answered 6 to 14 times; 3 to 5 mutinies, most of them
flagships taking their band out. No alliance grew past 4 bands.

## Tiers

| Tier | Hull | Crew | Build time (default) |
|---|---|---|---|
| Small | Cutter | 3 | from the Crown dock |
| Medium | Brigantine | 24 | 30 minutes |
| Large | Galleon | 50 | 1 day |

## Tuning

Everything is on `World::pirate_cfg` (`PirateConfig`). All times are in sim ticks (0.6 s each),
and `pirates::secs(n)` converts seconds to ticks.

| Field | Default | What it does |
|---|---|---|
| `max_bands` | 15 | most bands at sea at once (each a fleet of up to `max_fleet` ships) |
| `max_fleet` | 5 | most ships in one band's fleet |
| `spawn_every` | 120 (72 s) | ticks between new bands mustering |
| `hulls` | Cutter, Brigantine, Galleon | the hull for each tier |
| `small_crew` | 3 | hands aboard the small rig |
| `medium_build_ticks` | `secs(30 * 60)` | medium hull build time |
| `large_build_ticks` | `secs(24 * 60 * 60)` | large hull build time |
| `home_radius` | 22 | how far past the home shore they normally patrol |
| `roam_radius` | 70 | how far an excursion takes them |
| `roam_chance` | 0.2 | chance a new patrol point is an excursion |
| `sight` | 11 | how far they spot a target (x1.3 in home waters) |
| `salvage` | 0.75 | share of the old boat's build cost that goes into the new hold |
| `refit_below` | 0.55 | a ship goes home to refit when her hull or crew falls under this share |
| `repair_rate` | 0.01 | share of hull and sails the island puts back each tick while she refits |
| `rally_radius` | 25 | how far a band's ships come to help one of theirs that's under fire |
| `hunt_chance` | 0.5 | chance an excursion goes hunting off the nearest rival band's island |

Factions are on `World::factions.cfg` (`factions::FactionConfig`). Factions roll their own dice
(`factions.rng`), so they don't shift any other system's rolls.

| Field | Default | What it does |
|---|---|---|
| `region_radius` | 60 | bands whose islands are closer than this ally or go to war |
| `ally_chance` | 0.5 | chance two neighbours ally rather than go to war |
| `flare_radius` | 60 | how far from a flare an allied fleet comes to help |
| `flare_ticks` | `secs(90)` | how long a flare's call stands |
| `flare_cooldown` | `secs(45)` | no new flare from a band this soon after its last |
| `mutiny_chance` | 0.05 | chance, each roll, that a ship of an alliance's fleet mutinies |
| `mutiny_every` | 2400 (one day) | ticks between mutiny rolls |
| `mutiny_losses` | 0.2 | share of her hands lost in the fight on deck |
| `war_hunt_chance` | 0.35 | chance a band at war sends its next patrol to the nearest enemy island |

Sink-or-take, boarding and manning are on `World::prizes.cfg` (`prizes::PrizeConfig`):

| Field | Default | What it does |
|---|---|---|
| `take_chance` | 0.60 | chance a band with a real ship and room in its fleet sets out to take her |
| `take_chance_full` | 0.25 | the same with the fleet full (for plunder) |
| `take_chance_small` | 0.10 | the same for a small rig |
| `bigger_bonus` | 0.15 | added when she's a bigger hull than one they sail |
| `short_handed` | 0.5 | odds multiplied by this when they can't spare her a prize crew |
| `spare_below` | 0.35 | out to take her, no round shot once her hull is under this |
| `board_odds` | 1.25 | hands for each of hers before they grapple |
| `give_up_after` | `secs(120)` | a fight to take her with no grapple this long becomes a fight to sink her |
| `give_up_hull` | 0.45 | so does one where their own hull falls under this |
| `strike_below`, `strike_odds` | 0.5, 1.5 | a pirate crew strikes at this share of its hands, outnumbered this much |
| `repel_below` | 0.4 | boarders fall back at this share of their hands, outnumbered |
| `press_share` | 0.5 | share of a crew that struck who join the winners |
| `prize_crew` | 0.3 | share of her complement a prize needs to sail (at least 2) |
| `donor_floor` | 0.6 | no ship drafts hands below this share of her own crew |
| `donor_radius` | 25 | how close the band's other ships must be to send hands |
| `pool_cap` | 30, 50, 80 | idle hands an Islet, Isle, Stronghold holds |
| `pool_start` | 0.5 | share of the pool there when the band settles |
| `pool_fill_ticks` | `secs(30 * 60)` | an empty pool fills in this long |
| `lay_up_crew` | 0.7 | with the pool dry, a ship at home puts to sea at this share |
