"""Part 2 characters from saved pages of the Korean site: python -E -P profiles.py ../../../ignored/part2_kr/chars -> characters.json

A page is https://m-lostark.game.onstove.com/Profile/Character/<name>. Names are never written out:
a roster is a number ("group"), so that a fit can hold out whole rosters.
"""
import glob
import html
import json
import re
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from bs4 import BeautifulSoup

SLOTS = {0: "weapon", 1: "helmet", 2: "chest", 3: "pants", 4: "gloves", 5: "pauldrons", 6: "necklace", 7: "earring1", 8: "earring2",
         9: "ring1", 10: "ring2", 26: "bracelet", 34: "vambrace", 35: "seal", 36: "belt", 37: "relic"}
MAIN = ("힘", "민첩", "지능")
# Korean line -> key; a pair is (flat, percent)
LINES = {"무기 공격력": ("weapon_power", "weapon_power_pct"), "기본 공격력": ("flat_attack", "attack_pct"), "공격 증폭력": "amplification",
         "생명 활성력": "vigor", "체력": "vitality", "스킬 위력": "skill_power", "스킬 피해": "skill_damage",
         "스킬 위력 지원": "skill_power_support", "스킬 피해 지원": "skill_damage_support", "극대화": "extreme", "숙련도": "mastery",
         "가호": "blessing", "성흔": "stigma", "최대 생명력": "flat_hp", "최대 마나": "mana"}
GRID = {"공격력": "attack", "추가 피해": "additional", "보스 피해": "boss", "낙인력": "brand", "아군 피해 강화": "ally_damage", "아군 공격 강화": "ally_attack"}

number = lambda s: float(s.replace(",", ""))
clean = lambda s: re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", re.sub(r"<br>", " | ", s, flags=re.I))).strip()


def flat(x):
    if isinstance(x, str):
        return [clean(x)]
    return [t for v in (x.values() if isinstance(x, dict) else x if isinstance(x, list) else []) for t in flat(v)]


def tooltip(x):
    return " ¦ ".join(t for t in flat(x) if t)


def gear(equip, out):
    """Sums every line of the worn gear; the slots' levels go to out["slots"], their lines ([kind, value], "" for one without CP) to
    out["infusion"] and out["polish"]."""
    for key, item in equip.items():
        text = tooltip(item)
        kind = [t for t in flat(item) if t][3:4]
        if kind and "아바타" in kind[0]:
            m = re.search(r"(?:힘|민첩|지능) \+([\d.]+)%", text)
            if m and "적용되지 않는" not in text:
                out["avatar_pct"] += number(m[1])
            continue
        if "보주" in "".join(kind):
            m, n = re.search(r"최대 낙원력 : ([\d,]+)", text), re.search(r"보주 효과 ¦ \[(.*?)\]", text)
            out["orb"] = [n[1] if n else "?", number(m[1]) / 1e6 if m else 0]
        level = re.search(r"아이템 레벨 (\d+) \(티어 (\d)\)", text)
        if not level:
            continue
        out["esther"] += "에스더" in kind[0]
        grab = lambda p: int(m[1]) if (m := re.search(p, text)) else 0
        out["slots"][SLOTS[int(key[-3:])]] = [int(level[1]), grab(r"\[재련\] (\d+)단계"), grab(r"위상 (\d+)단계")]
        lines = lambda head: [[LINES[m[1]] if isinstance(LINES.get(m[1]), str) else LINES[m[1]][bool(m[3])] if m[1] in LINES else "main_stat" if "힘 /" in m[1] else "", number(m[2])]
                              for p in re.split(r" ¦ (?=ItemPartBox)", text) if head in p for l in re.split(r" ¦ | \| ", p)
                              if (m := re.match(r"(.+?) \+([\d,.]+)(%?)$", l.strip()))]
        slot = SLOTS[int(key[-3:])]
        out["infusion"][slot], out["polish"][slot] = lines("마력 주입 효과"), lines("[연마]")
        for part in re.split(r" ¦ (?=ItemPartBox)", text):
            base = "기본 효과 ¦" in part and "위상" not in part
            for line in re.split(r" ¦ | \| ", part):
                m = re.match(r"(.+?) \+([\d,.]+)(%?)$", line.strip())
                if not m:
                    continue
                name, value = m[1], number(m[2])
                if name == "민첩" and base:
                    out["main_stat"] += value
                elif (name in MAIN or name == "힘 / 민첩 / 지능") and not base:
                    out["line_main_stat"] += value
                elif name in LINES:
                    k = LINES[name]
                    out[k if isinstance(k, str) else k[bool(m[3])]] += value


def astrogem(text):
    req = int(re.search(r"필요 의지력 : (\d+)", text)[1])
    points = int(re.search(r"(?:질서|혼돈) 포인트 : (\d+)", text)[1])
    (a, x), (b, y) = re.findall(rf"\[({'|'.join(GRID)})\] Lv\.(\d)", text)
    return [req, points, GRID[a], int(x), GRID[b], int(y)]


