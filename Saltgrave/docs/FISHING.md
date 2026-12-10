# Fishing

The simulation is in `game/src/fishing.rs` and the look is in `game/src/render/fishing.rs`.
`World.fishery` holds the shoals that are up, the anchor, and the captain's rod.

![gulls over a shoal](screenshots/fishing_gulls.png)

## Shoals

While you're out sailing (not in a harbor, and not in a longboat), a **shoal** comes up every
30 to 70 seconds or so, 140 to 300 m away and usually somewhere ahead of you. It's always on
open water a ship can reach: clear of islands, currents and harbors. No more than three are
up at once.

You find them by the **gulls**: five to seven of them wheel round over the shoal, gliding
with a few wingbeats now and then, and one sometimes stoops to the water. Under them the
water is dark and churned with white flecks, and fish leap clear. Far off, the gulls are drawn
a few times life size so you can pick out the flock on the horizon. Shoals also show as a
small white gull on the minimap and a `v` on the chart (`M`).

A shoal lasts 4.5 to 8 minutes if nobody fishes it (the clock stops while you're anchored on
it). It also goes down if you sail more than ~900 m away. Once it's fished out or gone down,
the gulls spiral up and away.

| Shoal | Where | Fishing level | Fish per catch | Catches in a shoal |
|---|---|---|---|---|
| Mackerel | mostly Crown waters | 1 | 1 | 50–70 |
| Tuna | the Deep | 5 | 2 | 30–40 |
| Swordfish | far out in the Deep | 12 | 4 | 14–20 |

Catches go in the hold as **Fish** (the existing item), so they feed the crew in place of
rations and pack into rations at the workbench, just as before.

## Anchoring and the crew's lines

Sail onto a shoal (within ~30 m) and press **`G`**. The sail comes in, the **anchor goes over the
bow** with a splash, and the cable runs down into the sea. Up to four hands (one for each crew
member shown on deck) go to the rails, port and starboard, and put their **rods** out. Floats bob
on the swell. While she lies at anchor she doesn't make leeway.

Each tick, each line has a chance of taking a fish. The chance depends on the shoal and goes up
with your Fishing level. When a line takes one, the rod bends and a fish swings up out of the
water on it. Every catch gives Fishing XP. A shoal is far better than fishing open water over
the side (around three times as many fish for a Cutter's crew).

Setting sail (**`W`**) or **`G`** again weighs anchor ("Lines in — anchor's aweigh"). So does
anything else that ends work at sea: a full hold, docking, boarding.

![the captain fishing](screenshots/fishing_captain.png)

## The captain's rod

At anchor over a shoal, press **`R`**: the captain leaves the wheel, goes to the starboard
quarter rail, and casts. In the deck camera you look out over the side toward your float.

After a few seconds something takes it. The float goes under, the rod bends, and the log
shouts **"Bite! [R] strike!"**. Press **`R`** within about 1.5 s to land it. The captain's fish
is a good one, worth twice a crew catch (and a little more with skill), with double XP and a
weight in the log ("You land a 64 lb tuna!"). Then you bait up and cast again. If you're too
slow it throws the hook, and you cast again anyway.

`R` while you're waiting for a bite reels in, and the captain goes back to the wheel.

## Determinism

Shoals use their own random stream (seeded from the world seed). Where they come up never
changes anything else, so a given seed and command stream still plays out the same in combat,
weather and AI. `tests/fishing.rs` checks this along with the rules above.

## Debugging

`World::spawn_fishing_spot(pos, Shoal::Tuna)` brings one up anywhere.
`world.fishery.enabled = false` stops them coming up on their own.
`cargo run --release --example fishshots -- out_dir` takes the screenshots on this page.
