# Fitted runs on disk, one folder each: research/forecasting/runs/<model>/<id>/ config.json, meta.json, draws.parquet, summary.csv
# Any backend may write a run in this layout; the GUI only reads it
import hashlib
import json

import pandas as pd

from forecasting.data import RUNS


def run_id(cfg):
    return hashlib.sha1(json.dumps(cfg, sort_keys=True, default=str).encode()).hexdigest()[:12]


def save(model, cfg, draws, summary, meta):
    path = RUNS / model / run_id(cfg)
    path.mkdir(parents=True, exist_ok=True)
    (path / "config.json").write_text(json.dumps(cfg, indent=1, default=str))
    (path / "meta.json").write_text(json.dumps(meta, indent=1, default=str))
    draws.to_parquet(path / "draws.parquet", index=False)
    summary.to_csv(path / "summary.csv")
    return run_id(cfg)


def listing(model):
    rows = []
    for p in sorted((RUNS / model).glob("*/meta.json")):
        rows.append({"id": p.parent.name, **json.loads((p.parent / "config.json").read_text()), **json.loads(p.read_text())})
    return pd.DataFrame(rows)


def load(model, rid):
    path = RUNS / model / rid
    return (json.loads((path / "config.json").read_text()), json.loads((path / "meta.json").read_text()),
            pd.read_parquet(path / "draws.parquet"), pd.read_csv(path / "summary.csv", index_col=0))
