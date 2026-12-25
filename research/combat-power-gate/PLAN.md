# Plan: the rest of combat-power-gate

What there is, how good it is and every gap by number: `README.md`, "State and gaps". Still research: learning over a product (user, 2026-12-24).

## Next

The user decides what to run and when; nothing starts, Avon least of all, without their go. Report after each round. Long runs: one job a thread, longest first, after a smoke test on the user's PC.

1. **Astrogems again** (user, 2026-12-25: to be revisited). First, runs of buying for planning and others for playing (gap 1), enough of them that their own luck shows. Then what they are worth, with the scorer.
2. **The sweeps again** with the present planner and right errors (gap 2): owned stock, middling stocks, coins. `gate stocks` and `gate coins` already use the score and give every case its own luck; far fewer plays do than before.
3. **Experiments:** fresh prices first (`data/prices.py`), prices shuffled by 1/4 to 4, what each simplification costs with the two roles apart and worst cases first, the held-out accounts once at the very end (gap 4).
4. **`../combat-power-main/`** after that. The scorer and all systems carry over; a hard budget needs its own planner.

Smaller, if they turn out to matter: groups split at big steps (gap 6), planning after every tap (gap 7), a tighter bound (gap 5).

## How the systems fit together

- **What a system gives is a `Part`,** scored by `cp.rs`. No other CP formula anywhere.
- **What is still to pay is a curve,** `Need`, by % CP still needed.
- **Luck only in the cost** (honing, purchases): sure sets. **Luck in the gain** (infusion, astrogems): turns one curve into the one before it.
- **Every random step of a play goes through `Luck::pick`,** or the score is wrong. After adding one, run `play_check every`.
- **Owned stock** is used first and worth nothing left over.
- **Before optimizing another system,** look in the patch notes and the client's texts for a button like consecutive honing: a strategy that needs a decision the game does not offer in one press will not be followed.

The proof that gems go first (`../theory/`, Proposition 6) covers neither infusion nor bought astrogems, as both are retries without end.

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
