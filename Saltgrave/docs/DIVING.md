# Swimming and diving

Ashore on an island, walk down the beach into the sea and you're swimming. In the water you
move one step a tick (no running), and you can't swim out over open sea (water deeper than
`SWIM_MAX_DEPTH`) or through a ship's hull. Walk back up the beach to get out.

![swimming off the beach](screenshots/dive_swimming.png)

## Diving and breath

Press **Space** to dive, and Space again to come up. Under water you swim along the seabed.
You can only dive where the water is deeper than wading depth (about 1.5 m).

| | |
|---|---|
| Breath at Diving level 1 | 40 ticks (about 24 s) |
| More per Diving level | +2 ticks |
| Used under water | 1 a tick |
| Back at the surface (or ashore) | 5 a tick |
| Breath it takes to go down | 10 ticks |
| "Your lungs burn" warning | 12 ticks left |

The **breath gauge** at the top of the screen shows ten bubbles that pop as your breath runs
down, and it turns red and blinks when you're nearly out. If it reaches zero you **black out**:
you come to at the surface with no breath left, and one thing from your pack (never a tool or
weapon) has slipped away into the deep. Diving earns Diving experience, and so does everything
you catch or find down there.

![out of breath](screenshots/dive_out_of_breath.png)

## The reef

While you're in the water, life gathers round you. Each kind is one row of `reef::FAUNA`.

| Creature | Lives at depth | Take it with | Leaves | Harm |
|---|---|---|---|---|
| Reef fish (schools) | shallow to mid | spear | 1 fish | |
| Grouper | mid to deep | spear (2 hits) | 3 fish | |
| Crab | shallow | bare hands or spear | 1 meat | |
| Octopus | shallow to mid | spear (2 hits); inks away when you miss | 2 meat | |
| Moray eel | in its den in the rocks | spear (2 hits) | 2 fish | bites if you come too close: −6 breath |
| Stingray | glides over the bottom | spear (2 hits) | 2 fish | |
| Sea turtle | mid water | leave it be | | |
| Jellyfish | drifting in deeper water | can't be taken | | stings: −5 breath |
| Reef shark | over deeper water | spear (2 hits) | 3 meat | circles, then makes passes: −12 breath |

Fish goes in your pack as ship's goods and into the hold when you row back aboard. Meat goes
in as food.

![an eel in its den and a reef shark](screenshots/dive_eel_and_shark.png)

## The spear

The **spear** is made by hand from 2 branches, a stone and 2 grass twine (captain's level 2),
or bought at the Crown store. It hits for 2 and lands 70% of the time (plus 1% a level), and it
reaches a step further than a sword or axe. On land it hunts goats, boars and deer like any
blade. Under water it's the only weapon that works.

## Oysters and pearls

Oysters lie here and there on the seabed in water about 2 to 10 m deep. Swim down beside one
and press **E** to prise it open. About one in five holds a **pearl** (better with Diving
levels, up to one in two); a pearl is light, precious, and only ever found this way. A picked
oyster bed grows back after about 15 minutes.

![a pearl](screenshots/dive_oyster_opened.png)

## How it fits together

- `diving.rs`: the diver's state (`World::diver`), breath, blacking out, oysters.
- `reef.rs`: the creatures (`FaunaDef` table), how they move, spearing and grabbing. The reef
  rolls its own dice (`Reef::rng`), so diving never shifts the rest of the simulation.
- `walk.rs`: water is a kind of ground (`Ground::Water`) you can walk into from a beach.
- `render/underwater.rs`: the view under water (the seabed, kelp, coral, light, creatures).
- `game/on_foot.rs`: Space, E and the prompts while swimming; `game/screens.rs`: the gauge.
- Tests: `game/tests/diving.rs`. Screenshots: `cargo run --release --example diveshots`.
