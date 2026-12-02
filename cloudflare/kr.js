// The Korean official Open API: shared by the collector and the site's KR prices and character imports.
export const KR_URL = "https://developer-lostark.game.onstove.com";

export async function kr(env, path, body) {
  const res = await fetch(KR_URL + path, {
    method: body ? "POST" : "GET",
    headers: { accept: "application/json", authorization: `bearer ${env.LOSTARK_KR_KEY}`, "content-type": "application/json" },
    body: body && JSON.stringify(body),
  });
  if (!res.ok) throw new Error(`KR API ${res.status}`);
  return res.json();
}

// the site's materials by KR market id (category 50000), as loa-buddy's slugs; prices are per bundle, as in the west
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

// Each wanted item's newest hourly lowest price from the collector's rows ({day, body}, newest day first), as /prices
// rows; the timestamp is the start of the hour it was collected in.
export function krPrices(rows, wanted) {
  const bodies = rows.map((row) => [Date.parse(row.day) / 1000, JSON.parse(row.body)]);
  const out = [];
  for (const [id, slug] of Object.entries(KR_SLUGS)) {
    if (!wanted.has(slug)) continue;
    for (const [start, body] of bodies) {
      const hours = body[`${id}/min`] ?? [];
      const h = hours.findLastIndex((v) => v !== null);
      if (h < 0) continue;
      out.push({ item_slug: slug, price: hours[h], timestamp: start + h * 3600, source: "kr" });
      break;
    }
  }
  return out;
}

const SLOTS = { 투구: "head", 어깨: "shoulder", 상의: "upper_body", 하의: "lower_body", 장갑: "hand", 무기: "weapon", 완갑: "bracer" };

// A character sheet (filters profiles+equipment) cut down to what an import needs, null when there is no such character:
// {name, class, ilvl, items: {slot: {honing, kind: "esther" | "serca" | "t4", adv, ilvl}}}. Serca is the 전율 set.
export function krCharacter(armory) {
  const profile = armory?.ArmoryProfile;
  if (!profile) return null;
  const items = {};
  for (const e of armory.ArmoryEquipment ?? []) {
    const slot = SLOTS[e.Type];
    if (!slot) continue;
    const tip = (e.Tooltip ?? "").replace(/<[^>]+>/g, "");
    items[slot] = {
      honing: Number(e.Name.match(/^\+(\d+)/)?.[1] ?? 0),
      kind: e.Grade === "에스더" ? "esther" : e.Name.includes("전율") ? "serca" : "t4",
      adv: Number(tip.match(/\[상급 재련\] (\d+)단계/)?.[1] ?? 0),
      ilvl: Number(tip.match(/아이템 레벨 (\d+)/)?.[1] ?? NaN),
    };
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
