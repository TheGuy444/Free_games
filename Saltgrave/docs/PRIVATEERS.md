# Crown stores and privateer companies

Every Crown hub keeps a store of real goods, and a company of privateers sailing under a Crown
letter of marque keeps it supplied. The code is in `game/src/privateers.rs`, the rules are checked
in `game/tests/privateers.rs`, and `cargo run --release --example privateerworld -- [minutes] [seed]`
runs the stores and companies on their own and prints what they did.

## The stores

Each hub's store holds stock of 15 goods, each with a usual level:

| Good | Usual level | Used a day |
|---|---|---|
| Pine timber | 120 | 15% |
| Hardwood | 60 | 10% |
| Hemp | 60 | 15% |
| Rope | 40 | 12% |
| Canvas | 30 | 12% |
| Pine tar | 20 | 10% |
| Iron | 50 | 10% |
| Cannon | 12 | 5% |
| Powder | 80 | 15% |
| Round shot | 60 | 12% |
| Salt | 30 | 12% |
| Rations | 60 | 18% |
| Rum | 40 | 15% |
| Fish | 50 | 20% |
| Grain | 40 | 15% |

Stock goes out three ways:

- **The hub uses it**: each good by its share above, every day (a game day is 24 minutes).
- **The general store** (dock tab 6) makes what it sells you out of the stock: salt and seed grain
  come straight out of it, a bow takes 2 pine, a sword 3 iron, and so on (`privateers::ware_draw`).
  If the stock has run out, the store says so and the ware shows **out of stock**. What you pay
  the store goes into its stock.
- **The privateer companies** buy their hull materials out of it (see below).

Stock comes in from Crown orders.

## Crown orders

