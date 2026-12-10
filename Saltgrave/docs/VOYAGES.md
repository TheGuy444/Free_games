# Charting a course, the deck, the anchor and the swim

You don't have to stand at the wheel the whole way. Chart a course and the mate sails her for
you, so you can walk the deck. Drop anchor anywhere and go over the side for a swim.

## Chart a course

Press **N** at the helm, or walk to the **chart table** beside the wheel and press **E**. The
chart opens with a cursor on it:

| Key | |
|---|---|
| arrows / WASD (Shift faster) | move the cursor |
| Q / E | step through the Crown ports, your coves and the islands in your log, nearest first |
| mouse | the cursor follows the pointer over the chart |
| Enter, or left click | set the course to the place under the cursor (or the open water nearest it) |
| X | clear the course |
| N / Esc | close the chart |

You can also click the sea on the chart of the known seas (**M**) while you're aboard at sea:
it opens the plotting chart at that spot and sets the course there.

The cursor's coordinates show in the corner. Islands go into your log when you sail within
sight of them (see [BOUNTIES.md](BOUNTIES.md)); until then they're unexplored haze on the chart.

The mate takes the wheel. They plan a route round the land (the same A* the NPC captains use),
tack upwind, keep clear of the shoals, and make sail if she was furled. When she arrives
(within 30 m of the spot) the mate **furls the sails and lets go the anchor**. For an island
the mate heads for open water off the shore nearest you, close enough to row ashore with
**L**.

Steer yourself at the helm (**A/D**) and you take the wheel back, which ends the course.
Changing sail (**W/S**) doesn't: the mate keeps the canvas you set. A mutiny or a boarding
action calls everyone to stations and puts you back at the wheel.

![the chart, plotting a course](screenshots/voyage_chart_a_course.png)

## Leave the wheel and walk the deck

Press **Y** at the helm. With a course set the mate sails it; with none, the mate holds her
on the heading she had, under the sail you left set. A sailor in a plain coat stands at the
wheel while you're away from it.

On deck you walk the ship's own grid of person tiles, so you ride every swell and turn with
her. **WASD** walks (relative to the camera), **Shift** runs, and the arrows look about. **E**
does what's in reach:

| Where | E |
|---|---|
| the wheel | take the wheel (so does **Y**) |
| the chart table | chart a course |
| the capstan at the bow | let go / weigh the anchor |
| a rail | go over the side (anchor down only) |

**N** (chart) and **K** (anchor) work anywhere on deck too.

![walking the deck while the mate sails](screenshots/voyage_walking_the_deck.png)

## The anchor

**K** at the helm or on deck, or **E** at the capstan. With the anchor down she stops dead and
rides to it: no leeway, no current. You'll see the cable run out through the hawse at the bow.
Making sail, or charting a course, weighs it again. It's the same anchor you let go over a
fishing shoal with **G**: anchored to fish, you can go over the side too, and **K** brings the
lines in and weighs it.

## Over the side

With the anchor down, walk to a rail and press **E**. You go into the sea beside her and swim
as you do off a beach (see [DIVING.md](DIVING.md)): **Space** dives where the bottom is in
reach, and the reef life, breath and oysters work as they do inshore. You can't swim out of
the water onto dry land from here; row ashore with **L** for that.

To get back aboard, swim to her side and press **E** when **"Climb back aboard"** shows. You
come up by the gangway. You can't weigh anchor from the water.

Mind the sharks. A ship lying still draws them, and they circle her a little way off the hull.
One that scents you within about 40 m leaves the ring and makes a pass at you, knocking 24
breath out of you, then sheers off for half a minute before it comes round again. With sharks
round you, you can't catch your breath at the surface, so two strikes black you out (you lose
something from your pack, as under water). Get back aboard (`sealife.rs`: `SHARK_SCENT`,
`SHARK_STRIKE`, `SHARK_PASS_CD`).

![over the side at anchor](screenshots/voyage_over_the_side.png)

![back aboard](screenshots/voyage_back_aboard.png)

## How it fits together

- `voyage.rs`: where the captain is (`Station`: at the helm, on deck, overboard), the course
  and the anchor, and `voyage_tick` (run after the AI captains think, before ships move).
  Nothing here rolls dice.
- `deck.rs`: the deck grid, the spots on deck (wheel, chart table, capstan, rails) and the
  `DeckWalker` that rides the hull's frame.
- `walk.rs`: `Walker::overboard`, a swimmer in open water by your ship.
- `game/deck.rs`: the keys on deck, the chart cursor, and going over the side and back.
- `render/models/ship.rs`: the chart table, the capstan and its cable, and the mate at the wheel.
- Tests: `game/tests/voyage.rs`. Screenshots: `cargo run --release --example voyageshots`.
