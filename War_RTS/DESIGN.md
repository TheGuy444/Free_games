# war-rts design

A turn-based, map-based war game in the spirit of *War in the Pacific*, at world scale.
There is no peace phase: **the game starts at war**. One turn is one week.

## Scale target

An average war kills about **30 million** soldiers; the bloodiest about **50 million**.
Battles are about **10–15k** units. Every soldier in a battle is simulated individually.

Measured with the default rules on 12 generated worlds (`war run --seed N`):

| | |
|---|---|
| Dead per war | 30.0M – 35.4M over 8 seeds (default rules) |
| War length | 150 – 190 turns (3–3.5 years of weeks) |
| Battles per war | ~11k, average size ~10k, max 18k (frontage cap) |
| Armies on the map | ~15k (one garrison per country per city, ~2k field armies marching) |
| Turn time | ~80 ms on a 2-core cloud VM; a whole war in ~15 s |
| Scale gate | 2,000 battles × 10–15k units (25M units) in under 3 s on 2 threads |

## The map: Country → Region → Sub-region

Think **USA → California → Los Angeles**.

The map is a raster (1600 × 800 by default, wraps east–west). Every land pixel belongs to one
sub-region; sub-regions are grown from city sites, nearest city first with noisy borders, so they
are solid, irregular shapes that never cross water. City spacing follows a density field: tight
clusters on fertile lowland, big empty sub-regions on high ground. Sub-regions group into regions,
regions into countries. Two sub-regions are neighbours when they share a border.

- **Country.** You play one. A country is a set of regions.
- **Region.** A state or province. You own it only when your alliance holds **every** sub-region
  in it. Until then it is *contested*, and every sub-region in it produces at 75%.
- **Sub-region.** A city and the land around it. This is what the war is about, and where battles happen.

What a sub-region holds:

| Field | What it does |
|---|---|
| population | Manpower — but only for its **core** country. Conquered people don't enlist. |
| industry | Factory points: turns steel and oil into equipment |
| resources | Steel, oil, food per turn |
| arsenal | Equipment stored here. Recruits are raised where the equipment is. A captured city keeps 40%, the rest is destroyed. |
| fort, fortress | Defense bonus. A held fortress gives the whole region +10% defense. |
| damage | Battles wreck a city (up to −25% output per battle); it repairs 2%/turn when quiet. |
| terrain | Defense bonus, armor penalty, and frontage (how many men fit in a battle) |

### The war machine

Each turn every country:

1. Collects resources, factory points and manpower from every sub-region **connected to its capital**
   through its alliance's territory. Cut off = produces nothing.
   Output is scaled by: core 100% / occupied 35% × contested-region 75% × (100 − damage)%.
2. Builds equipment in its production mix (steel, oil, factory time per unit type).
   No oil → no tanks; spare factory time makes infantry kit.
3. Mobilizes: manpower + equipment in connected arsenals → new troops at those cities,
   **capped by how many soldiers its food can feed**.
4. Feeds the army. Short of food → starvation losses.

Troops cut off from their capital lose 3% per turn. Lose your factory cities, your farms or your
link to the capital, and the army withers. That's the strategic game.

## Armies

Every soldier outside a battle is in an **army** standing in a sub-region.

- A **garrison** holds a sub-region. It doesn't move; new recruits join it. One per country per city.
- A **field army** is detached from a garrison or another army and marches to a goal.
  On arrival it can hold as a field army or join the garrison there.
- Armies of one country in one place heading to the same goal merge and march together.

**Travel time depends on what the army is made of.** The slowest unit sets the pace, and each type
copes with terrain differently (speed per turn on plains; % of that by terrain):

| | Base | Forest | Hills | Jungle | Mountains |
|---|---|---|---|---|---|
| Infantry | 6 px | 70% | 70% | 50% | 40% |
| Armor | 12 px | 50% | 60% | 20% | 15% |
| Anti-tank | 5 px | 60% | 60% | 40% | 30% |

A sub-region is ~10 px across. Inside your alliance's territory everyone moves 4× faster (roads,
rail). Routes are planned for the army's composition (fastest path), and **entering enemy ground ends
the move for that turn**, so you fight your way in one sub-region at a time. Tanks alone cross a
country in about half the time a mixed army with towed guns takes.

## Orders: macro feeds micro

- **Send an army to a region** — it marches there, then fans out over the region's sub-regions
  as your standing **region order** says:

  | Policy | Places troops |
  |---|---|
  | Even | evenly over reachable sub-regions |
  | Concentrate | all on the weakest enemy-held sub-region (break in), else the most threatened friendly one |
  | Counter | each unit type where it beats what the enemy has |
  | Objectives | by value: factories, resources, cities, forts |
  | Hold | by enemy strength next door |

  **Pins** are hand placements the policy works around.
- **Send an army to a sub-region** — the micro option.
- **Detach** any number of each unit type from an army or garrison and send them somewhere.
- **Halt** stops an army where it is.
- Placement is a pure function of the start-of-turn state, so the UI can preview it.

