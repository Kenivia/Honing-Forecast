# Grid sweep of the player simulation (AI notes/Forecasting/Simulation.md): per setting the progression error against
# lostark.bible (share at or above each 10-ilvl bin, both regions averaged), NAE's model gaps and the share of active
# character-weeks with a commitment, one row each in
# runs/sweeps/<name>.csv; resumable. Usage: python -m forecasting.sim_sweep <name> <players> <grid.json>, the grid
# {parameter: [values]} over simulation.DEFAULTS
import itertools
import json
import shutil
import subprocess
import sys
import time
from pathlib import Path

import numpy as np
import pandas as pd

from forecasting import sim_inputs
from forecasting.data import ROOT, RUNS, load
from forecasting.models import simulation as sm

OUT = RUNS / "sweeps" / sys.argv[1]
AGENTS = int(sys.argv[2])
GRID = json.loads(Path(sys.argv[3]).read_text())  # {param: [values]}
OUT.parent.mkdir(parents=True, exist_ok=True)
TMP = RUNS / "sweeps" / f"_tmp_{sys.argv[1]}"
obs = sm.observed(load())
done = pd.read_csv(OUT.with_suffix(".csv")) if OUT.with_suffix(".csv").exists() else pd.DataFrame()
keys = list(GRID)
seen = {tuple(json.dumps(r[k]) if isinstance(r[k], list) else r[k] for k in keys) for _, r in done.iterrows()} if len(done) else set()
combos = list(itertools.product(*GRID.values()))
print(len(combos), "settings,", len(seen), "done", flush=True)
t0 = time.time()
for n, combo in enumerate(combos):
    p = dict(zip(keys, combo))
    key = tuple(json.dumps(v) if isinstance(v, list) else v for v in combo)
    if key in seen:
        continue
    cfg = {**sm.DEFAULTS, **p, "agents": AGENTS, "inputs": str(sim_inputs.OUT), "out": str(TMP)}
    TMP.mkdir(parents=True, exist_ok=True)
    (TMP / "cfg.json").write_text(json.dumps(cfg))
    subprocess.run([str(sm.BIN), str(TMP / "cfg.json")], cwd=ROOT, check=True, capture_output=True)
    steps = pd.read_csv(TMP / "steps.csv", parse_dates=["week"])
    spent = pd.read_csv(TMP / "spent.csv")
    il = pd.read_csv(TMP / "ilvl.csv", parse_dates=["week"])
    m = sm.fit(il, obs)
    row = {k: (json.dumps(v) if isinstance(v, list) else v) for k, v in p.items()}
    row.update({"rms": float(np.sqrt((m.d ** 2).mean())), "bias": float(m.d.mean())})
    for b, g in m.groupby("ilvl"):
        row[f"rms_{b}"] = float(np.sqrt((g.d ** 2).mean()))
    g = spent[spent.region == "nae"].groupby("model").gold.sum()
    row.update({"gold_c": g["c"], "b_c": g["b"] / g["c"] if g["c"] else np.nan, "a_c": g["a"] / g["c"] if g["c"] else np.nan})
    row["commits"] = steps[(steps.model == "c") & (steps.region == "nae")].commits.sum()
    c = il[il.model == "c"]
    for name, part in (("1730+", c[c.ilvl >= 1730]), ("below", c[c.ilvl < 1730])):
        row[f"commit_share_{name}"] = part.committing.sum() / part.active.sum()  # active character-weeks with a commitment
    pd.DataFrame([row]).to_csv(OUT.with_suffix(".csv"), mode="a", header=not OUT.with_suffix(".csv").exists(), index=False)
    if n % 20 == 0:
        print(n, "of", len(combos), f"{time.time() - t0:.0f} s", flush=True)
shutil.rmtree(TMP, ignore_errors=True)
print("done", flush=True)
