# What changed when (AI notes/Forecasting/Domain knowledge.md): the honing path per era and the cost rules by date
import pandas as pd

D = pd.Timestamp
SERCA = D("2026-04-15")  # Serca tier; before it the T4 path ends at +25
VAMBRACE = D("2026-10-21")
ADV_CUT = D("2025-12-17")  # advanced 1-20: the JSON is the April 2025 state (-50% mats, -20% shards / silver / gold)
GOLD_CUT = D("2026-02-04")  # T4 normal +1 to +18 gold -20%; the JSON is after it
DOUBLE_BALLS = D("2026-09-16")  # Ancestor's Grace orbs 1 -> 2 per attempt
BOUND = D("2026-02-04")  # Kurzan / Chaos stones bound (amounts doubled), ember materials tradable

# relative to the JSON, from ADV_CUT on (original x0.3 / x0.1 / x0.5 against the JSON's x0.5 / x0.8 / x0.8)
ADV_CUT_SCALE = {"Red": 0.6, "Blue": 0.6, "Leaps": 0.6, "Fusion": 0.6, "Shards": 0.125, "Silver": 0.125, "Gold": 0.625}


def U(tier, piece, levels, advanced=False, count=None):
    # upgrades of a step: (tier, piece, level, advanced, pieces); armour is 5 pieces
    n = count or {"armor": 5, "weapon": 1, "vambrace": 1}[piece]
    return [(tier, piece, lv, advanced, n) for lv in levels]


def both(tier, levels, advanced=False):
    return U(tier, "weapon", levels, advanced) + U(tier, "armor", levels, advanced)


# steps: (name, item level reached, upgrades); the user's priority order (2026-12-03), "evenly" = weapon then armour
T4_START = [
    ("Adv 1-20", 1660, both(0, [0, 1], True)),
    ("+11 to +14", 1680, both(0, range(11, 15))),
    ("Adv 21-30", 1690, both(0, [2], True)),
    ("+15 to +18", 1710, both(0, range(15, 19))),
    ("Adv 31-40", 1720, both(0, [3], True)),
    ("+19, +20", 1730, both(0, [19, 20])),
]
T4_END = [
    ("Armour +21, +22", 1730 + 50 / 6, U(0, "armor", [21, 22])),
    ("Weapon +21 to +25", 1730 + 75 / 6, U(0, "weapon", range(21, 26))),
    ("Armour +23 to +25", 1755, U(0, "armor", [23, 24, 25])),
]


def serca_end(vambrace):
    v = lambda levels: U(1, "vambrace", levels) if vambrace else []
    return [
        ("Serca +12 to +15", 1750, both(1, range(12, 16))),
        ("Serca +16 to +19" + (" (vambrace to +15)" if vambrace else ""), 1770, v(range(1, 16)) + both(1, range(16, 20))),
        ("Serca +20, +21" + (" (vambrace to +20)" if vambrace else ""), 1780, v(range(16, 21)) + both(1, [20, 21])),
        ("Weapon +22 to +24", 1782.5, U(1, "weapon", [22, 23, 24])),
        ("Armour +22", 1780 + 40 / 6, U(1, "armor", [22])),
        ("Weapon +25", 1787.5, U(1, "weapon", [25])),
        ("Armour +23 to +25", 1800, U(1, "armor", [23, 24, 25])),
    ]


def path(date):
    # the honing path in force on a date (from 1640, every piece +10)
    if date < SERCA:
        return T4_START + T4_END
    return T4_START + serca_end(date >= VAMBRACE)


def scale(date, tier, level, advanced, label):
    # what the cost tables' expected use of a label is multiplied by on a date
    if tier == 0 and advanced and level <= 1 and date >= ADV_CUT:
        return ADV_CUT_SCALE.get(label, 1.0)
    if tier == 0 and not advanced and level <= 18 and label == "Gold" and date < GOLD_CUT:
        return 1.25
    return 1.0
