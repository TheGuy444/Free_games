# Weather

Weather is split in two: what it **does** (simulated on server ticks, deterministic) and how it
**looks** (the renderer, every frame). Tuning one never changes the other.

| Where | What |
|---|---|
| `game/src/sea.rs` | wind direction and Beaufort force, gusts, swell trains, chop: the wave field ships float on |
| `game/src/weather.rs` | the storm that crosses the Deep, the Storm Wall at the world's edge, drifting fog banks, wind and storm damage to rigs and hulls |
| `game/src/freak.rs` | freak weather: whirlpools, white squalls (sudden wind spikes) and rogue waves, and what they do to ships |
| `game/src/render/weather.rs` | the sky (sun, clouds, storm ceilings, storms on the horizon), haze, fog banks, rain, lightning, color grade |
| `game/src/render/water.rs` | the sea surface shading (incl. sun glitter) and the near-sea swell mesh |

## The storm (simulation)

`World.storm` is a disc (`pos`, `r`) drifting with `vel`. Inside it: sails tear (worse under
more canvas), hulls take damage, ships get scattered, and the sea's local storm factor
(`Sea::storm_k`) raises swell, chop and wind. When it leaves the map, a new one comes in from
the east. The **Storm Wall** is a perpetual storm past `wall_r` from the world's centre.

Debug: `World::bring_storm_to(p)` parks the storm's heart over a point; `World::clear_storm()`
sends it off the map. Both are in the pause menu under **Settings → World (debug actions under Debug)**.

## Freak weather

Things the sea does without warning (`game/src/freak.rs`). They come to where the player is
sailing, with dice of their own (`Freaks::rng`), so they never shift the rest of the
simulation's rolls. Their shapes in the water are analytic in position and time
(`Sea::extra`) and added to the wave field, so ships ride exactly what's drawn.

- **Whirlpools.** Open out of Crown waters in open water, clear of land; 7-10 units across,
  spinning up over ~35 s and lasting 5-8 minutes. Anything afloat inside is dragged round with
  the spin and in toward the eye, and spun about a point at a time (quicker near the eye). Out
  at the rim, full sail will claw her out; in the throat (inner third) the sea wrenches her hull
  and canvas, and a weak hull goes down. Drawn as a funnel in the swell mesh, a dark throat and
  churning white arms turning with it.
- **White squalls.** A sudden local wind spike: a patch 10-15 units across that comes racing
  down the wind with 3.5-5.5 Beaufort steps more than the wind around it (`Sea::force_at`
  includes it). It splits canvas set to it on the first blow, then the usual gust damage
  (`weather_on_rigs`) and heel take over; the chop roughens under it. You get a warning when it
  forms upwind, ~30 units off. Seen from outside it's a small storm cloud with rain under it;
  under it the sky closes in like a storm. Likelier as the wind rises.
- **Rogue waves.** A lone crest two or three times the height of the sea around it (7.5 m at
  the least, up to 16 m), 20-30 units long, rolling in downwind (give or take 20°) with a hole
  in the sea in front of it. It breaks over each ship as its crest reaches her: bow-on (or
  stern-on) she climbs it and slams down for light damage; beam-on she's knocked flat: heavy
  hull damage, canvas torn, hands swept overboard, thrown round a point and carried to leeward.
  Small, tender hulls suffer most. You get ~20 s warning to turn her bow into it. Rare in fair
  weather, much likelier in a big sea and in storms.
- **Capsizing.** A rogue wave can roll a ship clean over (`freak::capsize_chance`). Beam-on
  it's a real chance; bow- or stern-on it almost never happens. A small, tender hull, canvas
  set aloft, a holed hull and a bigger wave all make it likelier. Short of capsizing, a beam-on
  hit lays her right over and she comes back up.

  | Sloop, typical rogue | Bow- or stern-on | 45° off | Beam-on |
  |---|---|---|---|
  | Bare poles | 1.4% | 4% | 31% |
  | Full sail | 2.2% | 6.4% | 51% |

  A galleon's odds are about half a sloop's; a longboat's are about 1.4 times. A capsized ship
  founders like any ship that goes down (`World::sink`): a quarter of her cargo floats, a
  quarter stays in the wreck for divers, and her captain gets away in the longboat. A longboat
  rolled over is death, as it is when a longboat sinks (see [DEATH.md](DEATH.md)). A lost ship
  of yours that capsizes is gone for good, the same as when she's sunk. Tuning:
  `Freaks::capsize` scales the odds (0 turns capsizing off).

### How freak weather meets the rest of the game

