# Choices

The character's Choices sub-page (`/chars/.../choices`): for each choice, what taking an option is worth to this character in average gold under its plan, and a button that adds it to the budgets. Tabs: raid bonus chests, Paradise rewards, the F4 shop's offers, and one custom choice.

Code: `Components/Character/Choices/` (`Choices.vue`, `Paradise.vue`, `Shop.vue`, `Custom.vue`, `ChoiceJobs.ts`), `Utils/Choices.ts`, `Utils/Shop.ts`, `Utils/ShopSettings.ts`. Data: `Data/bonus_chests.json`, `Data/paradise.json` (`Game/Generated data.md`). Tests: `tests/choices.test.ts`, `tests/shop.test.ts`, `tests/unit/income-choices/`.

## A choice and its worth

- A `Choice` is a chest without a count: a band and options, each a bag of label to amount, a cost being negative.
- **A raid is listed when its lowest difficulty is at or under the character's item level, whatever its tier.** Tier only changes what a chest is worth: options go through `process_chests`, so a T4 character's Serca materials are dropped.
- **The run without** (`base_job`) is the calculator's own payload (`store_payload`), so it shares `optimizer_cache` with the calculator. Choices never builds from a snapshot (that is Income's).
- **Each non-empty option** is the same with the option as a one-option chest of count 1, going on from the run without's state with `quick` set.
- **Worth** = option's `metric_per_plan[1]` less the run without's; positive means take it. Each option is judged alone against the budgets as they are.
- Results are saved (`choice_results`, by payload hash, newest 300). Runs go through `OptimizerJobs.ts`; leaving the page cancels them.
- A worth of 0 with upgrades selected is real (char-bound leftovers are worthless, gold included). With no upgrades nothing runs and every worth is N/A.
- **Add to budget** (`take_option`) adds unconverted amounts to the band, and takes a cost from that band, then roster bound, then tradable.

## Page

- The tab is saved per character (`choice_tab`): the page opens on the character's last one. Going to another character while on the page keeps the tab, which then is that character's last.
- Three newest raids are shown and run; "Show one more raid" adds one. Raid order is by its highest difficulty's item level (release order).
- Difficulty shown: the hand pick saved in `choice_levels`, else the highest the character reaches.
- **Paradise**: the game offers three of a level's rewards, so the tab lists every reward, best first. In Destiny each option includes the additional rewards, or with Wealth (per reward) the Wealth ones; Netherworld has neither.
- `Paradise.vue`, `Custom.vue` and `Shop.vue` queue their own runs; `queue_jobs` replaces the queue, so `Choices.vue` must queue nothing while they show.
- **Custom**: one choice per roster (`custom_choices`), shared by its characters.

## Shop

- `GET /shop/<region>` and `/mari`, once a session per region; NAE and EUC only (`SHOP_REGIONS`). The data comes from our own passes (`AI notes/ignored/`).
- **Mari** lists every deal since `MARI_SINCE`: **move it by hand when a patch changes her stock.** The one on sale now is highlighted. Her stock repeats exactly every 14 days (28 periods of 12 h), so `mari_deals` also expects the 14 days after the newest read to repeat the 14 before ("back in 3d 4h"); not when the newest read differs from 14 days earlier (a patch changed her stock).
- `resolve` turns an offer into materials from its own contents tree only: titles matching the scanner's `items.json`; a `select` chest is a selection (default: the pick worth most at market); a `random` chest is not opened (no odds); any other chest gives all its contents, nested ones too. The rest are listed by name, from `Data/shop_items.json`. An offer is listed only if it gives a honing material.
- **Worth** = run with the materials (one copy, roster bound) less the run without less the price in gold. The price is taken outside the run, since paying tradable gold costs exactly its amount.
- Prices in Crystals, Royal Crystals (238 per 100 Crystals) or cash; gold per 100 Crystals is the exchange's rate unless typed. Cash bundle prices are known only for some currencies. Settings are global (`shop_settings`).

## Equivalents

What items that are not honing materials count as, each with a global "Ignore" toggle (`ignored_equivalents`), only battle items ignored by default (`Utils/Equivalents.ts`, `EquivalentSettings.ts`, `EquivalentToggles.vue`).

| Item | Counts as |
| --- | --- |
| Gems | tradable gold: lowest Lv. 10 buy-now / 3 per level down (`/latest/gems`) |
| Brilliant gems (bound) | same price, own toggle |
| Battle items | tradable gold at `/prices` |
| Hell keys | materials of `hell_keys.json` at the key tier the item level reaches (an average, fixed pick) |
| Brews | one unrested chaos run from `income_community.json` |

Gold counted so is taken outside the run, like a price, even for bound items. The line under the toggles is built from how they are set (`ignored_text`). Used by the Shop (all but Brilliant), Paradise (Brilliant) and Income's Auto income (gems, hell keys).

## Don't try

- Don't sign a worth before rounding it: under one gold showed "−0" and 0 was coloured as a loss.
- Don't list every raid for every character: a fresh 1640 led with three Serca raids.
- Don't let the page centre a wide table on a narrow screen: the left side goes off-screen. The table scrolls inside its card.
