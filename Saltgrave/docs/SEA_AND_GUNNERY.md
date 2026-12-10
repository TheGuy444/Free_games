# Sea state & 3D gunnery

This adds two things to the slice: a readable **sea state** that affects travel and fighting, and
**cannon fire as real 3D projectiles** that can fall short, go over, skip off the water, or meet
a wave crest. Both live in the authoritative tick and stay deterministic for a seed.

![broadsides in a rough sea](screenshots/broadside_rough_sea.gif)

## One wave function for everything

The water surface is an analytic function of position and time (`sea.rs`): a few sine trains
per swell system plus a few for chop, scaled locally by exposure, storm, current and gusts.

- The **server** samples it on ticks: how far a hull is rolled when its broadside fires, whether a
  ball clears a crest, how high a target sits.
- The **client** samples the same function at `tick + alpha` every frame to shade the water, heave
  and roll the ship models, and draw the roll gauge.

Ship models are built from the same `HullSpec` dimensions (length, beam, freeboard, rig height)
that cannonballs collide with, and balls are drawn from their own simulated sub-step paths. What a
captain sees is what the simulation computed.

## The sea

| Force | Name | Swell (open Deep) | Chop | Sloop roll* |
|---|---|---|---|---|
| F2 | light breeze | 0.3 m | 0.1 m | 1.5° |
| F4 | moderate breeze | 1.1 m | 0.4 m | 5.8° |
| F6 | strong breeze | 2.4 m | 0.7 m | 12° |
| F8 | gale | 4.2 m | 1.1 m | 21° |

\*95th-percentile roll in beam seas, from `cargo run --release --example gunlab -- --roll`.
A tile is ~10 m; wave periods are real for their length (the long swell rolls by every ~7 s).

- **Wind** still blows toward one of the 8 grid directions (sailing stays on the 8-way grid) but now
  has a **Beaufort force** that drifts between ~1 and 7.5, mean-reverting to a moderate breeze.
- **Gusts** are a noise field that drifts downwind at a speed tied to the force. They darken the
  water before they reach you and change the force you feel (±20%).
- **Swell** builds slowly (~50 s time constant) toward the equilibrium for the wind and outlives
  it. A wind shift starts a *new* swell from the new direction while the old one decays, so for a
  minute or two you sail in **cross seas** (the HUD says so).
- **Chop** follows the wind within seconds. It is up to 2.3x steeper where **wind runs against a
  current**, which makes currents uncomfortable to fight in when the wind is against them.
- **Exposure**: shallow water, water near land, Vell harbor (the boom) and the Crown's reef fringe
  are sheltered. New players in Crown waters get a calm sea; the Deep is open.
- **Storms** add up to +4.8 force and multiply swell and chop locally.

### What it does to travel

| Effect | Rule |
|---|---|
| Wind strength | Speed x0.22 in a flat calm, about x1.1 at F4, up to x1.2 in a gale |
| Head seas | Small hulls lose up to half their speed; a Galleon loses about half as much (scaled by hull length) |
| Following seas | Up to +8% (surfing) |
| Chop | Up to −12%, less for big hulls |
| Leeway | Every hull drifts to leeward a tile at a time; light hulls and set canvas drift most. Can set you onto shoals |
| Over-canvas | Above F6.8 outside storms, full sail tears; in storms, set canvas tears faster than furled |

### Handling: weight, way and the helm

