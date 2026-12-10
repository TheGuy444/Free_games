# Your holdings: fields, refits, raids and your fleet

Claim an island in the Deep (**P** with 15 Pine and 10 Hemp in the hold for an Islet) and it's
your cove: a warehouse, a shipyard, crop fields, a refit slip and whatever defences you put up.
All of it can be looted. Code: `game/src/holdings.rs`. Rules: `game/tests/holdings.rs`.
Captures: `cargo run --release --example holdingshots -- out`.

**You pay for everything; the pirates don't.** Pirate bands grow hulls on their beach over time
from nothing and run fleets of up to 5 ships (see [PIRATES.md](PIRATES.md)). You bring every
plank, bolt and seed yourself, you feed every hand, and your fleet tops out at **3 ships**: yours
and two consorts.

![fields on your isle](screenshots/cove_fields.png)

## The loop

- Your **fields** grow grain, hemp, cotton and cane. Grain feeds your hands and bakes into
  rations, hemp twists into rope, cotton weaves into sailcloth, cane distils into rum.
- Rope, sailcloth and the timber and iron you gather go into **refits** and **defences** at the cove
  (and into hulls at its shipyard).
- Food from the fields (plus fish, salted against spoiling) keeps your **shipmates** and your
  **consorts' crews** fed.
- **Pirate bands** patrolling nearby come to raid the cove. Your consorts guard it, your stockade
  and battery blunt the raid, and what they take sails off in the raider's hold for you to chase.

## Fields

Dock at your cove and open **3 Fields**.

| | |
|---|---|
| Fields | 2 on an Islet, 3 on an Isle, 4 on a Stronghold |
| Sow | **Enter** on a fallow field: 2 of the crop's own good from the warehouse or your hold as seed |
| Change crop | **←/→** on a fallow field |
| Grow | about 9 minutes for an average crop on average ground |
| Harvest | **Enter** on a ripe field: into the warehouse (+1 per 25 Farming levels) |
| Rot | leave it ripe as long again as it took to grow and half of it rots |
| Seed | you start with 4 grain when you plant the flag; seed grain is also sold at the Crown general store (4 for 2 Pine). Hemp, cotton and cane seed is the good itself |

How well a crop does depends on the island's **biome** (`Crop::suit`) and the **ground the fields
lie on** (`World::field_fertility`, from the landscape's `Terrain::fertility_at`). Growth time
divides by it, the harvest multiplies by it. The tab shows how each crop would do on this island.

| Crop | Temperate | Tropical | Boreal | Volcanic | Arid |
|---|---|---|---|---|---|
| Grain | **1.2** | 0.6 | 0.9 | 1.1 | 0.5 |
| Hemp | 1.1 | 0.8 | **1.0** | 1.0 | 0.6 |
| Cotton | 0.6 | 1.2 | 0.3 | 1.1 | **1.1** |
| Cane | 0.3 | **1.4** | 0.15 | 1.1 | 0.5 |

**Your hands farm** too: press **O** until they're *farming* and while you're docked at the cove
the crops grow half as fast again, and they bring in ripe fields and sow them again themselves.

![the Fields tab](screenshots/fields_tab.png)

## Refits

Docked at your cove, **4 Refits** has your own shipwrights work on the ship you sail. Two levels
each, and the second wants the metals off your Forge; the materials come out of the warehouse first, then your hold. Bigger hulls pay more (the
cost scales with hull strength: a cutter pays the base, a galleon nearly six times as much).

| Refit | Each level | Level 1 (cutter) | Level 2 (cutter) |
|---|---|---|---|
| Double planking | +20% hull | 6 Hardwood, 2 Tar, 1 Iron | 3 Ironwood, 3 Tar, 2 Steel |
| Enlarged hold | +25% haul | 8 Pine, 2 Hardwood, 2 Rope | 6 Hardwood, 2 Iron, 3 Rope |
| Racing rig | +6% speed | 4 Sailcloth, 4 Rope, 1 Tar | 2 Silk, 6 Rope, 2 Copper |
| Wide gunports | -10% reload | 3 Hardwood, 2 Iron | 4 Hardwood, 3 Bronze, 6 Powder |
| Copper sheathing | +4% speed, +10% hull | 6 Copper, 2 Tar | 4 Bronze, 4 Copper, 2 Tar |

Each refit is one row in `holdings::REFITS`: what a level adds to hull, haul, speed and reload,
and what each level costs. A new refit is a `Refit` variant and a row.

Below the refits, the same tab fits **guns and plate** in bronze, iron and steel (a Crown hub's
Shipwright tab does too). See
[Ship upgrades](SEA_AND_GUNNERY.md#ship-upgrades-bronze-iron-and-steel).

Refits stay with the ship: in your hangar, in your fleet, and if she's taken from you. New hulls
from the cove shipyard (**2 Shipyard**) still need every material in the warehouse, as before.

![the Refits tab](screenshots/refits_tab.png)

## Raids and defences

Every 6 minutes (`EstateConfig::raid_every`) there's a chance a pirate band whose flagship is
patrolling within 140 of one of your coves comes to raid it (not in the first 9 minutes after
you claim it). You get word when they set out; the **FLEET** panel shows raiders bound for or
ashore at your cove.

1. They sail in to your dock and land (about 30 seconds ashore).
2. If they finish, they row off with **half of everything in the warehouse** (best goods first,
   as much as their hold takes), your **ripe crops** (and trample half of what's growing), and any
   **ship of yours lying moored there** (a big band ship takes her into its fleet, a cutter strips and
   scuttles her).
3. The loot is in the raider's hold: run her down and board or sink her to get it back.

**Drive them off** while they're ashore: bring your ship or a consort within 7 of the dock, or
knock a fifth off their hull.

| Defence | Cost | Effect |
|---|---|---|
| Stockade 1 | 30 Pine, 6 Rope | they take 30% of the warehouse, and stay ashore half as long again |
| Stockade 2 | 20 Hardwood, 4 Iron | 17.5%, and stay ashore twice as long |
| Shore battery | 2 Cannon, 6 Iron, 20 Powder | fires on them while they're ashore: 6 hull a shot every 3 s, 1 powder from the warehouse a shot |

![the Defences tab](screenshots/defences_tab.png)
![raiders at your cove, your consorts going in](screenshots/raiders_ashore.png)

## Your fleet

| Key | |
|---|---|
| **J** | a ship of yours lying derelict alongside (a prize you've taken, your old hull at the cove) joins your fleet |
| **V** | consorts: follow you ↔ guard your nearest cove |
| **T** | alongside a consort: shift your flag to her (your old ship takes her place in the fleet) |

- **3 ships at most**: yours and 2 consorts. A third prize has to be plundered, scuttled or left.
- **Following**, they keep station off your quarter and join any fight with a ship that's
  shooting at the fleet, that one of you has hit, or that's raiding your cove. They board slowed
  enemies like any captain; prizes they take are yours.
- **Guarding**, they lie off the cove's dock and fight raiders and pirates that come near.
- **Upkeep**: every 2 minutes each consort's hands eat one unit of food (fish, rations, grain)
  per 8 crew from her own hold. With none, the hands go hungry (she sails and fights worse) and
  some desert each time; when the last go she lies derelict and leaves the fleet. Put food in
  their holds.
- In port (docked at a hub or your cove) hands sign on freely for consorts lying close by.
- They can't follow the courier: left more than 90 away, they wait where they are.

![sailing in company](screenshots/sailing_in_company.png)
