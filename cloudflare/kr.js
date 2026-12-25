// The Korean official Open API: shared by the collector and the site's KR character imports.
export const KR_URL = "https://developer-lostark.game.onstove.com";

export async function kr(env, path, body) {
  const res = await fetch(KR_URL + path, {
    method: body ? "POST" : "GET",
    headers: { accept: "application/json", authorization: `bearer ${env.LOSTARK_KR_KEY}`, "content-type": "application/json" },
    body: body && JSON.stringify(body),
    redirect: "manual",
  });
  // it redirects to HTML pages: /maintenance (counted as its 503), /notfound for a removed endpoint
  const to = res.headers.get("location");
  if (to) throw new Error(to.endsWith("/maintenance") ? "KR API 503" : `KR API ${res.status} to ${to} (${path})`);
  if (!res.ok) throw new Error(`KR API ${res.status}`);
  return res.json();
}

// the site's materials by KR market id, off the market since Part 2 (the site keeps their last price), as loa-buddy's slugs; prices are per bundle, as in the west
export const KR_SLUGS = {
  6861012: "abidos-fusion-material",
  6861013: "superior-abidos-fusion-material",
  66102006: "destiny-destruction-stone",
  66102007: "destiny-crystallized-destruction-stone",
  66102106: "destiny-guardian-stone",
  66102107: "destiny-crystallized-guardian-stone",
  66110225: "destiny-leapstone",
  66110226: "great-destiny-leapstone",
  66111131: "lavas-breath",
  66111132: "glaciers-breath",
  66112543: "metallurgy-hellfire-11-14",
  66112546: "tailoring-hellfire-11-14",
  66112551: "metallurgy-hellfire-15-18",
  66112552: "tailoring-hellfire-15-18",
  66112553: "metallurgy-hellfire-19-20",
  66112554: "tailoring-hellfire-19-20",
  66112555: "enhanced-metallurgy-hellfire-19-20",
  66112556: "enhanced-tailoring-hellfire-19-20",
  66112561: "metallurgy-tremor-12-15",
  66112562: "metallurgy-tremor-16-19",
  66112564: "tailoring-tremor-12-15",
  66112565: "tailoring-tremor-16-19",
  66112711: "artisans-metallurgy-level-1",
  66112712: "artisans-tailoring-level-1",
  66112713: "artisans-metallurgy-level-2",
  66112714: "artisans-tailoring-level-2",
  66112715: "artisans-metallurgy-level-3",
  66112716: "artisans-tailoring-level-3",
  66112717: "artisans-metallurgy-level-4",
  66112718: "artisans-tailoring-level-4",
  66130141: "destiny-shard-pouch-s",
  66130142: "destiny-shard-pouch-m",
  66130143: "destiny-shard-pouch-l",
};

// the Part 2 materials' KR market ids, asked for as kr-<id>, the name their series have
export const KR_PART2 = [66420011, 66420012, 66420013, 66420014, 66420015];
export const krPriceSlug = (id) => KR_SLUGS[id] ?? (KR_PART2.includes(id) ? `kr-${id}` : undefined);

const SLOTS = { 투구: "head", 견갑: "shoulder", 상의: "upper_body", 하의: "lower_body", 장갑: "hand", 무기: "weapon", 완갑: "bracer", 허리띠: "belt" };

// A character sheet (filters profiles+equipment) cut down to what an import needs, null when there is no such character:
// {name, class, ilvl, items: {slot: {honing, kind, ilvl}}}. Since Part 2 honing belongs to the slot and there is no
// advanced honing: all count as Serca, the site's track without it.
export function krCharacter(armory) {
  const profile = armory?.ArmoryProfile;
  if (!profile) return null;
  const items = {};
  for (const e of armory.ArmoryEquipment ?? []) {
    const slot = SLOTS[e.Type];
    if (!slot) continue;
    const tip = (e.Tooltip ?? "").replace(/<[^>]+>/g, "");
    items[slot] = { honing: e.EnhanceLevel, kind: "serca", ilvl: Number(tip.match(/아이템 레벨 (\d+)/)?.[1] ?? NaN) };
  }
  return {
    name: profile.CharacterName,
    class: profile.CharacterClassName,
    ilvl: Number(profile.ItemAvgLevel.replace(/,/g, "")),
    items,
  };
}

// The names on the same server as the named character, highest item level first; null when it is not found.
export function krRoster(siblings, name) {
  const me = siblings?.find((c) => c.CharacterName.toLowerCase() === name.toLowerCase());
  if (!me) return null;
  const level = (c) => Number(c.ItemAvgLevel.replace(/,/g, ""));
  return siblings
    .filter((c) => c.ServerName === me.ServerName)
    .sort((a, b) => level(b) - level(a))
    .map((c) => c.CharacterName);
}
