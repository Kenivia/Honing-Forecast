# Fits the relic book model at every weekly cutoff and stores the forecasts, for the slider on the page. Rerun it after changing the
# model or its data (from research/): python -m forecasting.relic_cutoffs [processes]
import os
import sys
from concurrent.futures import ProcessPoolExecutor

os.environ.setdefault("OMP_NUM_THREADS", "1")
from forecasting.models import relic as model  # noqa: E402


def one(cutoff):
    model.run({**model.DEFAULTS, "cutoff": cutoff})
    return cutoff


if __name__ == "__main__":
    with ProcessPoolExecutor(int(sys.argv[1]) if len(sys.argv) > 1 else 8) as pool:
        for i, cutoff in enumerate(pool.map(one, model.cutoffs())):
            print(i + 1, "of", len(model.cutoffs()), cutoff, flush=True)
