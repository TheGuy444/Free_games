# war-rts

A turn-based, world-scale war game in Rust — **no dependencies**.
The game starts already at war. Wars kill 30–50 million soldiers. Every soldier in a battle is simulated.

You run a country. Your country is made of **regions** (think US states), and each region is made of
**sub-regions** (its cities). Sub-regions are where the factories, oil, farms, arsenals and forts are, and
where the battles happen. Take every sub-region of a region and the region is yours. Lose your
production cities and your war machine stops.

Design: [DESIGN.md](DESIGN.md). Repo rules: [CLAUDE.md](CLAUDE.md).

![The front after half a year](docs/front.png)

## Play it

```sh
cargo run --release -p war-server -- --seed 7
# open http://localhost:7878
```

Pick your country, click one of your counters, then right-click where it should go. The route and the
number of turns to get there show as you hover; tanks alone get there much faster than an army
dragging anti-tank guns. Shift + right-click sends the army to a whole region, where it spreads out
according to that region's order. Drag to pan, scroll to zoom, Space ends the turn.

## Run it headless

```sh
cargo build --release
./target/release/war run --seed 7          # a whole war, AI vs AI, headless
./target/release/war run --seed 7 --map    # with an ASCII map of who holds what
./target/release/war map --seed 7 --png world.png   # the world as an image
./target/release/war bench                 # scale gate: 2,000 battles × 10–15k units
```

Sample (seed 7, 2-core cloud VM):

```
world seed 7: 25 countries, 916 regions, 7332 sub-regions, population 2278.07M
armies at start: alliance A 14.38M vs alliance B 15.24M
WAR OVER on turn 179: alliance B wins
dead: 30.47M  (battle 25.61M, encircled 408.0k, cut off 4.39M, starved 56.5k)
armies at the end: 15250 (2214 field armies on the move)
battles: 11391  avg size 9.9k  largest 18.0k  | recruited 41.34M | sub-regions taken 3169 | regions taken 64
time: 14.49s total, 6.61s battles, 1.15s AI, 81.0 ms/turn
```
