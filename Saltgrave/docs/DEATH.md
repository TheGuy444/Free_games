# Death, lost ships and contested coves

Code: `game/src/respawn.rs` (state on `World::afterlife`). Tests: `game/tests/respawn.rs`.

## Dying

Walking the plank is death. That happens when you refuse a ransom, or when your longboat goes down
(sunk, or capsized by a rogue wave). You wake at your **home Crown hub** with no ship under you.

A ship that capsizes (see [WEATHER.md](WEATHER.md)) goes to the bottom like a sunk one: you get
away in the longboat, and a lost ship of yours that capsizes is gone for good.

| Lost | Kept |
|---|---|
| Everything in your pack (tools and weapons too) and your quiver | What you wear: bag, armor, the Cyclops headdress, and your spyglass (every captain has one) with its upgrades |
| Charms and tattoos | Skills and experience |
| The longboat and anything in her | Hub storage and the hangar |
| The ship you lost (see below), until you take her back | Your consorts, and your coves for 30 minutes |

## Your ship is never deleted

A ship leaves the world only by going to the bottom. If you lose your ship to boarders or
mutineers, she sails on under her new colours with her **hold just as you left it**.

- **A pirate band always keeps her.** Other prizes get stripped and scuttled when the winner is a
  small rig. Yours never does: she joins the band's fleet. If the fleet already has 5 ships, she
  sails as a free pirate under a prize crew. The band never breaks her up on its slip for a bigger
  hull.
- **She's on your chart** as a gold ring with her name, wherever she's sailing. She's also in the
  captain's log, with the crew who has her.
- **Take her back** the usual way: cripple her, board her and win the deck. She's yours again,
  her hold too. Then press **T** alongside to take command.
- If she's sunk before you get to her, she's gone for good, and you get word of it.

## Contested coves

When you die, every cove you hold has its colours struck. The flag over it comes down to half-mast in
white with a signal fire burning above it, its ring
on the chart turns white with a countdown, and it blinks on the minimap. You have **30 minutes**
(`ReclaimConfig::window`) to get it back.

- **Reclaim**: bring your own ship (not the longboat) to the cove's dock. If no contender is
  lying there, your colours go back up at once. Planting your flag there (**P**) does the same,
  or tells you which ship you have to drive off first.
- **Contenders**: every 20 s, each contested cove has a 50% chance to draw a pirate band patrolling
  within 140 of it. The band sends an escort, or its flagship if it has only one ship. The
  contender sails to the dock and runs up her colours. If she lies there **unopposed for 60 s**,
  the island is hers:
  - **An escort** founds a new band on the island, allied to the band that sent her. It settles
    its pacts with the neighbours the usual way (see [PIRATES.md](PIRATES.md)).
  - **A band's only ship** moves the whole band there. It's still one fleet to an island.
  - The warehouse goes into her hold, best goods first, as much as she can carry. The fields and
    defences go with the cove.
- **Faction battles**: a second band that goes for the same cove is at war with the first, and so
  are their alliances: flares, allies coming to help and war patrols all apply. Allies never go for
  a cove an ally is already after. Two rival contenders at the dock block each other, so nobody
  holds it until one is driven off or sunk.
- **Defending**: your ship or a consort at the dock means no contender can hold it. The cove can
  be fought over for the whole window.
- **Out of time**: a contender has to see her claim through (lie at the dock unopposed for the
  full `hold_ticks`) to take the island; just lying there when the window closes isn't enough. If
  the window closes before anyone has, the cove is **abandoned**: the island goes back to
  unclaimed and its warehouse is lost. The same goes for you: being at the dock when it closes
  doesn't keep it, you have to have reclaimed it.
- **Taking it back**: an island a band holds (one that took your cove, or any other pirate hold)
  can't have your flag planted on it until that band is finished. A bounty already posted on a
  band that moves house follows it to its new island.
| Signal fire over a contested cove | The chart's countdown |
|---|---|
| ![contested cove](screenshots/contested_cove.png) | ![contested chart](screenshots/contested_chart.png) |

- No raids are planned on a contested cove, and a raid already under way is called off when the
  contest opens: they're after the island itself now.

## Tuning (`ReclaimConfig`)

| Knob | Default | What it does |
|---|---|---|
| `window` | 30 min | How long a cove stays contested |
| `contest_every` | 20 s | How often each contested cove checks for a contender |
| `contest_chance` | 0.5 | Chance per check that a band in range sends one |
| `contest_range` | 140 | How far off a patrolling band ship will come from |
| `hold_r` | 7 | How close to the dock counts as lying there |
| `hold_ticks` | 60 s | How long a contender has to hold the dock unopposed |

The contest rolls its own dice (`Afterlife::rng`), so it never shifts the world's other rolls.
