# Relic engraving book prices in Korea. Each week's books go to the rosters that pay most for combat power; a roster leaves a
# book's market at 20 books, so the price is that of the next roster in line:
#   log price = log gain + spread * z(share of the book's users not done) + LINK * log(raid gold) + log(share of it left for books)
#               + shocks (random walks of one size: one shared by all books, one by the books of supports, one per book)
# Learned from prices and trade counts:
# - `spread`: how fast a DPS book gets cheaper as its richest buyers finish; `spread_sup`: the same for books of supports.
# - `base` and `raid`: books that drop a week at launch, and how many more each raid release adds (log).
# - `shock` and `noise`: weekly movement of prices and of drops that nothing here explains.
# Known or assumed:
# - Raid gold of a roster of six, whose alts trail the main and follow it slowly. Prices follow it only by LINK, as extra gold may
#   go into alts or to rosters that are done; the data can't tell how much.
# - The share left for books is what remains after cutting astrogems (CUTTING, by each character at 1700 or above from the ark grid
#   on), event shops (SHOP x the gold paid for the pouches sold on) and the vambrace (GAUNTLET, what site users spent in the West).
#   Honing is a steady cost, taken to keep its share of the gold, so it moves nothing.
# - Books sold are drops and the random pouches of events, the same number of every kind.
# - Bound books are never traded, so no part of the supply; they leave less to buy to rosters that haven't finished the book:
#   `pouch`, untradable choice pouches a roster gets a month from Act 3, each opened for the dearest DPS book it uses, and
#   `netherworld`, random books from Paradise's Netherworld, x what its odds give.
# - Combat power, once announced, moves the prices of the four books of supports to the ranking of its gains, within CAUGHT weeks.
import time
from functools import lru_cache

import arviz as az
import numpy as np
import pandas as pd
import pyarrow.dataset as ds
import pymc as pm
from scipy.special import log_ndtr, ndtri

from forecasting import runs
from forecasting.data import DATASET, ROOT, RUNS
from forecasting.netherworld import books_a_week

NAME = "relic"
LOCK = pd.Timestamp("2026-02-03")  # training ends here; the first third of the history ended 2025-05-04
OPEN = False  # the user decides when the held-out rest may be read; until then `load` never returns it
END = pd.Timestamp("2026-12-22")  # forecasts end the day before Part 2
FOLDER = ROOT / "research" / "forecasting"
# gain: % combat power per 5 books (client; for supports the median of real ones at item level 1700, whose combat power is part
# attack, part HP); drop: relative drop rate, the same whoever clears
BOOKS = pd.read_csv(FOLDER / "relic_books.csv")
DPS = (BOOKS.role == "dps").to_numpy()
NAMES = BOOKS.book.tolist()
DROP, GAIN = BOOKS["drop"].to_numpy(float), np.log(BOOKS.gain.to_numpy())
ACT3, POWER, GRID, NETHER, VAMBRACE = (pd.Timestamp(d) for d in ("2025-01-22", "2025-05-21", "2025-08-20", "2025-11-12", "2026-08-05"))
KINDS = 43  # relic books there are, equally likely in a random pouch
ROSTERS = 2e5  # trades off with `spread`: 100k to 400k forecast the same
RAMP, ALTS = 6.0, 20.0  # weeks until 63% of a raid's books and gold have arrived, and until alts have followed
GAPS = (0, 14, 19, 21, 25, 30)  # item levels a roster's characters trail its main (median of 120 rosters, analytics)
LINK = 0.5  # 0: prices don't follow raid gold, 1: fully
CUTTING, SHOP = 36, 2  # thousand gold a character a week: 4 to 5 epic gems, 9 turns each, 900 gold a turn; see above
GAUNTLET, FULL = {1750: 33, 1760: 40, 1770: 92, 1780: 195}, 7  # vambrace: thousand gold a character a week for FULL weeks, half after
EVENT = 2500  # random pouches of each kind sold a week in an event raid, for events after the cutoff (Thaemine Extreme's)
CAUGHT = 4.0  # weeks, see above
CARRY = 0.7  # share of an odd supply week carried to the next
LEAST = 0.05  # share of raid gold always left for books
START, SETTLED, LEVEL = 3, 8, 29  # weeks at which price discovery ends: DPS books, books of supports, the common level of prices
PARAMS = ["spread", "spread_sup", "base", "raid", "shock", "noise"]
DEFAULTS = {"model": NAME, "cutoff": str(LOCK.date()), "pouch": 0.5, "netherworld": 1.0, "draws": 1000, "tune": 1000, "chains": 4, "seed": 0}
SCENARIO = {"raid": 1.0, "gold": 1.0, "link": LINK, "grid": 1.0, "vambrace": 1.0}  # and `pouch`, `netherworld` where they change after the cutoff


