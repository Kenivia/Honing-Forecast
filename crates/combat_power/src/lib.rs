//! Combat power (CP) in Part 2, for research/combat-power-gate (README.md there). `cp.rs` is how CP
//! adds up, `parts.rs` what each system gives, `character.rs` a real character as such a sum, `tables.rs` the
//! numbers. `system.rs` is what the systems share, and each system is a file of its own: `honing.rs`,
//! `astrogems/`, `infusion.rs`, `polishing.rs`, `purchases.rs`. `items.rs` is what is owned of things bought whole,
//! `sources.rs` what boxes, coins and shops give. `gate.rs` puts them together to plan, `groups.rs` solves
//! honing with owned stock, `bound.rs` says what no plan can beat.
//! `game.rs` is the game itself, apart from who plays it, and `policies.rs` simple ways to play it.
pub mod accounts;
pub mod astrogems;
pub mod bound;
pub mod character;
pub mod cp;
pub mod game;
pub mod gate;
pub mod groups;
pub mod honing;
pub mod infusion;
pub mod items;
pub mod luck;
pub mod measure;
pub mod order;
pub mod parts;
pub mod policies;
pub mod polishing;
pub mod purchases;
pub mod skill_gems;
pub mod sources;
pub mod system;
pub mod tables;
