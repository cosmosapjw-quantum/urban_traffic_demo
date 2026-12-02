#!/usr/bin/env python3
"""Independent exact-arithmetic test oracle for an existing four-arm numerical receipt."""
from fractions import Fraction
import json
from pathlib import Path
import sys


def main():
    root, receipt = map(Path, sys.argv[1:])
    output = json.loads(receipt.read_bytes())
    targets = [output[key]["id"] for key in ("block_a", "block_b")]
    scores = [[], [], []]
    for name in ("neither", "only_a", "only_b", "both"):
        rows = json.loads((root / name / "access_1.json").read_bytes())["full"]["rows"]
        total = sum(int(row["requested"]) for row in rows)
        observed = [r for r in rows if not r["no_observation"]]
        scores[0].append(sum(Fraction(r["impedance_mean"]) * int(r["requested"])
                             for r in observed) / total)
        by_id = {r["block"]: r for r in rows}
        for series, block_id in zip(scores[1:], targets):
            m = by_id[block_id].get("impedance_mean")
            series.append(None if m is None else Fraction(m))
    def delta(x, y):
        return None if x is None or y is None else x-y
    def check(x, y):
        if x is None:
            assert y is None
            return Fraction(0)
        error = abs(x-Fraction(y))
        assert error <= Fraction(1, 10**13), (float(x), y)
        return error
    max_error = Fraction(0)
    fields = ("a_at_b_off", "a_at_b_on", "b_at_a_off", "b_at_a_on", "interaction")
    for vals, block in zip(scores, (output["city"],output["block_a"]["effects"],output["block_b"]["effects"])):
        v00,v10,v01,v11 = vals
        reference = [delta(v10,v00),delta(v11,v01),delta(v01,v00),delta(v11,v10)]
        reference.append(delta(reference[1],reference[0]))
        for x,y in zip(vals+reference,block["scores_00_10_01_11"]+[block[f] for f in fields]):
            max_error = max(max_error,check(x,y))
    print(json.dumps({"arm_values_and_contrasts_checked":27, "max_absolute_difference":float(max_error)}))


if __name__ == "__main__":
    main()