@lru_cache
def sets():
    # Which books players use together (sets x books) and each set's share of players, supports included
    s = pd.read_csv(FOLDER / "inputs" / "relic_sets.csv", dtype={"books": str})
    return np.array([[c == "1" for c in b] for b in s.books]), s.share.to_numpy()


def usage():
    member, share = sets()
    return share @ member


@lru_cache
def first_choice():
    # Per DPS book and set of dearer DPS books (as bits): share of players who use the book and none of those
    member, share = sets()
    member, n = member[:, DPS], DPS.sum()
    table = np.zeros((n, 2**n))
    for b in range(n):
        np.add.at(table[b], (member @ (1 << np.arange(n)))[member[:, b]], share[member[:, b]])
        for i in range(n):  # sums over subsets
            half = table[b].reshape(-1, 2, 2**i)
            half[:, 1] += half[:, 0]
    return table[:, ::-1]


def dearest(price):
    # Share of each book's users for whom it is the dearest book they use, at these prices (..., book). DPS books only: supports
    # open no pouches (the user: most rosters aren't pure support)
    order = np.argsort(-price[..., DPS], -1, kind="stable")
    bits, out = 1 << order, np.zeros(price.shape)
    np.put_along_axis(out, np.flatnonzero(DPS)[order], first_choice()[order, bits.cumsum(-1) - bits], -1)
    return out / usage()


@lru_cache
def calendar():
    return pd.read_csv(FOLDER / "relic_calendar.csv", parse_dates=["date", "end"])


@lru_cache
def raids():
    # Clear gold per raid and difficulty (rows) from each date it changed (columns)
    r = pd.read_csv(FOLDER / "relic_raids.csv", parse_dates=["date"])
    return r.pivot(index=["raid", "difficulty", "level"], columns="date", values="gold")


def load():
    # Weekly (Wed-Tue): log price per book (median close), drops sold of a book with drop rate 1, event pouches sold of every kind
    f = (ds.field("source") == "loachart daily") & ds.field("item").isin([f"kr/{i}" for i in BOOKS.kr_id])
    if not OPEN:
        f &= ds.field("time") <= LOCK
    df = ds.dataset(DATASET).to_table(filter=f, columns=["time", "item", "metric", "value"]).to_pandas()
    df["book"] = df.item.astype(str).map({f"kr/{r.kr_id}": r.book for r in BOOKS.itertuples()})
    day = {m: g.pivot(index="time", columns="book", values="value")[NAMES].asfreq("D") for m, g in df.groupby("metric", observed=True)}
    week = day["lowest"].index.to_period("W-TUE").start_time
    price = np.log(day["lowest"].groupby(week).median())
    count = day["count"].reindex(day["lowest"].index)
    count = count.where(count > 0).groupby(week)
    sold = (7 * count.mean()).where(count.count() >= 5).interpolate().bfill()
    # drops come at the drop rates, pouches in equal numbers: a line through the 18 books each week
    pouches, drops = np.linalg.lstsq(np.c_[np.ones(len(DROP)), DROP], sold.T.to_numpy(), rcond=None)[0]
    event = in_event(price.index).any(0)
    return price, np.where(event, drops, (sold / DROP).median(axis=1)), np.where(event, pouches, 0)


def training(cfg):
    price, drops, pouches = load()
    keep = price.index + pd.Timedelta(days=4) <= pd.Timestamp(cfg["cutoff"])  # a week needs 5 of its days
    return price[keep], drops[keep], pouches[keep]


def in_event(weeks):
    c = calendar().query("kind == 'pouches'")
    return np.stack([(weeks >= a) & (weeks <= b) for a, b in zip(c.date, c.end)])


def shop_cost(weeks, pouches):
    # Gold a roster pays a week for the event pouches sold on
    c = calendar().query("kind == 'pouches'")
    return pouches * KINDS / ROSTERS * (in_event(weeks) * c.price.fillna(0).to_numpy()[:, None]).max(0)


def releases(weeks):
    # Per week: log of the launch's arrival, and raid releases arrived since (a count)
    arrived = 1 - np.exp(-weeks_since(weeks, calendar().query("kind == 'raid'").date) / RAMP)
    return np.log(arrived[0]), arrived[1:]


