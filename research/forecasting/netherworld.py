# Random relic books (untradable) a character gets from Paradise's Netherworld a week, by item level of its keys: exact, from the
# client's odds (`AI notes/Game/Paradise Hell.md`). The player changes the key at every altar, picks the books whenever they are
# offered, and quits with the floor's reward after the first strike.
import json
from functools import cache

from forecasting.data import ROOT

KEYS, DESCENTS = 3, 5  # rare keys a character a week, and their descents
FIRST_ALTAR, TURNS = 0.2, 0.4  # a key altar stands on floor 0 this often, on 50 and 100 always; it gives a Netherworld key this often
HELL = {"descent": (20, 1), "chest": (40, 1), "wealth": (20, 2), "far": (20, 99)}  # altar effects: weight, how many can be held
NETHER = {"descent": (20, 1), "chest": (40, 1), "far": (20, 99), "life": (20, 1)}


def rolls(far):
    return range(16 if far else 1, 21)


def effects(kinds, had):
    # What an altar can still give: (chance, effect, effects had since)
    left = {e: w for e, (w, most) in kinds.items() if had.count(e) < most}
    return [(w / sum(left.values()), e, tuple(sorted((*had, e)))) for e, w in left.items()]


@cache
def finds_altar(floor=0, left=DESCENTS, had=(), far=False):
    # Chance that a Hell run lands on floor 50 or 100
    if floor in (50, 100) or left == 0:
        return float(floor in (50, 100))
    total = 0
    for roll in rolls(far):
        to = min(floor + roll, 100)
        if to % 11 == 0:
            total += sum(q * finds_altar(to, left - 1 + (e == "descent"), h, e == "far") for q, e, h in effects(HELL, had))
        else:
            total += finds_altar(to, left - 1, had)
    return total / len(rolls(far))


@cache
def books(item_level):
    # Books a Netherworld key gives: a flame key's player is struck on odd floors, a frost key's on even ones, altars on the others
    rows = {}
    for r in json.load(open(ROOT / "frontend" / "Data" / "paradise.json", encoding="utf-8")):
        if "Netherworld" in r["group"] and r["item_level"] == item_level:
            pouch = [int(n.split(" x")[1]) for n in r["names"] if n.startswith("Relic Engraving Recipe Random Pouch")]
            rows[0 if r["title"] == "Base" else int(r["title"].split()[1])] = sum(pouch) / len(r["names"])

    @cache
    def run(struck, floor=0, left=DESCENTS, lives=0, had=(), far=False):
        end = (3 + had.count("chest")) * rows[floor // 10]
        if left == 0 or floor == 100:
            return end
        total = 0
        for roll in rolls(far):
            to = min(floor + roll, 100)
            if to % 2 == struck:
                total += run(struck, to, left - 1, lives - 1, had) if lives else (3 + had.count("chest")) * rows[to // 10]
            elif to % 11 == 0:
                total += sum(q * run(struck, to, left - 1 + (e == "descent"), lives + (e == "life"), h, e == "far") for q, e, h in effects(NETHER, had))
            else:
                total += run(struck, to, left - 1, lives, had)
        return total / len(rolls(far))

    return (run(0) + run(1)) / 2


def books_a_week(item_level):
    tier = max((t for t in (1640, 1680, 1700, 1730, 1750) if t <= item_level), default=None)
    return KEYS * (FIRST_ALTAR + (1 - FIRST_ALTAR) * finds_altar()) * TURNS * books(tier) if tier else 0


if __name__ == "__main__":
    for t in (1640, 1680, 1700, 1730, 1750):
        print(t, f"{books(t):.2f} books a Netherworld key, {books_a_week(t):.2f} a character a week")
