// What gems, battle items, hell keys and brews count as (saved, global; Utils/Equivalents.ts uses it), kept apart so
// the store does not load their data.

export interface Equivalents {
  gems: boolean;
  // Paradise's: bound, can't be fused or sold
  brilliant: boolean;
  battle_items: boolean;
  hell_keys: boolean;
  brews: boolean;
}
export const default_equivalents = (): Equivalents => ({
  gems: false,
  brilliant: false,
  battle_items: false,
  hell_keys: false,
  brews: false,
});
export const EQUIVALENT_NAMES: Record<keyof Equivalents, string> = {
  gems: "Gems",
  brilliant: "Brilliant gems",
  battle_items: "Battle items",
  hell_keys: "Hell keys",
  brews: "Brews",
};
