# Player simulation (crates/simulation, AI notes/Forecasting/Simulation.md): runs the binary on sim_inputs.json and
# keeps each run in runs/simulation/<id>/ (config.json, meta.json and the binary's CSVs)
import hashlib
import json
import subprocess
import time

import pandas as pd

from forecasting import population, sim_inputs
from forecasting.data import ROOT, RUNS
from forecasting.runs import run_id

NAME = "simulation"
BIN = ROOT / "target" / "release" / "hf-simulation.exe"
DEFAULTS = {"agents": 100000, "seed": 0, "q_mix": [[0.9, 0.7], [0.5, 0.3]], "income_mix": [[1.0, 1.0]], "pool": 1024,
            "check": 256, "commit": "uniform", "start_rule": "age", "start_gold_weeks": 10, "age_cap": 52,
            "zero_labels": ["Shards", "Fusion", "Serca Fusion"], "active_scale": 0.2, "active_top": 0.9,
            "park_1640": 0.0, "park_1730": 0.0, "dropout": 0.0, "arrivals": 0.005, "arrive_from": 1680, "top_gold": 1.0,
            "regions": ["nae", "euc"]}
MODELS = {"c": "c: q rule", "b": "b: no selection", "a": "a: mean stock", "0": "0: nothing owned"}


def run(cfg, df=None):
    # inputs rebuilt when df is given; a run is keyed by its config and the inputs' hash
    if df is not None or not sim_inputs.OUT.exists():
        from forecasting.data import load
        sim_inputs.build(df if df is not None else load())
    subprocess.run(["cargo", "build", "--release", "-p", "hf-simulation"], cwd=ROOT, check=True, capture_output=True)
    cfg = {**DEFAULTS, **cfg, "inputs_hash": hashlib.sha1(sim_inputs.OUT.read_bytes()).hexdigest()[:12]}
    path = RUNS / NAME / run_id(cfg)
    path.mkdir(parents=True, exist_ok=True)
    (path / "config.json").write_text(json.dumps(cfg, indent=1))
    t = time.time()
    (path / "bin_config.json").write_text(json.dumps({**cfg, "inputs": str(sim_inputs.OUT), "out": str(path)}))
    subprocess.run([str(BIN), str(path / "bin_config.json")], cwd=ROOT, check=True, capture_output=True)
    meta = {"seconds": round(time.time() - t, 2), **json.loads((path / "timing.json").read_text())}
    (path / "meta.json").write_text(json.dumps(meta, indent=1))
    return path.name


def load(rid):
    path = RUNS / NAME / rid
    read = lambda f: pd.read_csv(path / f, parse_dates=["week"])
    return {"config": json.loads((path / "config.json").read_text()), "meta": json.loads((path / "meta.json").read_text()),
            "bought": read("bought.csv"), "spent": read("spent.csv"), "steps": read("steps.csv"), "pools": read("pools.csv"),
            "ilvl": read("ilvl.csv"), "ages": pd.read_csv(path / "ages.csv")}


def observed(df):
    # lostark.bible's share of 1640+ characters at or above each 10-ilvl bin (1650 to 1790) by window week
    weeks = pd.to_datetime(json.loads(sim_inputs.OUT.read_text())["weeks"])
    w = population.weekly(df)
    w = w.loc[[x for x in weeks if x in w.index]]
    o = w.div(w[1640], axis=0)[[b for b in w.columns if 1650 <= b <= 1790]]
    return o.stack().dropna().rename("share").rename_axis(["week", "ilvl"]).reset_index()


def simulated(ilvl, model="c"):
    # the run's share at or above each 10-ilvl bin by region and week
    s = ilvl[ilvl.model == model].pivot_table(index=["region", "week"], columns="ilvl", values="at")
    s = s.div(s.sum(axis=1), axis=0)  # arrivals grow the population
    return s.iloc[:, ::-1].cumsum(axis=1).iloc[:, ::-1].stack().rename("share").reset_index()


def fit(ilvl, obs):
    # simulated (both regions averaged) against observed shares: one row per week and bin, d = sim - obs
    sim = simulated(ilvl).groupby(["week", "ilvl"]).share.mean().reset_index()
    m = obs.merge(sim, on=["week", "ilvl"], suffixes=("_obs", "_sim"))
    return m.assign(d=m.share_sim - m.share_obs)
