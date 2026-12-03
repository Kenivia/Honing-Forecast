# Model 1, the baseline: log price = hidden level (a random walk) + weekday effect + noise.
# Likelihood by Kalman filter (forecasting/kalman.py) through a black-box Op, sampled with PyMC's Metropolis
import time

import arviz as az
import numpy as np
import pandas as pd
import pymc as pm
import pytensor.tensor as pt
from pytensor.graph.basic import Apply
from pytensor.graph.op import Op
from scipy.special import logsumexp, ndtr

from forecasting import kalman
from forecasting.data import daily, spikes

NAME = "baseline"
WEEKDAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
PARAMS = ["sigma_level", "sigma_obs"] + [f"weekday_{i}" for i in range(7)]
DEFAULTS = {
    "model": NAME, "source": "loa-buddy daily", "region": "euc", "item": "destiny-destruction-stone", "metric": "avg",
    "start": None, "cutoff": None, "spike_jump": 0.4, "spike_back": 0.3,
    "prior_level": 0.1, "prior_obs": 0.1, "prior_season": 0.05,
    "draws": 3000, "tune": 3000, "chains": 4, "seed": 0,
}


def series(df, cfg):
    # Log price per day from cfg's start: raw, spike flag, and y (raw with spikes removed)
    raw = np.log(daily(df, cfg["source"], cfg["region"], cfg["item"], cfg["metric"]))
    if cfg["start"]:
        raw = raw[pd.Timestamp(cfg["start"]):]
    raw = raw[raw.first_valid_index():]
    spike = spikes(raw, cfg["spike_jump"], cfg["spike_back"])
    return pd.DataFrame({"raw": raw, "spike": spike, "y": raw.where(~spike)})


class LogLike(Op):
    def __init__(self, y, dow):
        self.y, self.dow = y, dow

    def make_node(self, sigma_level, sigma_obs, weekday):
        return Apply(self, [pt.as_tensor_variable(x) for x in (sigma_level, sigma_obs, weekday)], [pt.dscalar()])

    def perform(self, node, inputs, outputs):
        sl, so, wd = inputs
        outputs[0][0] = np.asarray(kalman.run(self.y, self.dow, wd, float(sl) ** 2, float(so) ** 2)[0])


def fit(df, cfg):
    s = series(df, cfg)
    train = s[s.index <= pd.Timestamp(cfg["cutoff"])]
    y, dow = train["y"].to_numpy(float), train.index.dayofweek.to_numpy(np.int64)
    with pm.Model():
        sl = pm.HalfNormal("sigma_level", cfg["prior_level"])
        so = pm.HalfNormal("sigma_obs", cfg["prior_obs"])
        wd = pm.ZeroSumNormal("weekday", cfg["prior_season"], shape=7)
        pm.Potential("loglik", LogLike(y, dow)(sl, so, wd))
        t0 = time.time()
        idata = pm.sample(cfg["draws"], tune=cfg["tune"], chains=cfg["chains"], cores=1, step=pm.Metropolis(),
                          random_seed=cfg["seed"], progressbar=False, compute_convergence_checks=False)
    post = idata["posterior"]
    c, n = post["sigma_level"].shape
    draws = pd.DataFrame({"chain": np.repeat(np.arange(c), n), "draw": np.tile(np.arange(n), c),
                          "sigma_level": post["sigma_level"].values.ravel(), "sigma_obs": post["sigma_obs"].values.ravel()})
    wdv = post["weekday"].values.reshape(-1, 7)
    for i in range(7):
        draws[f"weekday_{i}"] = wdv[:, i]
    summary = az.summary(idata, var_names=["sigma_level", "sigma_obs", "weekday"])
    meta = {"seconds": round(time.time() - t0, 1), "train_days": int(np.isfinite(y).sum()), "spikes": int(s["spike"].sum()),
            "first": s.index[0].date(), "last": s.index[-1].date()}
    return draws, summary, meta


def states(draws, s, k=200):
    # Filter the whole series (training and after) under k posterior draws; arrays are (draw, day)
    d = draws.iloc[np.linspace(0, len(draws) - 1, min(k, len(draws))).astype(int)]
    y, dow = s["y"].to_numpy(float), s.index.dayofweek.to_numpy(np.int64)
    season = d[[f"weekday_{i}" for i in range(7)]].to_numpy()
    q, r = d["sigma_level"].to_numpy() ** 2, d["sigma_obs"].to_numpy() ** 2
    out = [kalman.run(y, dow, season[j], q[j], r[j]) for j in range(len(d))]
    return {"y": y, "dow": dow, "index": s.index, "season": season, "q": q, "r": r,
            "m": np.stack([o[3] for o in out]), "p": np.stack([o[4] for o in out])}


def predictive(st, t, h):
    # Per draw mean and sd of log price h days after day index t (t an int or an array)
    mu = st["m"][:, t] + st["season"][:, (st["dow"][t] + h) % 7]
    var = st["p"][:, t] + (h * st["q"] + st["r"]).reshape((-1,) + (1,) * np.ndim(t))
    return mu, np.sqrt(var)


def level(st):
    # Filtered level, mixed over draws: mean and 5% / 95%
    mean = st["m"].mean(0)
    sd = np.sqrt(st["p"].mean(0) + st["m"].var(0))
    return pd.DataFrame({"mean": mean, "lo": mean - 1.645 * sd, "hi": mean + 1.645 * sd}, index=st["index"])


def forecast(st, t, horizon, per_draw=20, seed=0):
    # Quantiles of log price for the `horizon` days after day index t
    rng = np.random.default_rng(seed)
    rows = []
    for h in range(1, horizon + 1):
        mu, sd = predictive(st, t, h)
        x = (mu[:, None] + sd[:, None] * rng.standard_normal((len(mu), per_draw))).ravel()
        rows.append(np.quantile(x, [0.05, 0.25, 0.5, 0.75, 0.95]))
    idx = st["index"][t] + pd.to_timedelta(np.arange(1, horizon + 1), "D")
    return pd.DataFrame(rows, index=idx, columns=["q05", "q25", "q50", "q75", "q95"])


def evaluate(st, first, horizon):
    # Forecasts from every observed day from index `first` on, parameters fixed, level updated by the filter.
    # Per horizon: errors of the mixture mean against the naive forecast (last observed), interval coverage, log score
    y, rows = st["y"], []
    for h in range(1, horizon + 1):
        t = np.arange(first, len(y) - h)
        t = t[np.isfinite(y[t]) & np.isfinite(y[t + h])]
        if not len(t):
            continue
        mu, sd = predictive(st, t, h)
        tgt = y[t + h]
        e, naive = tgt - mu.mean(0), tgt - y[t]
        z = (tgt - mu) / sd
        pit = ndtr(z).mean(0)
        ls = logsumexp(-0.5 * z ** 2 - np.log(sd) - 0.5 * np.log(2 * np.pi), axis=0) - np.log(len(mu))
        rows.append({"h": h, "n": len(t), "rmse %": 100 * np.sqrt((e ** 2).mean()), "naive rmse %": 100 * np.sqrt((naive ** 2).mean()),
                     "mae %": 100 * np.abs(e).mean(), "naive mae %": 100 * np.abs(naive).mean(),
                     "cover 50%": (np.abs(pit - 0.5) < 0.25).mean(), "cover 90%": (np.abs(pit - 0.5) < 0.45).mean(), "log score": ls.mean()})
    return pd.DataFrame(rows).set_index("h") if rows else pd.DataFrame()
