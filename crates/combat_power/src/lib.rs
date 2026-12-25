//! Combat power (CP) in Part 2, for research/combat-power-gate (README.md there). `cp.rs` is how CP
//! adds up, `parts.rs` what each system gives, `character.rs` a real character as such a sum, `tables.rs` the
//! numbers. `system.rs` is what the systems share, and each system is a file of its own: `honing.rs`,
//! `astrogems/`, `infusion.rs`, `polishing.rs`, `purchases.rs`. `gate.rs` puts them together.
pub mod accounts;
pub mod astrogems;
pub mod character;
pub mod chests;
pub mod cp;
pub mod gate;
pub mod honing;
pub mod infusion;
pub mod luck;
pub mod parts;
pub mod polishing;
pub mod purchases;
pub mod system;
pub mod tables;
