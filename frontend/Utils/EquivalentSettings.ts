// Which of gems, battle items, hell keys and brews are ignored (saved, global; Utils/Equivalents.ts uses it), kept
// apart so the store does not load their data.

export interface Equivalents {
  gems: boolean;
  // Paradise's: bound, can't be fused or sold
  brilliant: boolean;
  battle_items: boolean;
  hell_keys: boolean;
  brews: boolean;
}
export const default_ignored = (): Equivalents => ({
  gems: false,
  brilliant: false,
  battle_items: true,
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

// "gems, hell keys and brews"
const listed = (keys: (keyof Equivalents)[]) =>
  keys
    .map((key) => EQUIVALENT_NAMES[key].toLowerCase())
    .join(", ")
    .replace(/, ([^,]*)$/, " and $1");

// what the toggles shown do as they are set
export function ignored_text(
  keys: (keyof Equivalents)[],
  ignored: Equivalents,
) {
  const used = keys.filter((key) => !ignored[key]);
  const left = keys.filter((key) => ignored[key]);
  const as_rewards = (key: string) => key === "hell_keys" || key === "brews";
  const worth = [
    ...(used.some((key) => !as_rewards(key)) ? ["gold price"] : []),
    ...(used.some(as_rewards) ? ["average rewards"] : []),
  ].join(" or ");
  const text = [
    ...(used.length
      ? [`${listed(used)} are considered with their ${worth}`]
      : []),
    ...(left.length ? [`${listed(left)} are ignored`] : []),
  ].join(" and ");
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}.`;
}
