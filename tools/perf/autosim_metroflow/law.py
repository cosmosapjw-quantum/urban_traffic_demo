"""QIM point-queue law for the MetroFlow AutoSim adapter (Q12).

A bottleneck with service c (vehicles per step) receives the cumulative arrivals of an
upstream link, delayed by tau steps: A'(t) = a * min(t - tau, p)^+ for a pulse of p steps
at rate a. Starting empty, cumulative departures obey the point-queue law

    D(t) = min(A'(t), D(t-1) + c),  D(0) = A'(0) = 0,

whose unrolled form is the min-plus envelope D(t) = min_{s<=t} [A'(s) + c (t - s)]
= c t + min_{s<=t} (A'(s) - c s). The three Numerical schemes below compute the same
function. With dyadic a, c (multiples of 1/8) and |values| < 2^40 every float operation
is exact, so the schemes must agree bit for bit; the judge checks that against an exact
rational reference.
"""
from fractions import Fraction

SCHEMES = ("recurrence", "direct", "prefix")
FIELD = "departures"
# Alphabetical order equals the intended order, whichever order AutoSim registers them in.
SCALARS = ("a_rate", "b_capacity", "c_delay", "d_pulse", "e_t0")


def truth(a, c, tau, p, steps):
    """Exact cumulative departures D(0..steps) with Fractions."""
    a, c = Fraction(a), Fraction(c)
    arr = [a * min(max(t - tau, 0), p) for t in range(steps + 1)]
    d = [Fraction(0)]
    for t in range(1, steps + 1):
        d.append(min(arr[t], d[-1] + c))
    return d


def check_proposal(c):
    if not isinstance(c, dict) or set(c) != {"mode", "scheme"} or c["mode"] != "Numerical":
        raise ValueError("expected {'mode': 'Numerical', 'scheme': ...}")
    if c["scheme"] not in SCHEMES:
        raise ValueError("unknown scheme")
    return c["scheme"]


_BODY = {
    "recurrence": (
        "    d, out = float(np.asarray(initial_window)[-1].reshape(-1)[0]), []\n"
        "    for t in range(t0 + 1, t0 + n + 1):\n"
        "        d = min(arrivals(t), d + c)\n"
        "        out.append(d)\n"
    ),
    "direct": (
        "    out = []\n"
        "    for t in range(t0 + 1, t0 + n + 1):\n"
        "        out.append(min(arrivals(s) + c * (t - s) for s in range(t + 1)))\n"
    ),
    "prefix": (
        "    s = np.arange(t0 + n + 1, dtype=np.float64)\n"
        "    lag = np.clip(s - tau, 0.0, float(p))\n"
        "    env = np.minimum.accumulate(a * lag - c * s)\n"
        "    out = list(c * s[t0 + 1:] + env[t0 + 1:])\n"
    ),
}


def program(scheme):
    """Registered candidate source for one scheme (the only code that enters AutoSim)."""
    return f"""# MODEL-FAMILY: QIM point-queue bottleneck (MetroFlow)
# MODEL-SCHEME: {scheme}
# MODEL-STATE: cumulative departures
# MODEL-TERMS: delayed pulse arrivals, constant service
# FOUNDRY-MODE: Numerical
import numpy as np


def rollout(initial_window, scalars, dt, n_steps, static_fields=None):
    a, c, tau, p, t0 = (float(x) for x in np.asarray(scalars).reshape(-1)[:5])
    tau, p, t0, n = int(tau), int(p), int(t0), int(n_steps)

    def arrivals(t):
        return a * min(max(t - tau, 0), p)

{_BODY[scheme]}    return np.array(out, dtype=np.float64).reshape((n,) + np.asarray(initial_window).shape[1:])
"""
