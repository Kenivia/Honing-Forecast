# Plan: the rest of combat-power-gate

What there is, how good it is and every gap by number: `README.md`, "State and gaps". Still research: learning over a product (user, 2026-12-24).

## Next

The user decides what to run and when; nothing starts, Avon least of all, without their go. Report after each round. Long runs: one job a thread, longest first, after a smoke test on the user's PC.

1. **How few gem runs are enough** (gap 13), not started: plans by 16, 32 and 64 runs a rule out of those in `results/runs.jsonl` (128 are planned by now), judged by the runs kept for playing (`play_check noise`, on the user's PC). It decides whether live advice is practical.
2. **What each simplification costs** ("Everything together", its mode is gone and its table is old, gap 2), with the two roles apart and worst cases first. The held-out accounts once at the very end (gap 4).
3. **`../combat-power-main/`** after that. The scorer and all systems carry over; a hard budget needs its own planner.

Settled, don't take up again without a new reason: the rule for buying gems, the order of play ("In which order") and going back, and anything about slots, scrolls or sure upgrades with nothing owned (2% at most is left, proved: "How far from the best").

Possible now that the game has them (`game.rs`), not decided: a planner that uses controllers, reset tickets, owned scrolls, manuals and polishing; policies that choose which gems to buy, with fusion and crafting from shards (gap 9b).

Smaller, if they turn out to matter: owned gems cut against what is really still to pay (gap 8c, a known gain at small targets), finer steps for many owned cores (gap 5b, planning 5 times as long), groups of near lines split at big steps (gap 6), a plan that knows of honing first (gap 7).

**Nearer bounds still** (gap 5; `../theory/README.md`, "Known gaps" 1 and 2): for gems on weak grids, buying as a walk to what a gain costs at least (tried on single targets: 10 to 15% higher); for honing, guesses that depend on the stock left too.

## How the systems fit together

- **What a system gives is a `Part`,** scored by `cp.rs`. No other CP formula anywhere.
- **What is still to pay is a curve,** `Need`, by % CP still needed, up to the target. For targets over about 8% use `plan_to`, as percentages of slots don't add up.
- **Honing with owned stock is played by tables** of weapon with vambrace and of the armour (`groups.rs`, "Honing with owned materials"): some of it first of all where a few plays say so, the rest after all else. A guess in tables that are played by must be too high, in the bound too low.
- **Luck only in the cost** (honing, purchases): sure sets. **Luck in the gain** (infusion, astrogems): turns one curve into the one before it.
- **Every random step of a play goes through `Luck::pick`,** or the score is wrong. After adding one, run `play_check every`.
- **What the planner does it also notes** (`Luck::done`), so that `game.rs` can play it again: `policies again` after any change to a play, it must come to the same gold. A new rule of the game goes into `game.rs` first.
- **Owned stock** is used first and worth nothing left over.
- **Gems are bought by one of two rules,** picked per target ("Buying astrogems"). Two cleverer ones, a third one on the menu and 33 other settings gained next to nothing; an exact game says about 6% of what gems save is left at 1M a %. Test a rule at small targets and on weak grids too, where the better one is another.
- **The order of play is settled** ("In which order", `chosen`): honing on owned stones first of all if trial plays say so; relic and seal before the accessories, gems where the plan is cheapest; the rest of honing and purchases last. A play goes back to what it left where that saves gold, which is hardly ever ("Going back").
- **For a new system ask what its luck tells the others.** If nothing, it goes last. If it is done in any case, first. Else the one with the more uncertain gain goes first as a rule, and case by case the plan tells whole orders apart. Not where a stock is shared, as with honing: there only plays on the same luck do (`order played`).
- **Before optimizing another system,** look in the patch notes and the client's texts for a button like consecutive honing: a strategy that needs a decision the game does not offer in one press will not be followed.

Gems and infusion before the sure upgrades is proved for retries without end too (`../theory/`, Proposition 10), and with owned honing materials once they are used up. How much honing goes before that, and which of gems and infusion is first, is measured, not proved.

Proved about the game's own rules, at any prices (Propositions 15 and 16): with none or all of the juice on a tap, all of it goes on the first taps and none after, never any where it costs more than the tap; an infusion slot is only left just after a phase or a good roll.

## Decided (user)

- **Polishing** is limited by drops and its gold is negligible, so a copy is best used at once (2026-12-24, 12-26). It is in the game; the planner leaves it out.
- **Owned stock** is swept over a wide range, middling stock the key test (2026-12-24).
- **Honing by the game's streaks,** chosen anew only when one ends (2026-12-24).
- **Constant market prices** for now (2026-12-24).
- **Buying uncut astrogems** is in scope; a gem may be thrown away, its first options can't be redrawn.
- **Infusion controllers and reset tickets** are in the game; the planner goes on ignoring them. A week's worth of controllers can be bought at the price in crystals, owned ones are free (2026-12-26).
- **Reroll tickets** are Part 1's: nowhere in the code (2026-12-26).
- **A policy that doesn't reach the target has failed,** and is reported so (2026-12-26).
- **Variance reduction has to be proved unbiased** (2026-12-25), the checks showing that the code does what is proved.
- **The groups of near lines stay** at 0.1% CP (2026-12-25).
- **Supports** are in, beside DPS.

## For subagents

Only if the user asks; at most 2 sonnet or 1 opus. They read `CLAUDE.md`, `README.md` and this file, write only in files named to them, use no git and no Avon, run nothing over 10 minutes, and report a missing number instead of guessing it. Game rules are checked against the client's tables (`AI notes/Game/Game files.md`). The main session checks the results and writes the notes.