| Effect | Rule |
|---|---|
| Way | A hull's speed (`Ship::way`) eases toward what wind and canvas give (`effective_speed`): about 63% of the gap in 0.4 + 0.4 x length ticks when gathering way (a cutter ~1.3, a galleon ~2.3) and 0.8 + 0.6 x length when losing it, so she carries her way. Longboats under oars answer at once (`world::gather_way`) |
| Your helm | Your own ship sails on **any heading** (`Ship::heading`), not just the eight. The wheel sets the rudder: how long A/D is held each tick counts (`Intent::helm`), so a tap is a few degrees and holding puts it hard over. The rudder goes 65% of the way to the wheel each tick (`RUDDER_BITE`), so she starts swinging, builds, and carries on a moment after you let go. Hard over with good way on she turns 45° over her `turn_ticks` a tick (`turn_rate`) |
| Steerage | Her turn rate scales with way: 30% with none (`DEAD_STEERAGE`), full from 45% of her best speed (`FULL_STEERAGE`). AI hulls: under 20% (`STEERAGE_WAY`) each turn takes a tick longer |
| Course | She runs a straight line on her heading, a tile at a time in each axis (`Ship::sub`); blocked one way, she scrapes along the other (losing 10% of her way) rather than stopping dead. Her footprint, broadside arcs and the AI go by the nearest of the eight (`facing`) |
| Point of sail | For your ship it's blended between the eight by the angle off the wind (`wind_factor_at`), so speed changes smoothly as she comes round |
| Turn scrub | Each 45° of turn keeps 93% of her way (`TURN_SCRUB`, pro rata for less); groundings and collisions keep 30% |
| Swing | Your ship is drawn on a smooth curve: position and heading are cubic Hermite through the tick, leaving at last tick's velocity and turn rate (`Ship::pose`), so there's no kink or jerk at a tick. AI hulls sweep through each turn over the ticks it takes (`swing_from`/`swing_len`/`swing_age`). Cannon shot collides with every hull as drawn |
| Wheel lead | On screen your bow answers the wheel the moment you press it (up to ~3.5°, on a spring, `render::hulls`), before the turn proper arrives on the next tick; the deck camera rides it |
| On screen | `render::hulls`: heave, pitch and roll are damped springs pulled toward the wave field's push (roll period 1.7 + 0.55 x length s, lightly damped), plus outboard heel in a turn and bow lift as she gathers way. For show only; gunnery reads the waves directly |

`cargo run --release --example hullfeel -- out_dir Galleon` prints a hull's way, turn rate and
raw vs sprung roll and pitch through a set-sail / turn / strike run.

## Gunnery

Each gun throws a ball (grape throws a canister of 4 pellets) with a real muzzle velocity and
gravity, integrated in **12 sub-steps inside the 0.6 s tick**. All damage still lands on the tick.

### How a broadside is laid

The gun captain picks the target, predicts where it will be when the ball arrives (leading a moving
hull), allows for wind drift, solves the elevation for that range and aim height (hull for round,
rig for chain, deck for grape), and fires. Then the errors come in:

| Error | Shared by the whole volley? | What reduces it |
|---|---|---|
| **Roll** (wave-driven) | yes | Firing when the lamp says ON; Gunnery (allows for 11% at level 1, up to 80%) |
| **Heel** (steady, wind on sails) | yes | Gunnery (allows for 65–95%); shortening sail |
| Yaw from chop | yes | Calm water; crew |
| Range estimate | yes | Gunnery; clear air (fog adds error) |
| Laying scatter | per gun | Gunnery and crew efficiency |
| Lead on a moving target | per gun | Gunnery (leads 55–95% of the motion) |
| Wind drift in flight | per ball | Gunnery (allows for 30–80%); heavier shot |

Because roll, heel, yaw and the range guess are drawn once per volley, a badly timed broadside goes
short (or long) **all together**. That's the skill expression: the HUD shows, for each side, what a
broadside fired on the next tick would do (**ON**, **LONG 3.2°**, **SHORT 6°**), and the swell is
regular enough to time. AI pirates wait up to 4 ticks for the roll; merchants are sloppier.

Starboard-down roll points the starboard guns low and the port guns high. Under sail the ship heels
to leeward, so the lee battery points at the water and the weather battery points high. That's the
historical wind-gauge trade-off: the leeward ship tends to fire high into rigging, the windward ship
low into the hull.

### What a ball can do

Each sub-step, the ball's segment is tested against the sea surface, land, and every nearby hull's
**hull**, **deck** and **rig** boxes in that ship's own heaving, rolling, pitching frame. The first
contact wins:

| Outcome | Effect |
|---|---|
| Hull | Full damage. Low on the hull (*between wind and water*) is +40% |
| Deck | Crew and some hull: grape's job |
| Rig | Sails: chain's job. Round shot punches through and flies on. Furled rigs are a smaller, sparser target |
| Water, flat and fast (round shot) | **Skips** up to twice and flies on, slower; can still hit |
| Water | Plunges in with a column of spray. Counted short, over or wide for the shooter |
| Land | Dirt and dust |
| A ship it can't harm | Stops with a thud (Crown rules, non-hostile) |