## Battles: rock-paper-scissors per sub-region

Any sub-region with both alliances present after movement has a battle.

- Triangle: **armor beats infantry, anti-tank beats armor, infantry beats anti-tank**
  (`MATCHUP` table: 150% / 100% / 67%). The table is data; adding types is adding rows.
- **Frontage**: each side fights with at most ~4.5k (mountains) to 9k (plains) units per turn.
  The rest wait in reserve. That is what keeps battles at 10–18k.
- Each round every engaged soldier rolls to hit, aims at the type it beats, damage scaled by matchup,
  terrain (tanks hate mountains, jungle, cities), and the defender's terrain + fort + fortress bonus.
- 20 rounds per turn. A side breaks below 55% of its engaged strength.
  - A broken defender with real reserves behind it **holds**; the fight continues next turn.
  - Otherwise the loser retreats to a neighbouring friendly sub-region — or, if there is none,
    is **destroyed** (encirclement).
- Battles are independent, so they run in parallel on all cores, each seeded from
  `(war seed, turn, sub-region)`. Same result on 1 thread or 64.

## Turn order

1. Orders (simultaneous, all decided from the start-of-turn snapshot)
2. Movement: armies march; armies reaching a region fan out by its region order
3. Battles in every sub-region holding armies of both alliances (parallel)
4. Losses, captures, arsenal seizure, war damage, retreats, encirclements
5. Region ownership (all sub-regions or nothing), capitals relocate if lost
6. Economy (income, production, mobilization into garrisons, food)
7. Attrition (cut off, starving); merge and tidy armies

## How a war ends

Each alliance has **war pressure** = ground lost (scaled so losing 85% of your pre-war sub-regions = 100)
\+ dead as a share of its pre-war population (1.5% = 100). At 100 it surrenders. This is what bounds
a war at 30–50M dead.

## Tuning knobs (`world::Rules`)

All integers. The CLI exposes the main ones (`war run --help`-style flags in `crates/war-cli`).

| Rule | Default | Effect |
|---|---|---|
| `lethality_pct` | 150 | damage multiplier — casualties per battle |
| `max_rounds` | 20 | rounds per battle per turn |
| `break_pct` | 55 | a side breaks below this share of its starting strength |
| `frontage_pct` | 100 | battle size |
| `exhaustion_permille` | 15 | dead/population at which an alliance quits — **total war casualties** |
| `capitulation_pct` | 15 | share of pre-war ground at which an alliance quits |
| `initial_troops_per_kpop_milli` | 13,000 | armies at the start (≈ 1.3% of population) |
| `manpower_per_kpop_milli` | 150 | weekly recruits per 1000 population |
| `occupied_eff_pct` / `contested_eff_pct` | 35 / 75 | output of conquered / contested ground |
| `friendly_move_pct` | 400 | march speed inside your own territory |

## Code map

```
crates/war-core   the simulation (std only)
  map.rs          Country / Region / SubRegion, the raster, terrain, adjacency
  army.rs         armies, speeds, route finding, marching, arrival times
  world.rs        live state, Rules, war pressure, checksum
  worldgen.rs     seeded procedural world (stand-in for a real-Earth scenario)
  orders.rs       orders, region orders, policies
  alloc.rs        region order → sub-region placement; movement legality
  battle.rs       per-soldier battle resolution, parallel runner
  economy.rs      income, production, mobilization, food, attrition
  supply.rs       connectivity to the capital, start-of-turn snapshot
  turn.rs         the turn pipeline
  ai.rs           opponent AI (uses the same orders as a player)
  ledger.rs       casualty totals, battle summaries
  render.rs       map colours and a software render (PNG export)
crates/war-cli    `war run | bench | map [--png]`
crates/war-server std::net HTTP server + the browser client (web/index.html)
```

## Not built yet

- **Real-Earth scenario**: data files for countries → states/provinces → cities, replacing the generator.
- **Smooth borders**: the client draws the raster with square pixels when zoomed in;
  vector outlines would look better.
- Previewing a region order's placement before the army arrives.
- **Navy and air** (islands are sunk for now because nothing can reach them).
- **Save files and replays** (seed + orders is already enough to replay a war).
- Morale, experience, supply distance, weather, production queues, diplomacy inside alliances.

## Playing in the browser

`war-server` serves the client and a small JSON API on localhost (`std::net`, no dependencies).

| Route | |
|---|---|
| `GET /api/meta` | countries, regions, sub-regions (static) |
| `GET /api/raster` | the map raster, run-length encoded u32 pairs |
| `GET /api/state` | control, armies (with routes and ETAs), economy, the war |
| `GET /api/route?army=&sub=\|region=[&inf=&arm=&at=]` | route + turns to arrive, for an army or a detachment |
| `POST /api/order?kind=move\|detach\|halt\|region_order&...` | queue an order for your country |
| `POST /api/end_turn?turns=N` | run turns (AI plays everyone else) |
| `POST /api/play_as?country=N` / `POST /api/auto?on=1` | choose your country / let the AI run it when you give no orders |
