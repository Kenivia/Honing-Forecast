"""Whole real stocks for the set search (README, "Owned stock"): python stocks.py writes results/stocks.json, two for each
account, from saved states (analytics, real3, dev half) of about its honing level: any one, and the most valuable."""
import json, pathlib, random, sys

HERE = pathlib.Path(__file__).parent
CP = HERE.parent / "combat power/cp_model"
sys.path.insert(0, str(CP))
import scenarios  # noqa: E402

rng, stock, out = random.Random(20261222), scenarios.stocks()["dev"], {}
for role in ("dps", "support"):
    for a in json.loads((CP / f"results/{role}.json").read_text(encoding="utf-8")):
        level, price = sum(a["model"]["start"][:6]) / 6, a["payload"]["materials"]
        near = sorted(stock, key=lambda s: abs(s[0] - level))[:8]
        own = [{k: [m["bound"] + m["roster"], m["tradable"]] for k, m in s[3].items() if k != "Gold"} for s in near]
        worth = lambda s: sum(sum(v) * price[k]["market_price"] for k, v in s.items())
        rich = max(own, key=worth)
        out[a["name"]] = [rng.choice([s for s in own if s is not rich]), rich]
(HERE / "results/stocks.json").write_text(json.dumps(out), encoding="utf-8")
print(len(out), "accounts")
