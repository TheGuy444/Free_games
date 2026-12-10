# war-rts — rules for working in this repo

Turn-based, world-scale war game. The game starts already at war. Rust, **std only**.

## Hard rules

- **Zero external crates.** `scripts/check-no-deps.sh` enforces it in CI. Write it yourself.
- **Deterministic simulation.** Same seed + same orders = same war, on any machine and any thread count.
  - No floating point in `war-core` simulation code. Use integers, percent (`_pct`) or permille (`_permille`).
  - No `HashMap`/`HashSet` iteration in simulation code (random order). Use `Vec` or `BTreeMap`.
  - Every random roll comes from `Rng::derive(&[war_seed, turn, place, ...])`, never from time.
  - Parallel work must write results by index, never in completion order (see `battle::resolve_all`).
  - `turn::tests::same_war_on_any_thread_count` must keep passing.
- **Never one record per soldier outside a battle.** Troops are counts per type (`Troops`) inside
  armies. Battles turn counts into individual soldiers temporarily, then fold back. Casualties are
  totals in `Ledger`.
- The browser client (`crates/war-server/web/index.html`) is plain HTML/JS with no libraries and no
  web fonts, served by `war-server`. Keep it that way.

## Model

Country → Region → Sub-region (USA → California → Los Angeles).
Sub-regions hold everything worth fighting for: population, industry, resources, arsenals, forts.
Battles happen in sub-regions. A region changes hands only when one alliance holds all its sub-regions.
See `DESIGN.md`.

## Before pushing

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --release
cargo build --release && ./target/release/war bench   # scale gate
```

`cargo test`/`clippy` do not rebuild the `war` binary; run `cargo build --release` before using it.