def income(weeks, h0, gold=1.0):
    # Per week, of a roster: raid gold, each character's best 3 raids (raids after week h0 x `gold`); characters cutting gems; bound
    # books from the Netherworld; gold for the vambrace
    c, table = calendar().query("kind == 'raid'"), raids()
    pay = table.T.reindex(table.columns.union(weeks)).ffill().bfill().loc[weeks].to_numpy()
    raid, level, opened = table.index.get_level_values("raid"), table.index.get_level_values("level"), table.columns[table.notna().to_numpy().argmax(1)]
    opened = pd.Series(opened).groupby(raid).transform("min").to_numpy()
    pay = pay * np.where(opened >= weeks[h0 - 1] + pd.Timedelta(days=7), gold, 1)
    total = np.zeros((4, len(weeks)))
    for gap in GAPS:
        arrived, before = 1 - np.exp(-weeks_since(weeks, c.date) / (ALTS if gap else RAMP)), 0
        arrived[0] = 1
        for a, date, front in zip(arrived, c.date, c.level):
            can = (level <= front - gap) & (opened <= date)
            each = np.stack([(pay * (can & (raid == r))).max(1) for r in raid.unique()])
            ones, vambrace = np.ones(len(weeks)), max((1000 * k for lv, k in GAUNTLET.items() if lv <= front - gap), default=0)
            now = np.stack([np.sort(each, 0)[-3:].sum(0), ones * (front - gap >= 1700), ones * books_a_week(front - gap), ones * vambrace])
            total, before = total + a * (now - before), now
    age = weeks_since(weeks, [VAMBRACE])[0]
    return total[0], total[1] * (1 - np.exp(-weeks_since(weeks, [GRID])[0] / RAMP)), total[2] * (weeks >= NETHER), total[3] * (age > 0) * np.where(age > FULL, 0.5, 1)


