# Paradise Hell

`crates/hell` (`hf-hell`) simulates a Hell run by the game's rules: `descend(rng, RARE)` for the floor and altar effects, `Rewards::new(item_level).offer(rng, &run)` for the chests offered at the end. Exact versions: `ends(descents)` gives every way a run ends (floor and effects) with its probability (a few thousand states), and `Rewards::expected_pick(&ends, worth)` the exact expected bag of the best offered pick, over every set of chests offered and every Wealth placement. Don't keep a level table, which loses how altar effects go with the floor reached.

## Rules

- A rare key has 5 descents (epic 6, legendary 7), each 1-20 floors uniformly; the run ends with none left or at floor 100. Reward level = floor / 10.
- Landing on a multiple of 11 (to 99) is an altar: extra descent 20% (held once), extra chest 40% (once), a Wealth chest 20% (twice), next descent at least 16 floors 20% (once). An altar with every effect used up (possible from 6 descents) gives nothing (assumed). Weights and stacks are `TrinityInfernoLucky` 1001; which key is which effect is not in the tables and was matched to the community simulation's frequencies.
- 3 chests are offered (4 with the effect), main rewards drawn uniformly (`Ratio` all 10), assumed distinct. Rewards are `frontend/Data/paradise.json`, "Destiny".
- Season 4 (from 2026-07-15) adds 30,000 character-bound gold for every roll that repeats the previous two (3 in a row once, 4 in a row twice; `Run::streaks`), on top of the pick. Counted on the rolled number, the 16–20 rolls after the altar included. About 0.0077 bonuses a rare key, ~230 gold.
- Not modelled: the gamble on every 10th floor (63%; the player never takes it), key-changing altars, and a base chance of a Wealth chest (`PlentyPropRatio` 10 may be one; only the altar's is used).

## Check

`cargo test --release -p hf-hell -- --nocapture` compares 5, 6 and 7 descents with a community simulation (r/lostarkgame 1m358mx, the same figures as the images of inven 4821/108685): every level within 0.2 points, and for 5 descents mean floor 53.9 and the altar frequencies (any 36.3%, extra descent 8.3%, extra chest 16.1%, Wealth 8.5%, at least 16 floors 8.6%) as theirs. The exact `ends` gives the same levels, and `expected_pick` agrees with 1,000,000 sampled runs within 0.7% on every label.

## Income (`research/forecasting/hell.py`)

- `crates/arena/src/bin/hell_picks.rs`: the exact expected bag of one key at a key tier (rare by default; a query's `descents` 6 epic, 7 legendary). The site's `frontend/Data/hell_keys.json` comes from it (`scripts/game_files/hell_keys.py`, `Screen scanner/Game files.md`). One pick from all offered chests (distinct types), by chest type alone, Wealth ignored (the user, 2026-12-05): special honing, fusion, breaths, gold, red stones, blue stones, leapstones, shards, then the chests that give nothing of their own, all equal. The type is what the chest adds to the level's base bag (`Take::main`; every reward of a level carries the same base of shards, stones and leapstones); the stone selection chest takes red. No prices. With `streaks` it adds the streak gold. `crates/arena/src/income.rs` still samples with its own rule and is not maintained until the forecasting work is done (the user).
- `hell.table()` runs it for each key tier (1640 / 1680 / 1700 / 1730 / 1750) with and without streak gold, under a second after the cargo build it always runs; `income.py` calls it on first use and adds `hell_keys` a week at the highest tier the item level and date allow (`HELL_FROM`), character-bound.
- Keys: 3 rare a week for everyone (the user). Really top 10% get 2 epic + 1 rare, top 30% 1 epic + 2 rare, the rest 3 rare (Crucible placement); not acted on.
- The descent rules are assumed the same for every key tier and season.
