// The Russian official armory: public pages, read for the site's RU character imports.
const RU_URL = "https://xn--80aubmleh.xn--p1ai/" + encodeURIComponent("Оружейная"); // лостарк.рф/Оружейная
// no such character, or one without data
const NOT_FOUND = /Персонаж \S+ не найден|Информация о персонаже отсутствует/;

// A character's page, null when there is no such character. Any case of the name finds it.
export async function ruPage(name) {
  const res = await fetch(`${RU_URL}/${encodeURIComponent(name)}`, { headers: { "User-Agent": "Mozilla/5.0" } });
  if (!res.ok) throw new Error(`RU armory ${res.status}`);
  const page = await res.text();
  if (page.includes("$.Profile")) return page;
  if (NOT_FOUND.test(page)) return null;
  throw new Error("RU armory sent no character page");
}

// the number ending each equipment key
const SLOTS = { "000": "weapon", "001": "head", "002": "upper_body", "003": "lower_body", "004": "hand", "005": "shoulder", "034": "bracer" };
const SIDEREAL_GRADE = 7;

const text = (value) => value.replace(/<[^>]+>/g, "");
const number = (s) => Number(s.replace(/,/g, ""));

// A page cut down to krCharacter's shape, with advanced honing; class is lostark.bible's id (the emblem's file name).
export function ruCharacter(page) {
  if (!page) return null;
  const equip = JSON.parse(page.match(/\$\.Profile\s*=\s*(\{.*?\});\s*<\/script>/s)[1]).Equip;
  const items = {};
  for (const [key, tip] of Object.entries(equip)) {
    const slot = SLOTS[key.match(/^E[0-9a-f]+_(\d{3})$/)?.[1]];
    if (!slot) continue;
    const plus = Number(text(tip.Element_000.value).match(/^\s*Ур\. (\d+):/)?.[1] ?? 0);
    const title = tip.Element_001.value;
    const ilvl = Number(text(title.leftStr2).match(/Ур\. предмета: (\d+)/)?.[1] ?? NaN);
    const adv = Number(text(JSON.stringify(tip)).match(/\[Высшая закалка\] Ур\. (\d+)/)?.[1] ?? 0);
    if (slot === "bracer") items[slot] = { honing: plus, kind: "serca", ilvl };
    else if (title.slotData.iconGrade === SIDEREAL_GRADE) items[slot] = { honing: plus, kind: "esther", ilvl };
    // Serca starts at 1675, T4 at 1590 + advanced honing (40 at most); older gear's honing doesn't count
    else if (ilvl - plus * 5 >= 1675) items[slot] = { honing: plus, kind: "serca", ilvl };
    else items[slot] = { honing: ilvl >= 1590 ? plus : 0, kind: "t4", ilvl, adv };
  }
  return {
    name: page.match(/profile-character-info__name" title="([^"]+)"/)[1],
    class: page.match(/\/emblem_(\w+)\.png/)[1],
    ilvl: number(text(page.match(/level-info2__expedition">.*?<\/span>(.*?)<\/div>/s)[1]).replace("Ур.", "")),
    items,
  };
}

// The names on the same server as the page's character; null when it is not found.
export function ruRoster(page) {
  if (!page) return null;
  const me = page.match(/profile-character-info__name" title="([^"]+)"/)[1];
  const servers = page
    .split('class="profile-character-list__server"')
    .slice(1)
    .map((part) => [...part.split("</ul>")[0].matchAll(/\/Profile\/Character\/([^']+)'/g)].map((m) => m[1]));
  return servers.find((names) => names.includes(me)) ?? [me];
}