def parse(path):
    page = Path(path).read_text(encoding="utf8", errors="replace")
    data = re.search(r"\$\.Profile\s*=\s*(\{.*?\});\s*\n", page, re.S)
    if not data:
        return None
    data = json.loads(data[1])
    body = re.sub(r"<script.*?</script>", "", page, flags=re.S)
    text = re.sub(r"\s+", " ", BeautifulSoup(body, "lxml").get_text(" ", strip=True))
    who = re.search(r"클래스 (\S+) 원정대 (\d+)", text)
    level = re.search(r"장착 아이템 레벨 ([\d,]+) ?(\.\d+)? 전투력 ([\d,]+) ?(\.\d+)?", text)
    base = re.search(r"기본 특성 공격력 ([\d,]+).*?기본 공격력은 ([\d,]+) 입니다", text)
    if not (who and level and base):
        return None
    hp = re.search(r"최대 생명력 ([\d,]+) 캐릭터", text)
    out = {"class": who[1], "roster_level": int(who[2]), "ilvl": number(level[1] + (level[2] or "")), "cp": number(level[3] + (level[4] or "")),
           "base_attack": number(base[2]), "hp": number(hp[1]) if hp else 0, "slots": {}, "infusion": {}, "polish": {}, "orb": ["", 0], "avatar_pct": 0, "main_stat": 0, "line_main_stat": 0, "esther": 0}
    for v in LINES.values():
        for k in [v] if isinstance(v, str) else v:
            out[k] = 0
    stats = text[text.find("전투 특성"):]
    for name, key in (("치명", "crit"), ("특화", "spec"), ("신속", "swift"), ("기량", "prowess")):
        out[key] = int(re.search(rf"{name} (\d+) (?:치명타|[^\d]{{3,60}})", stats)[1])
    gear(data["Equip"], out)
    a, b = text.find("각인 효과"), text.find("장착 중인 아크 그리드")
    # [name, slot level, relic step]
    out["engravings"] = [[m[1], int(m[2] or 0), int(m[3])] for m in re.finditer(r"(?:각인 효과|[.)]) ([가-힣]+(?: [가-힣]+){0,2})(?: Lv\. ?(\d))? x (\d) ", text[a:b])] if 0 < a < b else []
    i = text.find("장착 중인 아크 그리드 효과")
    grid = text[i:i + 420] if i > 0 else ""
    out["grid"] = {GRID[m[1]]: int(m[2]) for m in re.finditer(rf"({'|'.join(GRID)}) Lv\. (\d+)", grid)}
    cores = data.get("ArkGrid") or {}
    cores = cores if isinstance(cores, dict) else dict(enumerate(cores))
    # [order/chaos, sun/moon/star, name, points, grade]; points are the highest step reached, and a core below the first
    # shows none and is left out here. "astrogems" has every core worn: [order/chaos, sun/moon/star, name, grade,
    # gems of [willpower, points, effect, level, effect, level]]
    out["cores"], out["astrogems"] = [], []
    for key, c in cores.items():
        for o, s, name, grade in re.findall(r"NameTagBox ¦ (질서|혼돈)의 ([해달별]) 코어 : (.+?) ¦ ItemTitle ¦ (\S+) 아크", tooltip(c)):
            out["astrogems"].append([o, s, name, grade, [astrogem(tooltip(g)) for k, g in cores.items() if str(k).startswith(f"{key}_") and g]])
            if m := re.search(re.escape(f"{o}의 {s} 코어 : {name}") + r" (\d+)P", grid):
                out["cores"].append([o, s, name, int(m[1]), grade])
    gems = set()
    for m in re.finditer(r'class="slot([12])"[^>]*?data-gemtooltip="([^"]*)"', body):
        t = html.unescape(m[2])
        skill, lvl = re.search(r'장착 스킬 : ([^"]+)"', t), re.search(r"보석 레벨 (\d+)", t)
        if lvl:
            gems.add((m[1], skill[1] if skill else "", int(lvl[1])))
    out["damage_gems"], out["cooldown_gems"] = (sorted(g[2] for g in gems if g[0] == k) for k in "12")
    names = "|".join(sorted(m[0] for m in re.findall(r'"pcName":"([^"]+)","pcLevel":(\d+)', page)))
    return names or path, out


if __name__ == "__main__":
    with ProcessPoolExecutor(8) as ex:
        found = [r for r in ex.map(parse, sorted(glob.glob(sys.argv[1] + "/*.html"))) if r and len(r[1]["slots"]) == 16]
    groups = {}
    rows = [{"group": groups.setdefault(n, len(groups)), **c} for n, c in found]
    tidy = lambda v: int(v) if isinstance(v, float) and v == int(v) else round(v, 4) if isinstance(v, float) else v
    lines = [json.dumps({k: tidy(v) for k, v in r.items()}, ensure_ascii=False, separators=(",", ":")) for r in rows]
    Path(__file__).with_name("characters.json").write_text("[\n" + ",\n".join(lines) + "\n]\n", encoding="utf8", newline="\n")
    print(len(rows), "characters,", len(groups), "rosters")
