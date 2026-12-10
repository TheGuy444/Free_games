# Ship damage

Every kind of harm to a ship goes through one door, and leaves marks you can see where it
landed. The code is `game/src/damage.rs` (the rules and the scar record) and
`game/src/render/models/scars.rs` (how scars are drawn).

![a brigantine after a broadside](screenshots/broadside_holes_and_torn_sails.png)

## The API

```rust
use saltgrave::damage::{DamageSource, Hit};

// a rogue wave breaks over her: 18 hull, 6 sails, 1 man washed over the side
let hit = Hit::new(DamageSource::Wave).hull(18.0).sails(6.0).crew(1.0);
world.damage_ship(ship_index, hit);            // applies it, marks her, sinks her if spent
```

- `Hit::new(source)` then any of `.hull(hp)`, `.sails(hp)`, `.crew(n)`, `.at(local)`, `.by(ship_id)`.
- `.at(v3(x, y, z))` is where it struck in the ship's own frame: `x` toward the bow, `y` to
  starboard, `z` up from the waterline (world units). Without it, the scar goes somewhere that
  suits the source.
- `.by(id)` credits a ship (`last_hit_by`, and the hit counts as combat for the HUD and AI).
- `World::damage_ship(i, hit)` applies the hit, leaves scars, throws timber (`Event::Wreckage`)
  for anything that isn't shot, and starts her sinking if her hull is spent. Returns whether it was.
- `World::apply_damage(i, hit)` does the same without sinking her, for callers that sink with
  their own message (the monsters) or resolve a whole volley first (gunnery).
- `World::heal_scars(i)` after hit points come back (repairs do this already).

### Sources

| `DamageSource` | Used by | Marks it leaves |
|---|---|---|
| `Cannon(ammo, part)` | gunnery | round shot: a **hole** at the strike point (low ones at the waterline); shot on deck: **smashed rail**, sometimes a **fire** and a scorched deck; chain/round through the rig: **holes and rips in the canvas** |
| `Serpent` | `monsters/serpent.rs` | a big **breach** and smashed rail on the beam it struck from |
| `Kraken` | `monsters/kraken.rs` | **sucker marks** and **crushed planks**, a few at a time as it squeezes |
| `Collision { ram }` | `World::collide` | the rammer's **bow stove in**; the rammed ship's **side stove in** where the stem struck (and her rail, if it was hard) |
| `Storm` | `weather.rs` | sprung planks and torn canvas, a little at a time |
| `Wave` | for rogue waves | smashed rail and a breach |
| `Whirlpool` | for whirlpools | sprung planks |
| `Other` | anything else | sprung planks |

Steady small damage (the kraken's squeeze, a storm) accumulates: a scar appears each time about
3.5% of the hull (or 6% of the sails) has gone since the last one.

## Ramming

Ships no longer just stop dead when a bow meets another hull. When a ship's forward step is
blocked by another ship and they meet at speed, both are hurt:

- **Closing speed** is the rammer's speed plus whatever of the other's way carries her onto the
  bow (head-on is worst). Below `RAM_MIN_SPEED` (0.3 world units a tick, about half sail) it's
  just a bump.
- **Damage** grows with the square of the closing speed and with the weight (hull points) of the
  other ship: `3 + 12·v²·√(m_rammer/m_target)` to the ship struck, `0.45·12·v²·√(m_target/m_rammer)`
  to the rammer (a bow takes a knock better than a side). Each is capped at 40% of that hull.
  A galleon shrugs off a sloop; the sloop does not shrug off the galleon.
- After a collision neither ship can be hurt by another for `RAM_COOLDOWN` (6 ticks), so a hull
  pressed against another isn't ground down every tick.
- It only happens when **you** are one of the ships, or the two are **hostile** (pirates and
  you, rival pirate bands). Friendly AI traffic nudging itself in the lanes does no harm, nor does
  anything in harbor or under courier cover.
- Ramming a ship provokes her.

![ramming a lugger](screenshots/ramming.png)

## How it shows

Each `Ship` carries a `damage: Damage` with up to `MAX_SCARS` (28) scars. A scar records what it
is, where along the keel, which side, how high, and how big. The renderer draws:

- **Holes**: black, ragged, ringed with pale split planking and splinters standing out.
- **Breaches**: big jagged holes with broken strakes above and long splinters.
- **Stove planks**: a dark dent with split seams across it.
- **Smashed rail**: the bulwark broken down to stumps, the cap rail's broken ends sprung up.
- **Sucker marks**: a curve of round pale marks with dark centres, and a crushed welt.
- **Scorched deck**: blackened patches where a fire burned.
- **Torn sails**: holes through the canvas on the mast that was hit, long rips with a flap that
  flogs in the wind, and once she's under ~55% sails, strips of canvas hanging from every foot.

And from how badly her hull is hurt overall (`Ship::wounds()`):

- She **settles** (up to 30% of her freeboard) and **lists** (up to ~9°) toward the side she's
  holed lowest.
- Past ~60% hull lost, **smoke** comes up from below decks, dark when she's burning.
- **Fire** burns on deck for a few seconds after heavy shot, and for good once she's nearly gone:
  flames, glow and embers.

![burning and listing](screenshots/burning_and_listing.png)

The settle and list are visual only (gunnery still hits the hull at its true height), and scars
draw nothing from the world's RNG, so fights play out exactly as before.

## Repairs

Repairing puts timber back and takes scars off in proportion: fully repaired, she's clean. A
damaged ship brought out of storage gets scars to match her hit points.

## Screenshots

`cargo run --release --example damageshots -- out_dir` renders the pictures on this page.
