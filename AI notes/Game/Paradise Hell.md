# Paradise Hell

`crates/hell` (`hf-hell`) simulates a Hell run by the game's rules: `descend(rng, RARE)` for the floor and altar effects, `Rewards::new(item_level).offer(rng, &run)` for the chests offered at the end. Exact versions: `ends(descents)` gives every way a run ends (floor and effects) with its probability (a few thousand states), and `Rewards::expected_pick(&ends, worth)` the exact expected bag of the best offered pick, over every set of chests offered and every Wealth placement. Don't keep a level table, which loses how altar effects go with the floor reached.

## Rules

- A rare key has 5 descents (epic 6, legendary 7), each 1-20 floors uniformly; the run ends with none left or at floor 100. Reward level = floor / 10.
- Landing on a multiple of 11 (to 99) is an altar: extra descent 20% (held once), extra chest 40% (once), a Wealth chest 20% (twice), next descent at least 16 floors 20% (once). An altar with every effect used up (possible from 6 descents) gives nothing (assumed). Weights and stacks are `TrinityInfernoLucky` 1001; which key is which effect: `trinityinfernoluckytype` (`enums.py`), as the community simulation's frequencies had it.
- 3 chests are offered (4 with the effect), main rewards drawn uniformly (`Ratio` all 10), assumed distinct. Rewards are `frontend/Data/paradise.json`, "Destiny".
- Season 4 (from 2026-07-15) adds 30,000 character-bound gold for every roll that repeats the previous two (3 in a row once, 4 in a row twice; `Run::streaks`), on top of the pick. Counted on the rolled number, the 16–20 rolls after the altar included. About 0.0077 bonuses a rare key, ~230 gold.
- Not modelled in `crates/hell`: the gamble on every 10th floor (63%; the player never takes it), key-changing altars (below), and a base chance of a Wealth chest (`PlentyPropRatio` 10 may be one; only the altar's is used).

## Key altars and the Netherworld

`research/forecasting/netherworld.py` has these rules (exact, for relic books only; `Forecasting/Relic books.md`). Odds from the client (`TrinityInfernoEvent.KeyPropRatio`, `TrinityInfernoKeyTrans`, `TrinityInfernoLucky` 2001); vairgrys.fyi/hell_floors and /key_transmutation (read from the client, "same in NA/EU and KR") have the same. Its season 4 Netherworld rewards equal `paradise.json` at every key tier from 1640; its KR page is season 5 (Part 2), with other rewards.

- A key that can be transmuted ("Hell Key of Destiny", from season 2) meets a key altar on floor 0 with 20%, on floors 50 and 100 always: 25.5% of rare keys. The altar changes the key once: 2 or 1 descents fewer, 1 or 2 more (15% each), Netherworld flame or frost key of the same rarity (20% each). So 10.2% of rare keys become a Netherworld key.
- **Netherworld:** the same descents, but a flame key's player is struck on every odd floor, a frost key's on every even one. The first strike takes the one revive, the second ends the run without a reward. Leaving gives the floor's reward. Effect altars stand on the safe multiples of 11: extra chest 40%, extra descent 20%, extra life 20%, once each; at least 16 floors 20%, any number of times; no Wealth.
- **"At least 16 floors" has no limit in Hell either** (`MaxStack` 0; vairgrys.fyi says unlimited), while `crates/hell` allows it once. It changes no level's chance by more than 0.02 points.
- Leaving after the first strike (the user's rule) ends on floor 20.6 on average.

## Check

`cargo test --release -p hf-hell -- --nocapture` compares 5, 6 and 7 descents with a community simulation (r/lostarkgame 1m358mx, the same figures as the images of inven 4821/108685): every level within 0.2 points, and for 5 descents mean floor 53.9 and the altar frequencies (any 36.3%, extra descent 8.3%, extra chest 16.1%, Wealth 8.5%, at least 16 floors 8.6%) as theirs. The exact `ends` gives the same levels, and `expected_pick` agrees with 1,000,000 sampled runs within 0.7% on every label.

## Income (`research/forecasting/hell.py`)

- `crates/arena/src/bin/hell_picks.rs`: the exact expected bag of one key at a key tier (rare by default; a query's `descents` 6 epic, 7 legendary). The site's `frontend/Data/hell_keys.json` comes from it (`scripts/game_files/hell_keys.py`, `Game/Generated data.md`). One pick from all offered chests (distinct types), by chest type alone, Wealth ignored (the user, 2026-12-05): special honing, fusion, breaths, gold, red stones, blue stones, leapstones, shards, then the chests that give nothing of their own, all equal. The type is what the chest adds to the level's base bag (`Take::main`; every reward of a level carries the same base of shards, stones and leapstones); the stone selection chest takes red. No prices. With `streaks` it adds the streak gold. `crates/arena/src/income.rs` still samples with its own rule and is not maintained until the forecasting work is done (the user).
- `hell.table()` runs it for each key tier (1640 / 1680 / 1700 / 1730 / 1750) with and without streak gold, under a second after the cargo build it always runs; `income.py` calls it on first use and adds `hell_keys` a week at the highest tier the item level and date allow (`HELL_FROM`), character-bound.
- Keys: 3 rare a week for everyone (the user). Really top 10% get 2 epic + 1 rare, top 30% 1 epic + 2 rare, the rest 3 rare (Crucible placement); not acted on.
- The descent rules are assumed the same for every key tier and season.
