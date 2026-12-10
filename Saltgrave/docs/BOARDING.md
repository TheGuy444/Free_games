# Boarding

Taking ships is fought on deck. When you board a manned ship, or a ship boards yours, you fight
it with your cutlass, with the same swing and guard as a mutiny ([CREW.md](CREW.md#mutiny)). The
fight decides whether she's taken.

## Getting alongside

Nothing here changed: **B** grapples a ship alongside once she's slowed (sails shredded, hove
to, or barely making way), never in Crown waters, never from a longboat. An empty or derelict
ship is simply taken, with no fight.

## The fight

The wheel and the guns are out of your hands until it's settled.

| Key | |
|---|---|
| **Space** | swing your cutlass at the nearest man in reach |
| **Shift** (hold) | guard |
| **F** | loose an arrow at the nearest man (with a bow and arrows) |
| **R** | throw your spear at the nearest man in a throw (with a spear) |
| **B** | cut the grapples and break away |

- Their men come at you one behind the other, named on the **BOARDING** (or **REPEL BOARDERS**)
  panel. How many depends on their hands against yours: two against an even crew, one more for
  each time they outnumber you, from 1 to 6, and never more than they have aboard.
- Blades work as in a mutiny: a man on you **raises his blade** and it falls the next tick.
  Guard it and he's left **open** for a sure, harder swing. You have 12 health, each of them 7.
- Your hands fight beside you. Each man you cut down takes some of their crew with him, each cut
  you take costs some of yours, and all along the rail the two crews wear each other down. A crew
  that outnumbers yours well over two to one will **overwhelm** your hands before you can finish
  it, however well you fight; with good guarding you can take a ship with twice your hands.
- Cutlass level and armor make you hit more often and harder, and take less, as in a mutiny.

## The bow and the spear

What you carry ashore fights on deck too, in a boarding and in a mutiny alike
(`crew::deck_round`).

- **The bow** (F) reaches any man on deck, so you can thin them out while they're still coming
  on. An arrow takes 2 health (a bow's blow), stops a man where he stands and spoils a blade he
  had raised. It's harder to shoot a man who's already at your blade's length (−15%). Each shot
  spends an arrow and a use of the bow, and nocking the next takes two ticks.
- **The spear**, if you carry one, makes your **Space** a thrust at a man a pace or so beyond
  your cutlass's reach (`SPEAR_DECK_REACH`), so you get a blow in before his blade can reach you.
  Once he's on you, you fight with the cutlass. A thrust wears the spear.
- **Thrown** (R), the spear strikes a man up to 9 m off for 3.5, a blow and a half, and knocks
  him back. It stays in the planking till the fight's done: win, and you pick it up again
  (`recover_thrown`); lose, and it's gone.

| Arrows at the mutineers coming aft | A spear thrown |
|---|---|
| ![mutiny arrows](screenshots/mutiny_arrows.png) | ![mutiny spear](screenshots/mutiny_spear_thrown.png) |

## How it ends

| | You boarded her | She boarded you |
|---|---|---|
| **You cut them all down** (or their crew is spent) | She's yours, hold and all: take command, plunder or scuttle her. Their captain rows away | You throw her boarders back over the rail |
| **You're cut down** (or your crew is overwhelmed) | Your hands drag you back aboard and cut the grapples, losing a fifth of their number | She's taken: you escape in the longboat, and she's on your chart to take back ([DEATH.md](DEATH.md)) |

## Who fights on deck

Only boardings you're part of. Boardings between other ships (pirate bands taking prizes,
pirates against merchants) are still fought out by the numbers, as in
[PIRATES.md](PIRATES.md), so the balance of the world around you doesn't change.

## Saved

A fight on deck is saved with the boarding (`world::DeckFight` on `world::Boarding`): load a game
saved mid-fight and you're still fighting the same men, with the same wounds.

## Tuning

In `world/boarding.rs`: `deck_foes` (how many men), `DECK_FOES_MIN`/`DECK_FOES_MAX`,
`DECK_PRESS` (how hard the crews wear each other down while you fight), `DECK_FALL_SHARE`
(their hands who fall as you cut their men down), `DECK_HANDS_PER_CUT` and `DECK_ROUT_LOSS`.
The blades themselves are the mutiny's, in `crew.rs`, with the bow and spear's
(`SPEAR_DECK_REACH`, `SPEAR_DECK_THROW`, `SPEAR_THROW_BLOW`).