def weeks_since(weeks, dates):
    # Per date and week: 1 in the week it falls in, 0 before
    return np.stack([np.maximum((weeks - d).days // 7 + 1, 0) for d in dates]).astype(float)


def catching_up(weeks):
    return 1 - np.exp(-weeks_since(weeks, [POWER])[0] / CAUGHT)


def ranking(line_sup, price_sup, spread_sup):
    # How far each support book's price is from the ranking by combat power, the four's mean aside
    gap = GAIN[~DPS] + spread_sup * line_sup - price_sup
    return gap - gap.mean(-1, keepdims=True)


def bound(cfg, weeks):
    # Per week: choice pouches a roster gets, and random bound books of each kind
    return cfg["pouch"] * 12 / 52.18 * (weeks >= ACT3), cfg["netherworld"] / KINDS * income(weeks, len(weeks))[2]


def fills(sold, owned):
    # What books sold add to -log(share of the book's users not done): each who finishes takes what bound books leave to buy
    return sold / (ROSTERS * usage() * (20 - np.minimum(owned, 19)))


def filled(cfg, weeks, y, sold):
    # Per training week and book: -log(share of its users not done), and bound books per user who isn't done
    choice, random = bound(cfg, weeks)
    owned = np.cumsum(choice[:, None] * dearest(y) + random[:, None], 0)
    return np.cumsum(fills(sold, owned), 0), owned


def line(done):
    # z(share of the book's users not done), lower the further down the line the next one stands
    return ndtri(np.exp(-done))


def level(weeks, h0, pouches, scenario=SCENARIO):
    # Per week: log of what the gold of a roster lets it pay, costs after week h0 x the scenario's
    gold, cutters, _, vambrace = income(weeks, h0, scenario["gold"])
    cutting = 1000 * CUTTING * cutters * np.where(np.arange(len(weeks)) >= h0, scenario["grid"], 1)
    costs = cutting + SHOP * shop_cost(weeks, pouches) + scenario["vambrace"] * vambrace
    return scenario["link"] * np.log(gold) + np.log(np.maximum(1 - costs / gold, LEAST))


def fit(cfg):
    price, drops, pouches = training(cfg)
    weeks, y, sold = price.index, price.to_numpy(), drops[:, None] * DROP + pouches[:, None]
    launch, later = releases(weeks)
    z = line(filled(cfg, weeks, y, sold)[0])
    late = catching_up(weeks)
    met = int((weeks < POWER).sum()) - 1  # the last week before the announcement, if it came
    with pm.Model():
        spread, spread_sup = pm.HalfNormal("spread", 1.5), pm.HalfNormal("spread_sup", 2)
        base, raid = pm.Normal("base", 8, 1), pm.Normal("raid", 0.2, 0.2)
        shock, noise = pm.HalfNormal("shock", 0.1), pm.HalfNormal("noise", 0.2)
        x = np.log(drops) - launch - base - raid * later.sum(0)
        pm.Potential("supply", pm.logp(pm.StudentT.dist(nu=4, mu=CARRY * x[:-1], sigma=noise), x[1:]).sum())
        m = (spread * DPS + spread_sup * ~DPS) * z + level(weeks, len(weeks), pouches)[:, None]
        if met < len(weeks) - 1:
            m = pm.math.concatenate([m[:, DPS], m[:, ~DPS] + late[:, None] * ranking(z[met, ~DPS], y[met, ~DPS], spread_sup)], axis=1)
        off = (y[START] - GAIN - m[START])[DPS]
        pm.Potential("first", pm.logp(pm.Normal.dist(0, 0.5), off - off.mean()).sum())
        d = (y[1:] - y[:-1]) - (m[1:] - m[:-1])
        dps, sup = d[START:, DPS], d[SETTLED:, ~DPS]
        pm.Potential("level", pm.logp(pm.StudentT.dist(nu=4, mu=0, sigma=shock), d[LEVEL:, DPS].mean(1)).sum())
        # supports as a group kept pace with DPS books though theirs fill up faster, which nothing here explains: their average drift
        # is taken out, or `spread_sup` bends to it
        gap = sup.mean(1) - d[SETTLED:, DPS].mean(1)
        pm.Potential("supports", pm.logp(pm.Normal.dist(0, shock), gap - gap.mean()).sum())
        for a in (dps, sup):
            pm.Potential(f"ratios_{'dps' if a is dps else 'sup'}", pm.logp(pm.Normal.dist(0, shock), a - a.mean(1, keepdims=True)).sum())
        t0 = time.time()
        idata = pm.sample(cfg["draws"], tune=cfg["tune"], chains=cfg["chains"], cores=1, random_seed=cfg["seed"], target_accept=0.9,
                          progressbar=False, compute_convergence_checks=False)
    k, nd = idata["posterior"]["spread"].shape
    draws = pd.DataFrame({"chain": np.repeat(np.arange(k), nd), "draw": np.tile(np.arange(nd), k)} | {v: idata["posterior"][v].values.ravel() for v in PARAMS})
    meta = {"seconds": round(time.time() - t0, 1), "weeks": len(weeks), "first": weeks[0].date(), "last": weeks[-1].date(),
            "divergences": int(idata["sample_stats"]["diverging"].sum())}
    return draws, az.summary(idata, var_names=PARAMS), meta


def forecast(draws, cfg, horizon, scenario=SCENARIO, k=1000, seed=0):
    # Simulated paths from the cutoff, week by week, as pouches follow each path's own prices. Dates and gold of later raids and
    # dates of events are known, their books are not. Returns log prices (path, week, book) and books sold of a kind with drop rate
    # 1 (path, week) after the cutoff; with the training weeks, books sold so far and books wanted so far at the reference week's
    # price (path, week, book). Wanted is worked back from the price: above the reference price, more is wanted than was sold. The
    # reference is the last training week without an event.
    price, drops, pouches = training(cfg)
    y, h0 = price.to_numpy(), len(price)
    n, nb = h0 + horizon, len(NAMES)
    weeks = pd.date_range(price.index[0], periods=n, freq="7D")
    ref = np.flatnonzero(pouches == 0)[-1]
    on = in_event(weeks)
    event = np.where(on[on[:, h0 - 1]].any(0), pouches[-1], EVENT * on.any(0))
    event[:h0] = pouches
    launch, later = releases(weeks)
    known = later[:, h0 - 1] > 0
    choice, random = bound({**cfg, **scenario}, weeks)
    pays, late = level(weeks, h0, event, scenario), catching_up(weeks)
    met = int((weeks < POWER).sum()) - 1
    p = {v: draws[v].to_numpy()[np.linspace(0, len(draws) - 1, k).astype(int)] for v in PARAMS}
    rng = np.random.default_rng(seed)
    jolt = lambda: np.clip(rng.standard_t(4, k), -10, 10)  # uncut, one draw in a billion brings a path 100,000 times the books

    books, done, owned, path = (np.empty((k, n, nb)) for _ in range(4))
    path[:, :h0], books[:, :h0] = y, drops[:, None] * DROP + pouches[:, None]
    done[:, :h0], owned[:, :h0] = filled(cfg, weeks[:h0], y, books[0, :h0])
    ls = p["base"][:, None] + launch + p["raid"][:, None] * (known + ~known * scenario["raid"]) @ later
    x = np.log(drops[-1]) - ls[:, h0 - 1]
    slope = p["spread"][:, None] * DPS + p["spread_sup"][:, None] * ~DPS

    def model(t):
        out = slope * line(done[:, t]) + pays[t]
        if t > met:
            out[:, ~DPS] += late[t] * ranking(line(done[:, met])[:, ~DPS], path[:, met][:, ~DPS], p["spread_sup"][:, None])
        return out

    before = model(h0 - 1)
    for t in range(h0, n):
        x = CARRY * x + p["noise"] * jolt()
        books[:, t] = np.exp(ls[:, t] + x)[:, None] * DROP + event[t]
        owned[:, t] = owned[:, t - 1] + choice[t] * dearest(path[:, t - 1]) + random[t]
        done[:, t] = done[:, t - 1] + fills(books[:, t], owned[:, t])
        after = model(t)
        shocks = jolt()[:, None] + rng.standard_normal((k, nb)) + rng.standard_normal(k)[:, None] * ~DPS
        path[:, t], before = path[:, t - 1] + after - before + p["shock"][:, None] * shocks, after

    sold = books.cumsum(1)
    at_ref = line(done) + (y[ref] - path) / slope[:, None]
    return {"weeks": weeks, "h0": h0, "ref": ref, "price": path[:, h0:], "supply": books[:, h0:, NAMES.index("Grudge")], "sold": sold,
            "wanted": sold - (done + log_ndtr(at_ref)) / fills(1, owned), "owned": owned, "need": 20 * ROSTERS * usage()}


def view(draws, cfg, scenario=SCENARIO):
    # What the page shows of the forecast to END: quantiles (5, 25, 50, 75, 95%) by week and book, all books together as one more
    # book, worth the reference week's prices
    f = forecast(draws, cfg, (END - pd.Timestamp(cfg["cutoff"])).days // 7, scenario)
    quant = lambda a: np.quantile(a, [0.05, 0.25, 0.5, 0.75, 0.95], axis=0)
    worth = np.exp(training(cfg)[0].iloc[f["ref"]].to_numpy())
    total = lambda a: quant(np.concatenate([a, (a * worth).sum(-1, keepdims=True)], axis=-1))
    return {"weeks": f["weeks"].to_numpy(), "h0": f["h0"], "ref": f["ref"], "price": np.exp(quant(f["price"])), "supply": quant(f["supply"]),
            "ratio": np.exp(np.median(f["price"] - f["price"][:, :, [NAMES.index("Grudge")]], axis=0)), "sold": total(f["sold"]),
            "wanted": total(f["wanted"]), "need": total(f["need"][None])[2], "owned": np.median(f["owned"], axis=0)}


def stored(cfg):
    # Folder of the fit with these settings, which holds its forecast too
    return RUNS / NAME / runs.run_id(cfg)


def run(cfg):
    # Fits, forecasts and stores both
    draws, summary, meta = fit(cfg)
    runs.save(NAME, cfg, draws, summary, meta)
    np.savez_compressed(stored(cfg) / "forecast.npz", **view(draws, cfg, {**SCENARIO, "pouch": cfg["pouch"], "netherworld": cfg["netherworld"]}))


def cutoffs():
    # Last day of each training week a fit can end with
    return [str(d.date()) for d in pd.date_range("2024-10-01", LOCK, freq="7D")]


def score(price, v):
    # The forecast's median against "price stays the same", on the weeks after the cutoff that may be read: rmse of the
    # level (mean log price over books) and of the ratios (each book against that mean), and the 90% band's coverage
    h0, q, rows = v["h0"], np.log(v["price"]), []
    y = price.reindex(pd.DatetimeIndex(v["weeks"])).to_numpy()
    last, rel, rms = y[h0 - 1], lambda a: a - a.mean(), lambda a: np.sqrt((a ** 2).mean())
    for i, a in enumerate(y[h0:]):
        if np.isfinite(a).all():
            lo, _, med, _, hi = q[:, i]
            rows.append({"week": i + 1, "from": pd.Timestamp(v["weeks"][h0 + i]).date(), "level error": abs((a - med).mean()), "same-price level error": abs((a - last).mean()),
                         "ratio rmse": rms(rel(a - med)), "same-ratio rmse": rms(rel(a - last)), "in 90% band": ((a > lo) & (a < hi)).mean()})
    return pd.DataFrame(rows)
