# Your log, the chart and Crown bounties

You only know the islands you've been to. Sail within sight of one and its coordinates go into
your log; the chart fills in as you go. Back in the Crown, the **bounty outpost** at every hub
takes your coordinates for a pirate hold and hires Crown privateers to clear it out. When the
band is finished, the Crown pays.

The code is in `game/src/bounty.rs`, the rules are checked in `game/tests/bounty.rs`.

## The log and the chart's fog of war

- **Logging an island.** Come within `sight` (12 units, ~120 m) of an island's shore and it's
  logged: "Logged Kestrel Isle at 13°41'N 61°12'W". It has to be out of the wave fog first
  (see [WORLD_MAP.md](WORLD_MAP.md#waves-and-the-cap)): you can't log what's still under it.
  Docking at your cove counts too. The four Crown hubs are on every chart from the start.
- **Coordinates.** Every point on the chart has a latitude and longitude, the same on every
  captain's chart: the Crown's heart sits at 14°00'N 62°00'W, north is up, and one minute of
  arc is one world unit (~10 m). `World::coords(p)` formats them. The chart (`M`) shows yours
  under the region name, and when you plot a course (`N`) the cursor's coordinates show in the
  corner.
- **Fog of war on the chart.** The Crown's charts show the land, but an island you haven't
  logged sits under grey haze: no name in the nearest-islands list ("unexplored"), no goods,
  no owner. Once logged you see its goods, who holds it (your coves, NPC crews, and pirate
  bands, ringed in the band's colour) and any bounty on it (a gold mark).
- **Plotting a course.** `Q`/`E` on the plotting chart steps through the Crown hubs, your coves
  and the islands in your log, nearest first. You can still put the cursor anywhere and sail
  for open water.

## The bounty outpost

Dock at any Crown hub and open tab **7 Bounties**.

| | |
|---|---|
| The board | every pirate hold in your log: the island, its coordinates, the band, its fleet (ships and flagship), the bounty's state, the stake and the purse |
| Up / Down | pick an island |
| Enter | post a bounty on it (or re-hire, if its privateers were lost) |

A hold you haven't logged isn't on the board: the outpost tells you how many more there are
that you have no coordinates for.

### Posting

- **Rules.** You must be docked at a hub; the island must be in your log; a settled pirate band
  must hold it; only one bounty per band, and at most `max_open` (3) open at once.
- **The stake** is paid from that hub's storage: per privateer, 4 Rations, 4 Rum and 10 Powder
  (their provisions, powder and wages). It isn't returned.
- **The squadron** is one more privateer than the band has ships, up to 4, in the hull that
  answers the band's biggest: Sloops against a small rig, Brigantines against a Brigantine,
  Frigates against a Galleon. They muster in the hub's harbor at once, magazines full.

### The privateers

Crown privateers (`Faction::Hunter`, blue hulls and gold stripe) are real fighting ships,
not the untouchable Crown escorts:

- They sail out to the band's island, make for any band ship in its waters, and otherwise
  patrol round it.
- They fight any band ship of their quarry within `hunt_sight` (16) and anyone who shoots at
  them, with round shot from a broadside. They don't board or take prizes.
- Pirates fight them back: bands count them among the ships worth attacking, and rally to a
  band-mate under their fire. A band out to take a ship may board one and add her to its fleet.
- They never fight you, merchants or the Crown, and you can't harm them.
- Once the band is finished (or their bounty is settled) they sail home to the hub and stand
  down.

### The purse

The purse is set when you post, by the band's fleet: each small rig is 1 share, each
Brigantine-class ship 3, each Galleon-class 8, and never fewer than 3 shares in all
(`min_shares`), so even a lone cutter's purse is worth more than the privateers' stake. Each share is 1 Pearl, 4 Iron and 4 Hardwood,
and each Galleon-class ship adds a Cannon. There's no money in Saltgrave, so the Crown pays
in goods, into the storage of the hub where you posted.

| Who finishes the band | You're paid |
|---|---|
| You (your guns sank or your crew took its last ship) | the whole purse |
| Anyone else: the privateers, another band, a monster | the informant's share (half) |

**Lost privateers.** If every privateer is sunk the bounty still stands. Finish the band
yourself for the full purse, or press Enter on it again to hire a fresh squadron for a new
stake.

## Who are the "other players"?

Saltgrave's demo is single-player, so the "other players" who take up a bounty are NPC Crown
privateers. On a server the same board would list bounties for other captains to take up,
and `post_bounty` / `bounty_board` are the hooks for that.

## Tuning

Everything is on `OutpostConfig` (`world.outpost.cfg`): `sight`, `stake_per_hunter`,
`max_hunters`, `max_open`, `purse_per_share`, `shares`, `min_shares`, `informant_share` and `hunt_sight`.
The outpost rolls its own dice (`outpost.rng`), so posting never shifts the world's rolls.

## How it fits together

- `bounty.rs`: the log (`Outpost::logged`), coordinates, the board, posting, the purse, and
  the privateers' AI (`think_hunter`, `Role::Hunter`). `outpost_tick` runs last in
  `World::step`.
- `pirates.rs`: `member_lost` tells the outpost when a band is finished, and whether you did it.
- `world/mod.rs`: `hostile` (privateers against pirates only).
- `game/dock.rs`, `game/dock_panels.rs`: the Bounties tab. `game/screens.rs`: the chart's fog
  of war, pirate holds and coordinates. `game/deck.rs`: coordinates under the plotting cursor.
