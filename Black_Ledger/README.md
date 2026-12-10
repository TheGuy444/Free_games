# Black Ledger

A narrative political sim about running a covert intelligence service. President Victor Kane has purged the leadership of the National Intelligence Agency (NIA) of the fictional Commonwealth of Arden and installed you as Director. Serve the President, pursue your own agenda, and stay in the chair as Presidents and parties come and go.

Each month you read briefings, choose operations, decide whether to run them by the book or over the line, and send a special-ops team. Dirty choices work more often and come back to haunt you months later: leaks, reporters, hearings, revenge. Meanwhile you can quietly wear down the checks and balances that keep you in line.

All countries, characters and text are original.

## Run it

Needs Rust (stable). The project has zero dependencies.

```sh
cargo run --release
```

The game starts a small local server and opens `http://127.0.0.1:7787` in your browser. Pass another port as the first argument if 7787 is taken (`cargo run --release -- 8080`). Set `BLACK_LEDGER_NO_BROWSER=1` to skip opening the browser.

## How to play

- **Start**: pick a difficulty (how strong the Oversight Committee, Inspector General, Warrant Court and Press Shield Law are) and your private agenda (Patriot, Kingmaker or Reformer).
- **Briefings** (folder icon): pick an operation, choose *By the book* or *Over the line*, pick a team and authorize it. Odds depend on the team's specialty, skill and morale.
- **End month** (big round button, or `E`): operations resolve, the world moves, blowback fires.
- **Power and the President** (key icon): the President's favor and approval, the state of every check and balance, and one power move a month: seat a friendly committee chair, get the Inspector General fired, skip the Warrant Court, lean on publishers, collect files, open a black budget, plant loyalists. Every move can be discovered and become a scandal.
- **Newsroom** (newspaper icon): three papers with their own slant report your operations, scandals, approval polls and elections.
- **Presidents**: elections in months 12 and 24. The President asks favors (spy on a rival, bury a story, or, for a Civic President, open the books). At 0 favor they fire you, unless you hold files on them. A new President decides whether to keep you. You can tilt the election yourself.
- **Files** are leverage: earn them from surveillance and favors, spend them to blackmail committee members and Presidents.
- **Press desk** (pen icon): when a leak becomes a story, a reporter's draft progresses toward print. Each month you can respond once. The ladder starts at stonewalling and gets darker one rung at a time, up to framing the reporter or worse. Failure on a dark rung gives them a bigger story about the cover-up itself.
- **The case against you** (scales icon, appears once a case is open): the Attorney General collects evidence from leaks, published stories, scandals, perjury and fall guys who talk, plus a monthly drift from your exposure. Each exhibit is listed. Once a month you can fight it: lawyers, careful cooperation, shredding, leaning on a witness, smearing the Attorney General or getting the President to fire them. At 100 the grand jury is ready.
- **Last stands**: when the committee votes to remove you or the grand jury is ready to indict, you get one last move: call in your network (odds rise with power), threaten with your files, ask the President to step in, or call a witness who owes you. The President's own attempt to fire you can be fought the same way.
- **Situations**: most months something lands on your desk: a kidnapped reporter, a senator's son, a blackout, an arms dealer's client list, a film studio, ugly photos from a partner prison. Each has consequences, and some come back in the news later.
- **News**: four outlets, including The Global Wire with world headlines driven by each country's condition. Operations get follow-up stories one to three months later, and dark ones can raise your exposure when they run.
- **Storylines** (branch icon): situations that unfold over months, such as a colonel's coup, a border war that can drag Arden in, an engineer's family to smuggle out, a foreign election, and the government you installed making demands. They cost no budget. Each beat's text, choices and outcome depend on what you did before: your relationship with the country (ally, friendly, neutral, rival, at war), the President's party, your power and files, governments you installed, and flags left by earlier choices anywhere in the game. The journal shows every storyline and what you chose.
- **Congress** (capitol icon): ten named members of the Senate and House, each with a party, state, role, donors, a reelection month, a challenger waiting in the wings, and maybe a secret. One move on the Hill a month: court them, dig for dirt (Gauge team helps; they may notice), lean on what you know (they vote your way and resent it), leak it (the challenger takes the seat), or quietly back their challenger before the election. Members who lose are listed under *Gone*. The committee's overall mood sets how fast its patience with you drains or recovers, and whoever chairs it speaks for it.
- **Congressional storylines**: the Hill has its own class of unfolding stories. A big-oil senator wants your help burying a spill, and the dirt is leverage you can use to stall an inquiry. A crusading chair needs one swing vote, which you can win with favors pulled from other members. A friendly member is hit by a foreign deepfake and you can protect them. Your budget bill needs a vote traded, dug up or squeezed. A challenger asks for opposition research. An analyst walks into a committee office. A donor wants a contract steered. Members remember favors and grudges across stories.
- **Teams**: each team has a conscience. Principled teams may refuse dirty orders, or talk.
- **World dossier**: click any country on the map. Every country has a head of state.
- **Grand operations** (from a country's file, or when the President asks): remove a head of state or rig their election. Choose how (by the book, a coup or forged scandals, or assassination and a bought count), who goes in (one of your teams, deniable contractors or a local cutout) and who takes power after (a general, a reformer or a tycoon). Each successor comes back later with their own demands.
- **Fall guys**: when an operation is exposed, someone has to take the blame: the team leader, your deputy, the contractors, the White House liaison, a dead asset, or you. How you keep them quiet decides whether they come back loyal, ask for more, or talk.
- **Ledger**: everything you signed.
- In dialogues, press `1` to `4` to choose.

The game lasts 36 months. You can be fired by the committee (patience hits 0), fired or replaced by a President, or indicted (exposure hits 100). Gut the committee and the Inspector General and nobody can touch you. Endings depend on your power, world security and method, and whether you met your private agenda.

## Code layout

| Path | What it holds |
| --- | --- |
| `src/data.rs` | Nations, teams, operations, reporters, the cover-up ladder |
| `src/game.rs` | All game rules and scenes, plus tests that play hundreds of random games |
| `src/game/plots.rs` | Grand operations, the governments you install and the fall guys who take the blame |
| `src/game/court.rs` | The Attorney General's case and last stands |
| `src/game/situations.rs` | Pop-up situations, written as data |
| `src/game/world.rs` | World headlines and delayed follow-up stories |
| `src/game/story.rs` | The storyline engine: conditions, effects, branching |
| `src/game/congress.rs` | Members of Congress, Hill moves, member elections and the committee chair |
| `src/game/arcs.rs` | Storyline content, as data |
| `src/main.rs` | A std-only HTTP server and JSON view of the game state |
| `ui/index.html` | The interface, compiled into the binary with `include_str!` |

Run the tests with `cargo test`. To see how three scripted play styles end on each difficulty, run `cargo test --release tally -- --ignored --nocapture`.

## Writing a storyline

Storylines are data in `src/game/arcs.rs`, read by the engine in `src/game/story.rs`. An `Arc` names what it binds with a condition for each slot: countries `n` and `m`, and members of Congress `c` and `d`. It holds `Node`s. Each node has:

- `enter` effects, applied when the beat arrives.
- `body` variants: the first one whose condition holds is shown. The last one must be `True`.
- `choices`, each with:
  - a `show` condition (hidden when false)
  - a `need` condition (shown but disabled when false)
  - `fx` effects
  - an outcome text
  - `next`: `End`, `Go(node, months)` or `Branch([(cond, node)...], default, months)`

Conditions:

- `Is(N, Ally / Friendly / Neutral / Rival / AtWar)`
- `Has("flag")`
- `AtLeast` and `Below` on a stat
- `Pres(party)`
- `Puppet(N)`
- `Gutted(check)`
- `Unstable(N, stab)`
- `All`, `Any` and `Not` to combine them
- On a member (`C` or `D`): `Warm` and `Cold` (mood), `MParty`, `PresParty` (same party as the President), `Dirt` (you hold their secret), `Hiding` (they have one), `Donor(C, "big oil")`, `Chair`, `Committee`, `Senate`, `UpSoon` (election within months), `Owes` (favors owed to you), and `CaseOpen`

Effects:

- `Add(stat)`, `Set` and `Unset` (flags)
- `Align`, `Stab`, `Threat`, `War` (on a country)
- `Deed`, `News`, `Later`, `Evidence`, `Scandal`, `Leak`
- `Roll(base, [(cond, bonus)], win, lose)`
- `Say`, `Start(arc)`, `Plan(country)`, `LosePuppet`, `Morale`
- On a member: `Sway` (mood), `Expose` (you learn their file), `Oust` (they lose the seat), `Owe` (a favor), `Back` (fund their challenger), `Cool` (an investigation stalls: the case against you loses evidence), `Crown` (make them committee chair)

Text can use `{c}`, `{cname}`, `{cstate}`, `{cdonor}`, `{crole}`, `{csecret}`, `{cchallenger}` and `{cparty}` (and the same with `d`), plus `{n}`, `{m}`, `{leader}`, `{pres}`, `{chair}` and `{deputy}`.

Flags can use `{n}`, `{m}`, `{c}` and `{d}` so they are remembered per country, and a leading `.` keeps a flag local to one run. The rest of the game sets flags too, so storylines can react to any of them:

- `op:<op>:<country>:<clean|dirty|fail>`, plus `clean:<country>`, `dirty:<country>` and `fail:<country>`
- `coup:<country>` and `rigged:<country>`
- `arch:<general|reformer|tycoon>:<country>`
- `aided:<country>` and `bugged:<country>`
- `war:<country>`
- `hardliner`, `betrayed_asset`, `blackmailed_president`, `perjury` and `reporter_dead`

`cargo test` checks every arc for missing or unreachable nodes and plays each one to its end.
