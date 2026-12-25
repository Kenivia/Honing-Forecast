# Combat power experiments (Part 1)

Everything tried on combat power (CP) before Part 2, kept for its findings. **Archived 2026-12-23, not maintained.** Current work is in `../combat-power-gate/` and `../combat-power-main/`; the maths of both is in `../theory/`.

## Status

- **Figures are Part 1's** and no run since has checked them.
- **Carries over:** the methods (in each README's status), the astrogem packer and cutter (a newer copy is in `crates/combat_power`) and the proofs in `../theory/`.
- **Before reusing anything:** check the CP stats of the set it was measured on (`combat power/README.md`, Inputs), the prices, and the game rules it assumes. `combat power/cp_model/scenarios.py` is still imported by `../combat-power-gate/data/accounts.py`.

| Problem | Now called | Here |
| --- | --- | --- |
| Reach a target CP for the least gold on average | combat-power-gate (the focus) | `combat_power_target/` |
| The most CP on average within a gold budget | combat-power-main (next) | `combat_power_hard_budget/`, and `combat power/` with gold at a price (G) |
| Whether an alt should go for the next threshold | set aside | defined in `combat power/README.md` |

| Folder | What |
| --- | --- |
| `combat power/` | The Part 1 CP model on real characters (`cp_model/`), client tables, gem cutting and packing, honing policies, frozen plan loss. |
| `combat_power_hard_budget/` | Policies under a hard gold budget |
| `combat_power_target/` | The cheapest way to a CP target: choice of set, owned stock, replanning, bail-outs, gems |
| `combat_power_crate/` (`hf-combat-power`) | The Rust code of all three, still in the cargo workspace. `src/cp.rs` is the Part 1 model |

**CP figures, costs and honing levels in here are Part 1's.** The methods and the astrogem code don't depend on them.
