# Kalman filter of a local level (random walk) plus a fixed weekday effect; NaN = no observation that day
import numpy as np
from numba import njit


@njit(cache=True)
def run(y, dow, season, q, r):
    # q, r: variances of the level's daily step and of the observation noise
    # Returns log likelihood (first observation diffuse), one-step prediction mean / variance, filtered level mean / variance
    n = len(y)
    m_pred, f, m, p = np.empty(n), np.empty(n), np.empty(n), np.empty(n)
    mm, pp, ll, started = 0.0, 1e6, 0.0, False
    for t in range(n):
        if started:
            pp += q
        m_pred[t] = mm + season[dow[t]]
        f[t] = pp + r
        if not np.isnan(y[t]):
            v = y[t] - m_pred[t]
            if started:
                ll += -0.5 * (np.log(2 * np.pi * f[t]) + v * v / f[t])
            k = pp / f[t]
            mm += k * v
            pp *= 1 - k
            started = True
        m[t], p[t] = mm, pp
    return ll, m_pred, f, m, p
