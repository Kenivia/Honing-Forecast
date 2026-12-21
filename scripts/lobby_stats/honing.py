# Honing seen between a character's first and last lobby sightings 5+ days apart, costed by the analytics' `simple`
# rule table (scripts/analytics/spend.py), so it compares with HF analytics' honing rate.
import sys
from pathlib import Path

import pandas as pd

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "analytics"))
from spend import piece_of, rate_fig, rates, tier_of  # noqa: E402

MIN_DAYS = 5


def lobby_rates(prof, piece):
    p = prof[prof.ilvl.notna()].sort_values("ms")
    f = p.groupby(["region", "name"]).agg(a=("ms", "first"), b=("ms", "last"), ilvl=("ilvl", "first"))
    f = f[(f.b - f.a) >= MIN_DAYS * 864e5].reset_index()
    f["char"] = f.region + "|" + f.name
    f["weeks"] = (f.b - f.a) / 6048e5
    pc = piece.merge(f, on=["region", "name"])
    first = pc[pc.ms == pc.a].set_index(["char", "slot"])[["item", "honing", "adv"]]
    last = pc[pc.ms == pc.b].set_index(["char", "slot"])[["item", "honing", "adv"]]
    j = first.join(last, rsuffix="1", how="inner").reset_index()
    # the vambrace changes item at each stage; other slots changing item (T4 to Serca) are not honing
    j = j[(j.item == j.item1) | ((j.slot == 34) & (j.honing1 > j.honing))]
    j = j[(j.honing1 > j.honing) | (j.adv1 > j.adv)]
    g = pd.DataFrame(dict(char=j.char, tier=[tier_of(i, s) for i, s in zip(j.item1, j.slot)], piece=j.slot.map(piece_of),
                          h0=j.honing, h1=j.honing1.clip(lower=j.honing), a0=j.adv, a1=j.adv1.clip(lower=j.adv))).reset_index(drop=True)
    return rates(f.set_index("char")[["weeks", "ilvl"]], g)


def honing_fig(prof, piece):
    r = lobby_rates(prof, piece)
    return rate_fig(r, f"Lobbies: expected cost of honing between sightings {MIN_DAYS}+ days apart, per character-week "
                       "(simple rule)"), r.round(2).reset_index()
