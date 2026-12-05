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
            "check": 256, "start_gold_weeks": 10, "park_1640": 0.0, "park_1730": 0.0, "dropout": 0.0, "arrivals": 0.0,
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
            "bought": read("bought.csv"), "spent": read("spent.csv"), "steps": read("steps.csv"), "pools": read("pools.csv")}


def observed(df):
    # lostark.bible's share of 1640+ characters at or above each step's item level by window week (NaN without data)
    inputs = json.loads(sim_inputs.OUT.read_text())
    w = population.weekly(df)
    rows = []
    for week in pd.to_datetime(inputs["weeks"]):
        if week not in w.index:
            continue
        base = population.at(w.loc[week], 1640)
        for i, st in enumerate(inputs["steps"]):
            rows.append((week, i, st["name"], population.at(w.loc[week], st["ilvl"]) / base))
    return pd.DataFrame(rows, columns=["week", "step", "name", "share"])


def simulated(steps, model="c"):
    # the run's share at or above each step's item level (past the step) by week
    s = steps[steps.model == model].pivot_table(index=["region", "week"], columns="step", values="at")
    s = s.div(s.sum(axis=1), axis=0)  # arrivals grow the population
    past = s.iloc[:, ::-1].cumsum(axis=1).iloc[:, ::-1].shift(-1, axis=1).fillna(0.0)
    return past.stack().rename("share").reset_index()
