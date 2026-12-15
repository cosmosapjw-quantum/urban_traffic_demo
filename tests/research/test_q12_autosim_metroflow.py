"""Q12 MetroFlow AutoSim adapter: registered schemes and proposal checks (no AutoSim run)."""
import importlib.util
import json
import unittest
from fractions import Fraction
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location("q12_law", ROOT / "tools/perf/autosim_metroflow/law.py")
law = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(law)


def rollout(scheme, a, c, tau, p, steps):
    ns = {}
    exec(compile(law.program(scheme), scheme, "exec"), ns)
    return ns["rollout"](np.zeros((1, 1)), np.array([a, c, tau, p, 0.0]), 1.0, steps).reshape(-1)


class Q12AutosimLawTests(unittest.TestCase):
    def test_every_scheme_is_bit_exact_against_rationals(self):
        for a, c, tau, p, steps in [(0.75, 0.625, 24, 240, 300), (0.0, 0.5, 3, 10, 40), (2.0, 0.125, 0, 50, 120)]:
            want = [float(x) for x in law.truth(Fraction(a), Fraction(c), tau, p, steps)][1:]
            for scheme in law.SCHEMES:
                got = rollout(scheme, a, c, tau, p, steps)
                self.assertEqual([float(g) for g in got], want, scheme)

    def test_truth_is_the_min_plus_envelope(self):
        a, c, tau, p, steps = Fraction(7, 8), Fraction(1, 2), 5, 30, 80
        d = law.truth(a, c, tau, p, steps)
        arr = [a * min(max(t - tau, 0), p) for t in range(steps + 1)]
        for t in range(steps + 1):
            self.assertEqual(d[t], min(arr[s] + c * (t - s) for s in range(t + 1)))

    def test_proposals_outside_the_registered_schemes_are_refused(self):
        for bad in [{"mode": "Numerical", "scheme": "other"}, {"mode": "Closure", "scheme": "direct"},
                    {"mode": "Numerical", "scheme": "direct", "extra": 1}, "direct", None]:
            with self.assertRaises(ValueError):
                law.check_proposal(bad)
        self.assertEqual(law.check_proposal(json.loads('{"mode": "Numerical", "scheme": "prefix"}')), "prefix")


if __name__ == "__main__":
    unittest.main()
