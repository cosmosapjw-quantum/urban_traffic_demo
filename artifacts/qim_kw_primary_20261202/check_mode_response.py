#!/usr/bin/env python3
"""Independent Decimal check of the three real, all-observed, all-served test cases."""
import json
from decimal import Decimal, localcontext
from pathlib import Path
import sys

def run(root):
    peak = Decimal(0)
    count = 0
    with localcontext() as ctx:
        ctx.prec = 60
        for city in ("valley", "river", "coastal"):
            case = root / city
            arm = case / "adaptive" if (case / "adaptive").is_dir() else case
            for step in (1, 2):
                prev = case/"base-access.json" if step == 1 else arm/"day_1-access.json"
                a = json.loads(prev.read_text(), parse_float=Decimal)
                report = json.loads((arm/f"choice_{step}"/"update.json").read_text(), parse_float=Decimal)["policy"]
                assert all(report["physically_available"])
                weights = []
                for i, names in enumerate((("car",),("transit",),("walk","bike"))):
                    requested = sum(sum(a["full"]["requests_by_release_hour"][n]) for n in names)
                    completed = [a["realized"]["outward_by_mode"][n] for n in names]
                    persons = sum(m["persons"] for m in completed)
                    observed = sum(m["persons"] * (m["mean_door_to_door_s"] or 0) for m in completed)
                    cost = (observed + (requested-persons)*report["failure_cost_s"])/requested
                    assert abs(cost-report["observed_cost_s"][i]) <= Decimal("1e-10")
                    weights.append(report["previous_shares"][i]*(-cost/report["theta_s"]).exp())
                for prior,weight,actual in zip(report["previous_shares"],weights,report["next_shares"]):
                    reference = (prior+weight/sum(weights))/2
                    error = abs(reference-actual)
                    assert error <= Decimal("1e-14")
                    peak = max(peak,error)
                    count += 1
    print(json.dumps({"decimal_precision":60,"shares_compared":count,"max_absolute_error":str(peak)}))

if __name__ == "__main__":
    run(Path(sys.argv[1]))
