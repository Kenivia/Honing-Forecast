# Plan: the rest of combat-power-gate

What there is, how good it is and every gap by number: `README.md`, "State and gaps". Still research: learning over a product (user, 2026-12-24).

## Next

The user decides what to run and when; nothing starts, Avon least of all, without their go. Report after each round. Long runs: one job a thread, longest first, after a smoke test on the user's PC.

1. **What each simplification costs** ("Everything together", its mode is gone and its table is old, gap 2), with the two roles apart and worst cases first. The held-out accounts once at the very end (gap 4).
2. **`../combat-power-main/`** after that. The scorer and all systems carry over; a hard budget needs its own planner.

Settled, don't take up again without a new reason: going back, and anything about slots, scrolls or sure upgrades with nothing owned (2% at most is left, proved: "How far from the best"). So is the order of play, which one rule works out from measurements. What was tried for the order and for buying gems, and didn't help, is in their sections.

Possible now that the game has them (`game.rs`), not decided: a planner that uses controllers, reset tickets and polishing; policies that choose which gems to buy (`Act::Buy`, scored since 2026-12-31), with fusion and crafting from shards (gap 9b).

Smaller, if they turn out to matter: a rule for gems that knows the target (gap 8d), several prices for infusion cores and a selling price for owned uncut gems (gap 8f, 1 to 2% at most), finer steps for many owned cores (gap 5b, planning 5 times as long), groups of near lines split at big steps (gap 6), a plan that knows that some honing is done early (gap 7).

**Nearer bounds still** (gap 5; `../theory/README.md`, "Known gaps" 1 and 2): for gems on weak grids, buying as a walk to what a gain costs at least (tried on single targets: 10 to 15% higher); for honing, guesses that depend on the stock left too.

## How the systems fit together

- **What a system gives is a `Part`,** scored by `cp.rs`. No other CP formula anywhere.
- **What is still to pay is a curve,** `Need`, by % CP still needed, up to the target. For targets over about 8% use `plan_to`, as percentages of slots don't add up.
- **Honing with owned stock is played by tables** of weapon with vambrace and of the armour (`groups.rs`, "Honing with owned materials"): some of it on owned stones where the rule for the order puts it, the rest after all else. A guess in tables that are played by must be too high, in the bound too low.
- **Luck only in the cost** (honing, purchases): sure sets. **Luck in the gain** (infusion, astrogems): turns one curve into the one before it.
- **Every random step of a play goes through `Luck::pick`,** or the score is wrong. After adding one, run `play_check every`.
- **What the planner does it also notes** (`Luck::done`), so that `game.rs` can play it again: `policies again` after any change to a play, it must come to the same gold. A new rule of the game goes into `game.rs` first.
- **Owned scrolls, books, manuals and skill gems** go through `Items::used` before anything is planned: it gives the character and the market to plan with (README, "Owned things bought whole").
- **Boxes, coins, token shops and bundles are all a `Way`** (`sources.rs`; README, "Chests and other sources"). A new kind of box is data, not code: gold, what is in it, and the limits it draws on.
- **Owned stock** is used first and worth nothing left over. Honing materials may have several prices, for what could be sold and for listings (`Market::with`, README "Several prices for a material").
- **Gems are bought by three rules,** a set of runs each, and the plan takes the cheapest for its target ("Buying astrogems"). Owned ones are cut first, in the same run ("Owned astrogems").
- **Which system is next is worked out,** not listed ("In which order", `order.rs`): the one with the most luck for its flexibility, asked again after each. A fixed order (relic and seal, gems, accessories, all honing last) is only 0.2 to 0.3% dearer today, but would have to be checked again whenever the game changes. A play goes back to what it left where that saves gold, which is hardly ever ("Going back").
- **A new system needs three things for that:** how to play it at a price of CP, told what is to pay after it (`planned` in `gate.rs`); its mean gain and luck by price, played alone (`measure.rs`); and its owned input used first. If a stock is shared with what is done last, as with honing, the part on owned stock is a system of its own.
- **Before optimizing another system,** look in the patch notes and the client's texts for a button like consecutive honing: a strategy that needs a decision the game does not offer in one press will not be followed.

Gems and infusion before the sure upgrades is proved for retries without end too (`../theory/`, Proposition 10), and with owned honing materials once they are used up. How much honing goes before that, and which of gems and infusion is first, comes from the rule, which is tested, not proved.

Proved about the game's own rules, at any prices (Propositions 15 and 16): with none or all of the juice on a tap, all of it goes on the first taps and none after, never any where it costs more than the tap; an infusion slot is only left just after a phase or a good roll.

## Decided (user)

- **Skill gems go by four rules** (2027-01-01; README, "Owned things bought whole"): the best owned are worn, gold stays in gems, a bound one can only be worn, and bound ones are bought only if the player turns that on, in full.
- **Manuals and bound scrolls are used at once,** by a fixed rule (2027-01-01).
- **Heuristics have to hold for every starting grid,** bare to almost perfect, or be split by how strong it is; typical players are not enough (2026-12-31).
- **The mean comes first,** the spread of gold matters little (2026-12-31).
- **General before good on our accounts** (2026-12-28): made-up stock, progress, prices and systems to test on, few or no learned constants, no goal for how near the best. How long it takes matters only for production.
- **Owned gems, free to cut or not,** are both to be covered (2026-12-28): the West has some that cost silver, Korea none.
- **Every owned astrogem counts as unopened** (2026-12-28): type and rarity only. Reading the first two effects off opened ones is too much to ask of a player, so they matter to the cutting advice alone; what that loses isn't to be measured.
- **Polishing** is limited by drops and its gold is negligible, so a copy is best used at once (2026-12-24, 12-26). It is in the game; the planner leaves it out.
- **Owned stock** is swept over a wide range, middling stock the key test (2026-12-24).
- **Honing by the game's streaks,** chosen anew only when one ends (2026-12-24).
- **Constant market prices** for now (2026-12-24), but several for one honing material, by how much is bought or could be sold (2026-12-31). The search for sets is left as it was for now, and infusion cores too (gaps 8e and 8f); to be widened to all systems later.
- **Buying uncut astrogems** is in scope; a gem may be thrown away, its first options can't be redrawn.
- **Infusion controllers and reset tickets** are in the game; the planner goes on ignoring them. A week's worth of controllers can be bought at the price in crystals, owned ones are free (2026-12-26).
- **Reroll tickets** are Part 1's: nowhere in the code (2026-12-26).
- **A policy that doesn't reach the target has failed,** and is reported so (2026-12-26).
- **Variance reduction has to be proved unbiased** (2026-12-25), the checks showing that the code does what is proved.
- **The groups of near lines stay** at 0.1% CP (2026-12-25).
- **Supports** are in, beside DPS.

## For subagents

Only if the user asks; at most 2 sonnet or 1 opus. They read `CLAUDE.md`, `README.md` and this file, write only in files named to them, use no git and no Avon, run nothing over 10 minutes, and report a missing number instead of guessing it. Game rules are checked against the client's tables (`AI notes/Game/Game files.md`). The main session checks the results and writes the notes.