| Who | Whirlpool | Rogue wave |
|---|---|---|
| AI captains (pirates, merchants, privateers, your consorts) | crowd on sail and steer straight out | bring the bow (or stern, whichever's nearer) round into it once it's within ~75 m; a slow hull caught beam-on may not make it |
| Your mate (you've left the wheel, no anchor down) | the same | the same |
| You at the wheel | yours to steer | yours to steer |
| A ship at anchor | rides to her cable: only 30% of the drag, spun slowly | takes it as she lies |
| A swimmer off your ship | dragged round and in (weaker than a ship, so at the rim you can swim out); pulled under in the throat, where your breath runs down | breaks over you: knocks the wind out of you (16-40 ticks of breath, by the wave's height) and carries you downwind. Dive under it and it rolls over you |
| Grappled ships | grapples part if she's dragged or spun clear of the other hull | grapples part if she's thrown clear |
| Your ship while you're ashore, docked or taken | spared, and no freak weather comes | spared |
| Crown ships, ships already sinking | spared | spared |

Bracing (`World::brace_for_freaks`) runs after the AI captains and the mate give their
orders, and rolls no dice. Derelicts, ships with no crew and ships in a boarding action don't
brace.

All damage goes through `World::freak_hurt` into the shared `World::damage_ship` (docs/DAMAGE.md), so rogue waves leave smashed rail and stove planks on the side they broke over, and whirlpools leave sprung planks.

**Settings:** **Freak weather** on/off under **Esc → Settings → World (debug actions under Debug)**, with **Open a
whirlpool nearby**, **Bring a white squall down on me** and **Send a rogue wave at me** for
debugging. `World::clear_freaks()` clears the sea.

**Capturing:** `cargo run --release --example freakshots -- out whirlpool,rogue,squall`.

![a whirlpool from above](screenshots/whirlpool_overhead.png)

![a whirlpool off the bow](screenshots/whirlpool_deck.png)

![a rogue wave rolling in](screenshots/rogue_wave.png)

![a white squall coming down the wind](screenshots/squall_coming.png)

## How it looks

Each frame, `Sky::new` gathers what the sky needs: the sun and how much shows through, and each
storm in view as a **front** (bearing, distance, angular width, how visible, lightning).

- **Sun.** Light for shading comes from `SUN` (south-west, high). The disc and its glare sit at
  `SUN_SKY` on the same bearing but low over the sea (~13°), so it's in the picture when you
  sail toward it, and lays a **glitter path** on the water (`Renderer::glitter`). Clouds near
  the sun get warm rims. A storm overhead hides it.
- **Fair weather.** Drifting cumulus on a cloud deck 60 units up, moving with the wind.
- **A storm coming in.** Seen from outside, a storm stands on the horizon as a cumulonimbus:
  billowing towers, a ragged anvil leaning downwind, rain curtains hanging from its base to the
  sea, lightning flickering inside. Its side of the sky gets cloudier and darker as you near it.
  It fades into the haze past ~250 units and gives way to the overcast as you sail into it.
  `FRONT_TOP` sets how tall it stands.
- **Inside a storm.** A low ceiling of torn grey cloud, haze closing to ~65 units, rain, white
  lightning flashes, and a **grade** that drains the color, darkens and cools the frame and
  vignettes its corners.
- **The Storm Wall** shows as a front out past the world's edge once you're within ~90 units.
- **Fog banks** are a soft overlay from a coarse density grid, dimmed in storms.

## Settings

Under **Esc → Settings → Display**: rain on/off, lightning flashes on/off, storm darkening
(off / soft / full), sun and glare on/off. Freak weather on/off is under **World**, and the
storm, calm and freak-weather debug actions under **Debug**.

## Capturing

`cargo run --release --example lookshots -- out sun,front,kraken` writes the sun, a storm
coming in, and the kraken in a storm (any subset of `sun,front,kraken,quality,menu`).

## Day and night

A day runs 2400 ticks (24 minutes at the table), from 09:00 at the start of a game
(`game/src/clock.rs`). The light goes from 19:00 and it's full dark by 21:00; first light is at
05:00 and full day at 07:00. The hour shows in the sea panel (gold by day, pale blue by night).

By night the sun sets (its glare and glitter fade), the horizon warms at dusk and then closes
in dark blue, and the sky fills with twinkling stars, a faint band of the milky way and the moon
with a halo, which lays a cold glitter path across the water. Clouds show as dark shapes,
silvered toward the moon. The frame's grade (`Renderer::grade`) darkens and cools everything
except what shines (lanterns, the lighthouse, the moon and stars, the serpent's eyes and lights),
so those stay bright. Every ship hangs a lantern at her stern and her masthead.

What only happens in the dark: the sea serpent hunts calm water (docs/MONSTERS.md); dolphins
keep to the daylight.

**Settings:** **Night darkness** (off / soft / full) under **Esc → Settings → Display (skip to night or morning under Debug)**,
with **Skip to night** and **Skip to morning** for debugging.

![a calm night on deck](screenshots/night_deck.png)
