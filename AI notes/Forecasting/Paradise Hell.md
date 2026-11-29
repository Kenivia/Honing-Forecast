# Paradise Hell

`crates/hell` (`hf-hell`) simulates a Hell run by the game's rules: `descend(rng, RARE)` for the floor and altar effects, `Rewards::new(item_level).offer(rng, &run)` for the chests offered at the end. Sample it; don't keep a level table, which loses how altar effects go with the floor reached.

## Rules

- A rare key has 5 descents (epic 6, legendary 7), each 1-20 floors uniformly; the run ends with none left or at floor 100. Reward level = floor / 10.
- Landing on a multiple of 11 (to 99) is an altar: extra descent 20% (held once), extra chest 40% (once), a Wealth chest 20% (twice), next descent at least 16 floors 20% (once). Weights and stacks are `TrinityInfernoLucky` 1001; which key is which effect is not in the tables and was matched to the community simulation's frequencies.
- 3 chests are offered (4 with the effect), main rewards drawn uniformly (`Ratio` all 10), assumed distinct. Rewards are `frontend/Data/paradise.json`, "Destiny".
- Not modelled: the gamble on every 10th floor (63%; the player never takes it), key-changing altars, and a base chance of a Wealth chest (`PlentyPropRatio` 10 may be one; only the altar's is used).

## Check

`cargo test --release -p hf-hell -- --nocapture` compares 5, 6 and 7 descents with a community simulation (r/lostarkgame 1m358mx, the same figures as the images of inven 4821/108685): every level within 0.2 points, and for 5 descents mean floor 53.9 and the altar frequencies (any 36.3%, extra descent 8.3%, extra chest 16.1%, Wealth 8.5%, at least 16 floors 8.6%) as theirs.
