# Plan: the rest of combat-power-gate

What there is, how good it is and every gap by number: `README.md`, "State and gaps". Still research: learning over a product (user, 2026-12-24).

## Next

The user decides what to run and when; nothing starts, Avon least of all, without their go. Report after each round. Long runs: one job a thread, longest first, after a smoke test on the user's PC.

Submitted on 2026-12-26, results not in yet: 26 settings of the buying rule (`astrogem_buy rules`, by halves), and looking ahead at 0.5 and 0.7 times; owned stock with prices of 2026-12-25 and with four shuffled sets (`PRICES`); coins again; longer exact walks of infusion (`play_check every`); points 1 and 2 below.

1. **Large targets with gem runs to 20M a %** (gap 8b): `gate runs 256 2e7`, then `far`.
2. **A better rule for buying gems** (gap 8e): the exact game with two and three cores (`gem_small`), and looking ahead at 0.5 to 0.7 times the break-even price on real accounts.
3. **What each simplification costs** ("Everything together", its mode is gone), with the two roles apart and worst cases first. The held-out accounts once at the very end (gap 4).
4. **`../combat-power-main/`** after that. The scorer and all systems carry over; a hard budget needs its own planner.

Smaller, if they turn out to matter: owned gems cut against what is really still to pay (gap 8c, a known gain at small targets), finer steps for many owned cores (gap 5b, planning 5 times as long), groups split at big steps (gap 6), planning after every tap (gap 7), a tighter bound (gap 5): for bought gems it is a proved cap now, for the owned pile and the points that count in steps it could be tighter.

## How the systems fit together

- **What a system gives is a `Part`,** scored by `cp.rs`. No other CP formula anywhere.
- **What is still to pay is a curve,** `Need`, by % CP still needed, up to the target. For targets over about 8% use `plan_to`, as percentages of slots don't add up.
- **Luck only in the cost** (honing, purchases): sure sets. **Luck in the gain** (infusion, astrogems): turns one curve into the one before it.
- **Every random step of a play goes through `Luck::pick`,** or the score is wrong. After adding one, run `play_check every`.
- **Owned stock** is used first and worth nothing left over.
- **Gems are bought by one of two rules,** picked per target ("Buying astrogems"). Two cleverer ones gained nothing overall, but an exact game says there is more to get; test a rule at small targets and on weak grids too, where the better one is another.
- **Before optimizing another system,** look in the patch notes and the client's texts for a button like consecutive honing: a strategy that needs a decision the game does not offer in one press will not be followed.

Gems and infusion before the sure upgrades is proved for retries without end too (`../theory/`, Proposition 10); which of the two first is not.

## Decided (user)

- **Polishing** is no upgrade option (2026-12-24): copies that drop are used, its gold is negligible.
- **Owned stock** is swept over a wide range, middling stock the key test (2026-12-24).
- **Honing by the game's streaks,** planned again when one ends (2026-12-24).
- **Constant market prices** for now (2026-12-24).
- **Buying uncut astrogems** is in scope; a gem may be thrown away, its first options can't be redrawn.
- **Infusion controllers** are ignored for now, owned ones too.
- **Variance reduction has to be proved unbiased** (2026-12-25), the checks showing that the code does what is proved.
- **The groups of near lines stay** at 0.1% CP (2026-12-25).
- **Supports** are in, beside DPS.

## For subagents

Only if the user asks; at most 2 sonnet or 1 opus. They read `CLAUDE.md`, `README.md` and this file, write only in files named to them, use no git and no Avon, run nothing over 10 minutes, and report a missing number instead of guessing it. Game rules are checked against the client's tables (`AI notes/Game/Game files.md`). The main session checks the results and writes the notes.