When a good falls under 40% of its usual level, the Crown posts an order for enough to bring it
back up. The order pays **15% over the odds**, because the good is short: its fair worth at that
hub, in pearls and the rest in a common good (the hub's own, or pine).

Dock at the hub and open tab **8 Orders**:

| | |
|---|---|
| The top lines | the store's stock against its usual level: gold when it's down, red when it's under the order line |
| The orders | what's wanted, what it pays, and which company ship has been sent for it |
| Enter | fill the selected order as far as you can, from hub storage and then your moored hold. The pay goes into hub storage |

An order closes once it's filled, or once the stock is back to its usual level by other means.

## Privateer companies

Each hub has one company:

| Hub | Company |
|---|---|
| Aldmere | the Grey Pennant Company |
| Vell | the Merchant Adventurers of Vell |
| Castavara | the Sun Lions of Castavara |
| Cindermark | the Ember Fleet |

A company's ships are **laid up in the hub** until they have a job. Then they put to sea under
Crown privateer colours, and when the job's done they sail home and lay up again.

- **Supply runs.** When its hub posts an order and nobody's been sent, the company sends a ship:
  a lugger first, then whatever has the biggest hold. She sails to where the good is got: the
  nearest charted island with a deposit of it that no band holds (within 200 units), or else the
  nearest other Crown hub. She lies off its dock to load, as much as the order wants and her hold
  takes, and one run fetches every open order that's got at the same place. Home again,
  everything she brought goes into the store, the orders are met, and the company is paid. Her
  cargo is really in her hold: sink or take her and it's gone.
- **Building.** A company keeps a lugger, a sloop and a schooner. Lose one and it lays a keel at
  the hub, buys the materials (the hull's `build_cost`) out of the store a lot at a time, then the
  hull grows on the slip (a quarter day for a lugger, half a day for a sloop or schooner, a day
  for anything bigger) and is launched into the fleet. A company that's done well (credit over
  1,000) builds on: another lugger, then a brigantine, up to five ships. Its buying runs the store
  down, which posts more orders.
- **Credit.** There's no money, so the Crown keeps an account for each company: paid for what it
  brings in (over the odds against an order), charged for what it buys, and a retainer every day.
  A company can buy on credit up to a limit. It's never shown as a price.
- **They can be taken out.** Company ships are real ships. Bands at war with them sink or take
  them, and you can if you're at war with them.

## Wars

| Who | Declares on | When |
|---|---|---|
| A company | a band with a real ship (a medium or large hull) whose island is within 120 of its hub, or any band with a Crown bounty on it | a roll every quarter day: 30%, doubled for a bounty |
| A company | the band that sank or took one of its ships | at once |
| A band with a real ship | the company whose hub is within 120 of its island | a roll every quarter day: 10% |
| You | any company | at any hub, tab 8: select it and press **X** |

- War with a band takes in the band's allies (see [PIRATES.md](PIRATES.md#factions-and-pirate-wars)).
- Company ships and a band fight only while they're at war. Free pirates (outside a band) are
  always fair game.
- A company at war sends a warship (never a lugger) to hunt each band it's at war with, round the
  band's island, and keeps its best warship back from supply runs if it has another ship. At war
  with you, it sends a warship after you when you're at sea, a third of a day at a time.
- Warships go for any enemy in sight; a lugger on a run only answers fire.
- A war lapses two days after it was declared (a lost ship renews it), or when the band is
  finished. Your war with a company lasts until you buy peace: select it on tab 8 and press **X**
  again, for 20 powder, 10 rum and 10 iron from that hub's storage.
- While you're at war with a company you can fight and board its ships outside the safe waters.

Bounty privateers (hired at the outpost, [BOUNTIES.md](BOUNTIES.md)) are no part of the companies
and keep their old rules.

## For the hubs' look

The stock and the hulls on the companies' slips are plain data, for whatever draws the hubs:

- `World::store_stock(hub) -> Vec<(Item, have, usual level)>`
- `World::privateer_hulls(hub) -> Vec<(HullKind, progress 0..1)>`: the materials take a hull to
  0.5, the time on the slip the rest. It's gone once she's launched.

## Tuning

Everything is on `World::crown.cfg` (`privateers::SupplyConfig`). The stores and companies roll
their own dice (`crown.rng`), so they never shift any other system's rolls.

| Field | Default | What it does |
|---|---|---|
| `stock` | the table above | each good's usual level and the share of it the hub uses a day |
| `low` | 0.4 | an order is posted under this share of the usual level |
| `bump` | 0.15 | how far over the odds an order pays |
| `think_every` | 10 | ticks between rounds of using stock, posting orders and sending ships |
| `load_ticks` | 25 | ticks a supply ship lies off loading |
| `buy_every`, `buy_lot` | 20, 6 | ticks between lots of hull materials bought, and the most in a lot |
| `fleet` | Lugger, Sloop, Schooner | the ships a company keeps, in building order |
| `start_fleet` | Lugger, Sloop | what it has at the start |
| `expand`, `expand_credit`, `max_fleet` | Lugger, Brigantine; 1000; 5 | what a company in credit builds on to |
| `retainer`, `credit_floor` | 200, 400 | the Crown's daily retainer, and how far a company may buy on credit |
| `war_every` | a quarter day | ticks between war rolls |
| `declare_chance`, `raid_chance` | 0.3, 0.1 | a company's chance to declare on a band, and a band's on a company |
| `war_radius` | 120 | how near a hub a band's island must be for the two to fall out |
| `war_ticks` | 2 days | a war lapses this long after it was declared or renewed |
| `hunt_sight` | 16 | how far a company warship sees an enemy |
| `sortie_ticks` | a third of a day | how long a sortie against you lasts, and the wait before the next |
| `peace_tribute` | 20 powder, 10 rum, 10 iron | what peace with a company costs you |
| `source_range` | 200 | how far a supply ship goes for a good got on an island |

### What it does

Four-hour `privateerworld` runs (seeds 7 and 3): 160 to 185 orders posted, 180 to 200 supply runs
bringing in 5,000 to 6,000 goods, 19 to 30 ships launched and 10 to 26 lost, 3 to 12 wars declared
by companies and 0 to 6 by bands. Each store's goods sat under the order line 8 to 15% of the time.

## How it fits together

- `privateers.rs`: the stores, orders, companies, their ships' AI (`think_privateer`,
  `Role::Privateer`), building and wars. `crown_supply_tick` runs last in `World::step`.
- `world/mod.rs`: `hostile` (company ships fight only who they're at war with). `Ship::company`
  is the company a ship sails for.
- `gear.rs`: the general store draws on the stock (`buy_ware`).
- `game/dock.rs`, `game/dock_panels.rs`: tab 8, and "out of stock" on the general store.
- `save/`: `World::crown` is a `patch` field, so an older save keeps the fresh stores and
  companies the seed makes.
