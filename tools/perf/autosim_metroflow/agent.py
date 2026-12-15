#!/usr/bin/python3
"""Scripted AutoSim agent for the MetroFlow point-queue problem (Q12).

Only the registered, precompiled programs in programs.json enter the job; the agent never
writes code of its own. Adapted from the Foundry REC agent (scripted, no model inference).
"""
from pathlib import Path
import json
import re
import sys

DATASET = "mfq"
prompt = sys.stdin.read()
first = prompt.strip().splitlines()[0] if prompt.strip() else ""
folder = Path(__file__).resolve().parent
proposals = json.loads((folder / "programs.json").read_text())
ids = sorted(set(re.findall(rf"\b{DATASET}-[sv]\d+\b", prompt)), key=lambda x: int(x.split("-")[1][1:]))
parent = ids[-1] if ids else None
cursor = folder / "cursor"
i = int(cursor.read_text()) if cursor.exists() else 0
if first.startswith("# Review the work so far"):
    print("### DESCRIPTION\nQIM point-queue bottleneck, exact dyadic data.\n\n### SELECTION\n"
          "Check the next registered numerical scheme.\n\n### CHANGE\nreplace_mechanism: same law, "
          "another scheme.\n\n### PARENT\n" + (parent or "none"))
elif first.startswith(("# Write the summary for", "# Record what was tried")):
    Path("reply.md").write_text(
        "Registered numerical scheme for a fixed MetroFlow queue law.\n\n"
        "STRUCTURE: family=point-queue; scheme=discrete; state=departures; terms=arrivals,service; mechanistic=yes\n"
        "MODEL-KIND: replace_mechanism\nDECLARATION: registered scheme only, no free code\n")
else:
    p = proposals[i]
    if "candidate.json" in prompt:
        Path("candidate.json").write_text(json.dumps({"schema": "autosim.candidate-choice/v1", "kind": "inline"}))
    if "proposal.json" in prompt:
        obs = sorted(set(re.findall(rf"\b{DATASET}-o-[0-9a-f]{{8,}}\b", prompt)))[:2]
        Path("proposal.json").write_text(json.dumps({
            "parentSimulationIds": [parent] if parent else [],
            "observationIds": obs or ["none"],
            "hypothesis": "The same point-queue law, computed by another registered scheme, gives the same departures.",
            "change": p["label"], "expectedChanges": {"valRmse": "unchanged"}}))
    prefix = f"# PARENT: {parent}\n" if parent and "proposal.json" in prompt else ""
    Path("simulation.py").write_text(prefix + p["program"])
    cursor.write_text(str(i + 1))
