# Adding features

Where things go, so a new feature touches as few files as possible. The simulation (`world`)
and the client (`game`, `render`) are kept apart: the world never draws or reads keys, and the
client only changes the world through `World::intent` and the public `World` methods.

## Layout

| Path | What lives there |
|---|---|
| `game/src/world/mod.rs` | The `World` struct, its shared types (`Captain`, `Intent`, `PlayerState`, ...), shared queries, and **`World::step`**, the one place that sets the order systems run in |
| `game/src/world/*.rs` | Core sea rules: `movement`, `battle`, `boarding`, `salvage`, `courier`, `docking`, `building` |
| `game/src/<feature>.rs` | Each feature system: `blood`, `crew`, `pirates`, `prizes`, `factions`, `bounty`, `privateers`, `engage` (who gets drawn into monster fights), `respawn`, `fishing`, `gear`, `holdings`, `freak`, `sealife`, `weather`, `larder`, `mining`, `tools`, `upgrades` (guns and plate), ... |
| `game/src/ai/` | NPC captains: `roles` (the `ROLES` table and the free sailors' brains), `tactics` (the shared blocks brains are built from), `nav` (steering, routes, A*), `population` (who turns up, who leaves) |
| `game/src/monsters/` | One module per monster (`kraken`, `serpent`, `cyclops`, `ghost_ship`, `megalodon`) plus `MonsterCfg` |
| `game/src/events.rs` | `Event` and `MsgKind`: everything the world tells the client in a tick |
| `game/src/items.rs` | The item registry (`ITEMS`) and `Inv` |
| `game/src/save/` | Saving and loading: the format (`mod.rs`), which `World` fields are saved (`world.rs`), and how each type is written (`types.rs`). See [SAVES.md](SAVES.md) |
| `game/src/game/` | The client: `mod.rs` (Game, the frame loop and its phases, settings), `camera` (free look, the spyglass's keys, zoom), `sailing`, `deck`, `on_foot`, `dock` (input), `dock_panels`, `screens`, `inventory`, `craft_menu` and `spyglass` (drawing), `saving` (save, load, the title screen), `debug` (the debug panel: Settings > Debug > Debug menu) |
| `game/src/render/` | The 3D renderer, HUD helpers, and models (`render/models`, `render/monsters`) |
| `game/tests/` | Rule tests, one file per feature, run against the simulation without a window |
| `game/examples/` | Headless screenshot scripts (`*shots.rs`) and tuning tools |

## Add an item

1. Add a variant to `enum Item` in `items.rs`.
2. Add one `ItemDef` row to `ITEMS` where it belongs in display order (name, short label,
   grade, colour, weight, spoilage, NPC value, whether NPC traders barter it, the `bay` it's
   stacked in at a cove's yard, and the skill a work party trains `gathered_by` taking it off
   an island).
3. Bump `ITEM_COUNT`.

`ALL_ITEMS`, `BARTER_ITEMS` and every `Item` lookup come from the table. The compiler rejects
an item listed twice. If the crew should eat it, add it to `crew::FOODS` (that list is in
eating order).

## Add an ore vein or a pick

- A vein: an `Ore` variant and one `OreDef` row in `mining::ORES` (in enum order): what it
  gives, its biomes, ground and island tiers, its share of the rocks there, the pick tier it
  takes, and its colour. Add it to `LAY_ORDER` (rarest first). Veins are laid by hash, not
  dice, so a new row never moves anything else in the world.
- A pick: a `forage::Thing` and a row in `mining::PICKS` (best first), plus its recipe and its
  uses in `tools::TOOLS`. An axe is the same with a row in `tools::AXES`.

## Add something you carry (a tool, a weapon, a food, a skin)

One `ThingDef` row in `forage::THINGS` (in `Thing` order: a test checks): its name, weight,
colour, and the optional columns, built with small helpers:

- `food(.., spoil, per_ration)`: it goes off in the pack and the crew eat it (also add it to the
  **end** of `forage::FOODS`, which is saved by position; a test checks the two agree).
- `kit(.., class, dmg, chance)`: a weapon. Its `gear::KitClass` (blade, spear, bolas, bow) says
  how far it reaches, what you hear, and what the messages say; the best of each class in your
  pack (most damage, then surest) is the one you use, and you reach for the classes in the
  declared `KitClass::HUNT_ORDER` (closest first). A new sword needs nothing else.
- `grows(.., zones)`: wild forage, and the ground it turns up on.

Then its name in `save/types.rs` (`persist_enum!(forage::Thing ..)`), its pack icon in
`game/screens.rs` (`draw_thing`), and a line in `ALL_THINGS` in `tests/registries.rs` (a `match`
there won't compile until you do). If it wears, a row in `tools::TOOLS` too.

## Add a tool that wears

One row in `tools::TOOLS`: the thing and how many uses it has. The pack draws its use bar, and
`World::wear_tool(thing)` takes a use (call it wherever the tool is swung or shot); at zero it
shatters, says so, and the next one of its kind comes out fresh.

## Add a recipe

Everything the captain makes on foot, by hand or at a station, is one row in
`crafting::CRAFTS` (`crafting.rs`): its name, the station it's made at (`Station::Hand`,
`Smith`, `Tannery`, `Forge`), what it makes (`Make`: a thing, a bag, arrows, armor, a station
or a farm plot), its cost in pack things (`Thing::Goods(item)` for ship's goods, which also
come out of hub storage and the moored hold at a hub), the captain's level and the level in
the station's skill it takes, its ticks and its experience. The craft menu, the unlock
messages on level-up, paying, and where the result goes all follow from the row.

- A new station: a `Station` variant, a row in `crafting::STATIONS` (its name and skill), a
  `Make::Station` recipe to build it, and its look in `render/models/props.rs`
  (`draw_station`). Add it to `Workshops::new` if every Crown hub should have one.
- A new suit of armor: an `Armor` variant and a row in `crafting::ARMORS`.
- A new skill for a station: a `Skill` variant in `skills.rs` (and bump `SKILL_COUNT`).

Other recipe tables pay from somewhere else:

- Hub workbench (ship's stores and food, in bulk from hub storage): `world::RECIPES` in
  `world/building.rs`
- Hulls: `world::build_cost` and `world::yard_hulls`

After changing `CRAFTS`, `world::RECIPES` or `gear::WARES`, regenerate the item table in the
README: `cargo run --release --example itemtable -- --write README.md`.

## Add a sound

Sounds are made in code, never loaded. They live in `game/src/audio/`:

| File | What's there |
|---|---|
| `mod.rs` | the `SoundDirector`, the beds, world `Event`s, weather, the big monster moments, and the core recipes |
| `cues.rs` | `Cue`: what the client asks for when the captain does something (footsteps, tools, weapons, the menus) |
| `scene.rs` | everything heard by watching the world change (your ship, the water, beasts, sea life, harbours, islands, monster moments) and the music's mood |
| `creatures.rs` | every beast's voice in every `Mood`, bites, whales, dolphins, gulls, birds and insects by country |
| `music.rs` | the title tune and the `Composer` that makes up phrases in each `music::Mood` |

1. Write a recipe function: a `Sound` of a few `Layer`s (a waveform or noise, a pitch glide,
   an attack/hold/release envelope, a low-pass, vibrato, a delay). Loud and close is a gain
   of about 1.
2. Pick its `Bus` (effects, ambience, music or the interface: each has its own volume) and
   play it with `SoundDirector::play_on(bus, sound, Some(pos), near)` (`play` is the effects
   bus; `None` is a sound in your ears).
   - Something the captain does that the client sees first (a key, a tool swung): add a `Cue`
     (its recipe in `Cue::sound`, its bus in `Cue::bus`, a line in `Cue::all`) and call
     `self.sfx(Cue::..)` where it happens in `game/`.
   - Something the world already pushes an `Event` for: `SoundDirector::event`.
   - Something you can hear by watching the world change: `scene.rs` (remember what you need
     in `Ears`; the first frame only notes things, so loading a game isn't greeted by a burst).
     Prefer this to pushing a new `Event` from the simulation.
   - Anything timed (now and then, every few seconds) keeps time by `SoundDirector::clock`, and
     stays silent until it has started, so tests and headless runs aren't disturbed.
3. Add it to `examples/soundboard.rs` and listen to the WAV. `tests/audio.rs` renders every
   cue, beast, tune and recipe the soundboard lists and checks it's bounded and ends.

A new looping ambience is another `BED_*` slot (up to `sg_engine::audio::BEDS`; all six are in
use: wind, surf, rain, roar, the harbour's bustle and your wake), its level set every frame in
`SoundDirector::frame`.

## Add a world system (a new thing that happens every tick)

Follow the pattern every feature file uses (`holdings.rs` and `freak.rs` are good models):

1. Make `game/src/<feature>.rs` with the system's state struct(s) and an `impl World` block
   holding its `pub(crate) fn <feature>_tick(&mut self)` and any public actions.
2. Add `pub mod <feature>;` to `lib.rs`.
3. Add the state as one field on `World` (in `world/mod.rs`) and set it up in `World::new`.
   Then save it: add the field to the list in `save/world.rs`, and one `persist_struct!` line
   for each new struct in `save/types.rs` (see [SAVES.md](SAVES.md)). Both won't compile until
   you do.
4. Call `<feature>_tick()` from `World::step`, in the phase where it belongs. **Order
   matters:** systems share `world.rng`, so a call added in the middle shifts every roll
   after it. Add new calls at the end of a phase, and if your system rolls dice a lot, give
   it its own `Rng` (as `wild_rng`, `land.rng`, `reef` and `freak` do) so it never shifts
   anything else.
5. Tell the player things through `self.msg(...)` or by pushing an `Event` (add a variant
   in `events.rs` if none fits). The client shows them. Don't reach into the client.
6. Add `game/tests/<feature>.rs` with the rules, written against `World`.

## Add a creature or monster

- A land beast (hunted ashore): a `wildlife::Beast` variant and one `BeastDef` row in
  `wildlife::BEASTS` (in enum order): its toughness, speed, the ground it keeps to, its
  `temper` (timid, wary or fierce), how hard it `bite`s, its `sight` if it's fierce, whether it
  runs in a `pack`, the ground it holds (`guard`: its territory, how close you can come
  before it stands and threatens you, how close before it charges, and the threat it makes;
  `None` for prey that only runs), what a kill drops, where it lives (big game `roams` its biomes, laid on
  its own dice; a common beast is in the `herd` of its countries, with its share), what it
  does to you (`verb`: "The bear *mauls* you!") and how that sounds (`blow`: jaws, hooves or
  pincers). The animal AI (`Land::roam`), island generation, the messages and the bite sound
  read all of that. Then its look in `draw_animal` (`render/models/people.rs`) and its voice in
  `audio/creatures.rs` (`voice`): both `match` every beast, so the compiler sends you there. A
  new skin is a row in `forage::THINGS` (above).
  Everything ashore rolls the shore's own dice (`Land::rng`), never `World::rng` or
  `wild_rng`: `tests/shore_dice.rs` holds it to that.

- Sea life (whales, dolphins, sharks): add a `sealife::Kind` variant, its spawn and behaviour
  in `sealife.rs`, and its model in `render/models/sealife.rs`.
- Reef life under water (fish, crabs, eels, sharks...): add a `reef::Fauna` variant and one
  `FaunaDef` row to `reef::FAUNA` (name, toughness, depths, loot, harm, how it's taken), a
  branch in `reef_move` if it behaves differently, and its model in `render/underwater.rs`.
- A monster: everything outside its own module comes from its row in `monsters::MONSTERS`
  (`game/src/monsters/mod.rs`). Adding one is:
  1. Its behaviour: a module under `monsters/` with its state on `World` (an `Option<_>`, or a
     struct like `Megalodons` that also holds its dice), its `_tick`, `force_*`/`banish_*`, and
     its `_fight` if AI captains answer it. `kraken.rs` and `serpent.rs` show the full pattern,
     including being fought and dropping salvage; a monster ashore that you fight on foot
     follows `cyclops.rs` (your health while it's on you, a banner in `game/screens.rs`, and an
     `[E]` action in `game/on_foot.rs`).
  2. **Its own dice.** It never rolls `World::rng` (the AI, combat, pirates and markets) or
     `World::wild_rng`. Give it an `Rng` seeded `seed ^ DICE` with a salt no one else uses.
     `tests/monster_dice.rs` runs every monster in the table through waking, hunting, dying and
     leaving and fails if it touches either.
  3. One `MonsterKind` variant and one `MonsterDef` row: its names and chart colour, its
     settings key and menu text, its dice salt, its tick slot, its `AiAnswer` (with a
     `priority` that says where it ranks against the other monsters when more than one has a
     claim on a ship, and `why`), and the small closures the HUD, the music, the spyglass, the
     chart and the debug panel call. The settings file, the World tab, the debug panel, the
     crew going to the guns, the danger music and the AI all loop over the table.
  4. Who it comes for and who fights it: one row per `engage::Crew` in `engage::ENGAGEMENTS`
     (prey, rally and aggro radius, who she'll save, how far off she keeps clear) if captains
     answer it. Its `_fight` asks `World::monster_stake` whether a ship is in it, and its
     wake picks prey with `World::monster_prey`; `tests/engage.rs` fails until the rows exist.
  5. Its two knobs: fields on `MonsterCfg` and their arm in `MonsterCfg::knobs_mut`.
  6. Saving: its field in `save/world.rs`, its structs and phases in `save/types.rs` (the
     compiler stops you until it's listed).
  7. Its look under `render/monsters/` and its draw call in `render/mod.rs`, its sounds in
     `audio/`, and a `DamageSource` if it hurts hulls its own way.

## Add an AI captain, or change how they fight

The AI is built from parts (`game/src/ai/`), so a new kind of captain or a new way of fighting
is a row and a small function, not another branch in a chain. `World::ai_think` runs every
ship the same way, in a fixed order: her role's brain, then any monster's claim on her
(`monsters::MONSTERS`'s `AiAnswer`, highest `priority` wins the helm), then getting unstuck,
then the plan goes into her hands (sail, shot, helm, guns, boarding).

- **A new role:** a `Role` variant (and its name in `save/types.rs`'s `persist_enum!`), and one
  `RoleDef` row in `ai::ROLES` (in enum order: `tests/ai_roles.rs` checks): her name, her
  brain (`think`), her `doctrine` if she fights ships by `engage`, and whether she `drifts_off`
  when idle and far from you. Write the brain next to the feature that owns her (a band's rovers
  are in `pirates.rs`, company ships in `privateers.rs`) out of the blocks in `ai::tactics`:
  - `keep_target(si, ai, Leash, in_bounds)`: when she gives up on a target. A `Leash` is how
    far she'll chase, how long she'll look for a ship she's lost, whether the target must still
    fight back, and whether she forgets her route when she lets go.
  - `pick_target(si, shot_bonus, wants)`: the nearest hostile ship that can fight back and that
    `wants` (given the ship, how far, and whether it shot at her lately), with whoever shot her
    counting `shot_bonus` nearer.
  - `engage(si, target, doctrine)`: fight a ship. `World::doctrine(si, role)` gives hers.
  - `station_off(leader, slot)` and `hold_station(si, station, leader)`: keep station on a
    leader; `sweep_island(si, ai, band, island, roll)`: search a band's island for its ships.
  - `follow_path`, `arrived`, `random_deep_goal` (`ai/nav.rs`) to get about; `Plan::under` and
    `Plan::steer` to say what she does.
- **A new way of fighting a ship:** a `tactics::Doctrine` (when she runs, whether and when she
  boards, when she strips a rig with chain, how close she lies broadside on). `Doctrine::LINE`
  is the pirates' and your consorts'; `Doctrine::SINK` (no boarding) is the Crown's. Give a role
  one in its row.
- **Something about her ship that changes how she fights** (an upgrade, a refit): change the
  doctrine in `World::doctrine` (`ai/tactics.rs`), the one place a ship's own fit is read
  (today it calls `Doctrine::fitted` with her guns' reach and her plate's nerve). How she
  sizes up the ship she's fighting (who outreaches whom, whether the target is plated) is
  `Doctrine::against`.
- **How level her gun captains wait for the roll:** her faction's `lay_tolerance` in
  `ship::FACTIONS`.
- **Who gets drawn into a monster fight, and who keeps clear:** one row per crew and monster in
  `engage::ENGAGEMENTS` (prey, rally and aggro ranges, who she'll help, how far she shies off).
  How she fights once she's in is the monster's `_fight`, and which monster takes her helm is
  its `AiAnswer::priority` in `monsters::MONSTERS` (above).

Brains share `World::rng`: a brain that rolls must roll in the same order each think, and a new
roll changes how a fixed seed plays out from there. `examples/aiprint.rs` prints a fingerprint of
how the AI plays out on a few seeds; when moving AI code about without meaning to change it, run
it before and after (`cargo run --release --example aiprint`) and the lines must match.

## Add a hull

One `HullSpec` row in `ship::HULLS` (in `HullKind` order: a test checks): her sailing numbers
and body, her `masts`, whether she's `rowed` (the longboat) or a `warship` (a privateer
company sends her to war; a trader stays on the runs), her build `cost`, her time on a
company's slip, and her `spawn` shares (how often free pirates and merchants put to sea in her;
each column adds to 100). Then her `HullKind` variant, her name in `save/types.rs`, her model
in `render/models/mod.rs` (`model`, a `match` with no catch-all), and the yards that build her
in `world::yard_hulls`.

## Add a ship upgrade tier

Guns and hull plate are one row per tier: `upgrades::GUNS` (reach, muzzle speed, punch, reload,
scatter, materials per gun, Founding) and `upgrades::PLATES` (what shot and crushing blows it
lets through, speed, how long she stays in a fight, materials for a cutter-sized hull,
Founding). A ship's tier is saved by its place in the table, so add new tiers at the **end**.
Give it a column in every `upgrades::OUTFITS` row (how often each NPC yard fits it; each list
adds to 100: a test checks). The shipwright panels, the firing, the damage, the AI and the
saves all read the tables. A new NPC yard is an `Outfitter` variant and an `OUTFITS` row, and
a call to `World::outfit(id, who)` where it launches its ships.

## Add a faction

One `FactionDef` row in `ship::FACTIONS` (in `Faction` order): label, colour, the gunnery
behind her guns, how long her gun captains wait for the roll (`lay_tolerance`), and who she `fights` on sight (it goes both ways: list her in theirs too; a
test checks). `World::hostile` decides in a declared order: a privateer company's wars first,
then the pirate bands' feuds, then the factions' `fights`. Then her name in `save/types.rs` and
her HUD colour in `render/hud.rs`.

## Add a country (biome)

One `BiomeDef` row in `landscape::BIOMES` (in `Biome` order; its index is the byte the ground
palette stores): its name, climate for crops, how wet or dry it leans, the landforms its islands
are raised as, how tall its hills stand, its share of pines, how each crop does there, and
whether apples, coconuts and limes grow. Then the procedural parts, each a `match` over every
biome so the compiler sends you there: `landscape::zone` (its zones), the trees in
`terrain.rs`, `landscape::Zone::tint`, and `audio::creatures::land_chorus`. The beasts, ore
veins and archipelagos that belong there list it in their own rows (`wildlife::BEASTS`'s `herd`
and `roams`, `mining::ORES`, `atlas::ARCHETYPES`); `tests/registries.rs` checks every country
has a herd.

## Add a shoal, a bag, a kind of shot or a crop

Each is one row: `fishing::SHOALS` (level, catch, bite, stock, and its `odds` of coming up in
each water: take its share from the others, each column adds to 100), `gear::BAGS` (slots,
carry, the bag it's made from; its recipe in `crafting::CRAFTS`), `ship::AMMO` (its good,
range, speed, windage, pellets; what it does on a hit is in `combat`/`damage`), and
`holdings::CROPS` (its good and yield; how it does in each country is a column of
`landscape::BIOMES`'s `crops`).

## Dice

Every system that rolls a lot has its own dice, so adding to it never shifts anyone else's
luck: `World::rng` (the AI, combat, pirates, markets, crew, prizes), `wild_rng` (sea life),
`weather_rng` (wind, swell, storms), `raid_rng` (raids on your coves), `land.rng` (the shore:
beasts, hunting, felling, mining), and each monster's, the reef's, the fishery's, factions',
the outpost's, the Crown's and death's own. A new set of dice is a field seeded `seed ^ SALT`
with a salt no one else uses (`tests/registries.rs` checks the main ones), listed in `save/` so
a loaded game plays on the same.

## Add a UI panel or keys

`Game::frame` (`game/mod.rs`) runs the client's phases in a fixed order: `overlay_input` (the
open overlay, or the keys that open one), `camera_input` (`game/camera.rs`: free look, the
spyglass, deck camera and zoom), `play_input` (the keys for where the captain is), `run_ticks`
(the world's ticks and the walkers kept in step), then `draw_frame`. A key one phase uses must
not reach a later one, which is why `camera_input` reports `glass_key` to `play_input`.

- Keys at sea go in `game/sailing.rs` (`sailing_input`), keys ashore in `game/on_foot.rs`
  (`walk_input`), and dock menu keys in `game/dock.rs`. Turn keys into `World::intent` fields
  or calls on `World`, not direct state edits.
- Drawing goes in `game/screens.rs` (full-screen/overlay panels) or `game/dock_panels.rs`
  (dock tabs), using the helpers in `render/hud.rs` (`panel`, `bar`, colours).
- A menu window starts with `hud::window(cv, x, y, w, h, title, close_key)`: the framed panel,
  the gold title, the close key at the top right and a rule under them, the same in every menu.
  It also keeps text inside the frame (`Canvas::text_clip`): a line too long is cut short
  rather than spilling over the next panel, but still wrap or shorten it (`hud::wrap_px`,
  `hud::fit_px`). Call `hud::unclip` when the window is drawn.
- A full-screen menu should make `Game::menu_open` true: the HUD then veils itself behind it
  (`hud::backdrop`), steps the log, the orders bar and the key strip aside, and holds the log's
  fade so news that came in while the menu was open is still there when it closes.
- A new overlay: add an `Overlay` variant in `game/mod.rs` and a branch for it in
  `overlay_input` (input) and `draw_ui` (drawing).
- Camera keys (looking about, zoom, the glass) go in `game/camera.rs`.
- Action prompts along the bottom of the screen: `prompts()` in `game/sailing.rs` at the helm,
  `deck_prompts()` in `game/deck.rs`, `walk_prompts()` in `game/on_foot.rs`, and
  `glass_prompts()` in `game/spyglass.rs`.

## Add state that should be saved

Every field of `World`, and of every struct it saves, is listed in `game/src/save/` as saved or
not saved, and a new field won't compile until it's listed. A new field on a struct is one word
in its `persist_struct!` line in `save/types.rs`; old saves load with the field at zero, empty or
`None`. A new enum variant needs adding to its `persist_enum!` line. New goods, skills, beasts,
bags and crops need nothing: they're saved by name. The rules, and when to bump the save
format: [SAVES.md](SAVES.md).

## Add a setting

A setting touches `settings.rs` (field, default, save line, parse) and `menu.rs` (a `Row` and
its toggle). If it changes the simulation, copy it onto the world in `Game::apply_settings`
(a monster's two settings come from its `MONSTERS` row: nothing to add here).
`freak_weather` is a complete example.

## Checks before a PR

```sh
cargo fmt --all
cargo build --release --all-targets
cargo test --release
```