Damage scales with impact speed (long, slow shots hit softer). The shooter gets a floating summary
when the last ball lands ("2 hit · 1 short"), and the captain's log keeps a running record.

### Measured (gunlab, Sloop vs Brigantine abeam, round shot)

| | Range 3 | Range 5 | Range 7 |
|---|---|---|---|
| F2, Gunnery 1 | 100% | 89% | 55% |
| F4, Gunnery 1 | 100% | 85% | 46% |
| F6, Gunnery 1 | 95% | 70% | 40% |
| F8, Gunnery 1 | 72% | 40% | 24% |

At F6, range 5: Gunnery 1 hits 71% firing blind and 90% firing on the roll; Gunnery 80 hits 93%
and 99%. A Brigantine broadside-on is the easiest target there is; a crossing Cutter at F4 drops a
Gunnery-1 crew to 77% (mostly wide, from under-leading). Full table: `cargo run --release --example gunlab`.

## Ship upgrades: bronze, iron and steel

Every hull comes out of the yard with stock guns and bare planking. A shipwright (the
**Shipwright** tab at a Crown hub, paid from hub storage then the hold, or the **Refits** tab at
your cove, paid from the warehouse then the hold) fits the next tier of either, in order:
bronze, then iron, then steel. Proving the guns and hanging the plate takes Founding. The tiers
are rows in `upgrades::GUNS` and `upgrades::PLATES`:

| Guns | Reach | Muzzle speed | Strikes | Reload | Scatter | Per gun (both sides) | Founding |
|---|---|---|---|---|---|---|---|
| Stock | x1 | x1 | x1 | x1 | x1 | | |
| Bronze | x1.08 | x1.05 | x1.1 | x0.92 | x0.9 | 3 bronze, 1 hardwood | 5 |
| Iron | x1.16 | x1.1 | x1.25 | x0.95 | x0.85 | 5 iron, 1 charcoal, 1 hardwood | 10 |
| Steel | x1.26 | x1.18 | x1.4 | x0.85 | x0.75 | 3 steel, 1 iron, 1 hardwood | 18 |

| Plate | Shot on the hull | Rams, monsters, heavy seas | Speed | Runs at | Cutter-sized cost | Founding |
|---|---|---|---|---|---|---|
| None | x1 | x1 | x1 | x1 | | |
| Bronze | x0.88 | x0.93 | x0.98 | x0.9 | 6 bronze, 2 tar | 5 |
| Iron | x0.76 | x0.86 | x0.95 | x0.8 | 10 iron, 2 tar, 2 hardwood | 10 |
| Steel | x0.64 | x0.8 | x0.96 | x0.7 | 6 steel, 2 iron, 2 tar | 18 |

- **Guns.** A better-cast gun takes a bigger charge: the ball leaves faster (a flatter arc, less
  time for wind drift and for the target to move), carries further for every kind of shot,
  strikes harder (`punch`, on ships and on monsters) and scatters less gun to gun. The ball
  carries its gun's tier (`Ball::guns`), so a slow ball at long range still hits softer than
  the same ball close in.
- **Plate** covers the topsides and the waterline. It cuts what round shot does to the hull, and
  some of what a ram, the kraken's arms, the serpent, the Megalodon's teeth, a storm or a rogue
  wave does (`upgrades::plate_factor`, applied in `World::apply_damage`). The deck and the rig
  aren't plated: grape and chain do what they always did. Plate costs more on a bigger hull
  (as refits do) and slows her a little.
- **The metals.** Copper veins, tin seams and iron veins lie in the islands' rock
  ([`mining::ORES`](../game/src/mining.rs)); an iron pick opens copper and tin. At a Forge
  ore smelts to copper, tin and iron, copper and tin make bronze, and iron and charcoal make
  steel (see [CRAFTING.md](CRAFTING.md)).
- Upgrades stay with the ship: laid up in the hangar, sailing as a consort, or taken as a prize.

### NPC ships

Each NPC yard fits its ships by its row in `upgrades::OUTFITS` (the share of each tier of guns
and plate), rolled by a hash of the ship so it shifts no one's dice: a free pirate is mostly
stock, a band's yard better, a merchant house light, the treasure fleet and the Crown's hunters
and the privateer companies best. How a captain fights with what she's got is her doctrine
(`ai::tactics`): `World::doctrine` fits her role's doctrine to her own guns and plate (longer
guns fight from further off; plate keeps her in the fight longer), and `Doctrine::against`
sizes her up against the ship she's fighting:

| Matchup | What she does |
|---|---|
| Her guns outreach the target's | Stands off between their reach and hers, loading round shot if chain or grape won't carry that far |
| The target's guns outreach hers | Closes fast and fights close, inside the long guns' best range |
| The target is plated | Strips the rig with chain for longer, and boards on shorter odds |

A pirate band also weighs a ship's guns and plate when it sizes up a fight. With stock guns and
bare planking on both sides, every captain fights exactly as before (`examples/aiprint.rs`
prints the same fingerprint).

## Staying OSRS while going 3D

OSRS is itself a 3D game: tile grid, 0.6 s ticks, server authority, and 3D models with a rotatable
camera. This change keeps every one of those rules and makes the *world* 3D underneath the 2.5D view:

- **Still on ticks.** Inputs are consumed once per tick, all damage applies on tick boundaries, and
  firing reads the sea at the tick. Sub-steps are an integration detail inside a tick, like OSRS
  projectiles having travel time: they never make anything depend on frame rate.
- **Still on the tile grid with 8 facings.** Ships move and turn exactly as before. Heave, roll and
  pitch are *derived* from the sea at the ship's position. They feed gunnery and the visuals but
  never push a hull off its tiles, so there is no rigid-body physics to desync or exploit.
  Leeway moves a hull one whole tile at a time.
- **Still server-authoritative and deterministic.** The sea and balls use only the seeded RNG and
  tick-indexed time. For netcode, the server can send each volley as (tick, muzzle, velocity) and
  clients replay the identical flight for visuals, while hits come from the server.
- **3D all the way up.** Every ball, hull volume and wave height is a real 3D quantity (`Vec3`
  in the engine), and the renderer is now 3D too: a perspective camera, a depth buffer in the
  software rasterizer, and models built from clipped, lit triangles (`render/r3.rs`). The default
  view stands on your own deck at the helm (Atlas / Sea of Thieves style); the ship's heave, roll
  and pitch, the very motion gunnery uses, carry the camera with her. None of this touches the
  simulation: the tick, the tiles and the 8 facings are unchanged.

## Tuning knobs

| Where | What |
|---|---|
| `sea.rs` `swell_eq` / `chop_eq` | Wave height per Beaufort force |
| `sea.rs` `Sea::tick` | How fast force drifts, swell builds and decays |
| `sea.rs` `local_scales` | Shelter, storm, wind-against-tide and gust multipliers |
| `sea.rs` `SeaFrame::motion` | Roll liveliness, heel from wind |
| `world.rs` `sea_speed_factor`, `leeway`, `weather_on_rigs` | Travel effects |
| `gunnery.rs` `GRAVITY`, `Ammo::muzzle_speed` / `windage` | Trajectories |
| `gunnery.rs` `volumes`, `damage`, `compensation` | What can be hit, how hard, how much skill helps |
| `combat.rs` `Laying` in `fire` | Per-volley and per-gun error sizes |

## Open questions for the GDD

- The GDD says ships work "without physics". Hulls still do; shot now has ballistics. Worth saying so
  in the Art & technical direction section.
- **Friendly fire.** Balls physically stop on any hull, but only harm hostile ones. Should fleet
  fire discipline matter in PvP (allies take damage)?
- **How much should skill cancel the sea?** At Gunnery 80 the roll barely matters. Capping roll
  compensation lower keeps timing relevant for veterans.
- **Gunsmoke.** Smoke drifting downwind and blinding the leeward ship would complete the
  wind-gauge picture.
- **Forecasting.** A Navigation perk that shows the wind's next shift or an incoming gust would
  make the sea readable further ahead.
