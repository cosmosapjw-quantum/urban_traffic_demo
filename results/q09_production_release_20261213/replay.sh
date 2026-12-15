#!/usr/bin/env bash
set -euo pipefail

mode="${1:---check}"
if [ "$mode" != "--check" ] && [ "$mode" != "--pre-approval" ]; then
  echo "usage: $0 [--check|--pre-approval]" >&2
  exit 2
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
cd "$ROOT"

echo "[1/5] Verifying Q09 SHA256SUMS..."
if [ "$mode" = "--check" ]; then
  if [ ! -f "results/q09_production_release_20261213/SHA256SUMS" ]; then
    echo "  ERROR: results/q09_production_release_20261213/SHA256SUMS missing (fail-closed)" >&2
    exit 1
  fi
  (cd results/q09_production_release_20261213 && sha256sum -c SHA256SUMS >/dev/null)
  echo "  SHA256SUMS OK"
else
  echo "  pre-approval mode: skipping sealed SHA256SUMS check"
fi

echo "[2/5] Verifying Lean 4 kernel proofs and standard-axiom hygiene..."
LEAN_BIN_DIR="${ELAN_HOME:-$HOME/.elan}/bin"
if [ -x "$LEAN_BIN_DIR/lake" ] && [ -x "$LEAN_BIN_DIR/leanchecker" ]; then
  (
    export PATH="$LEAN_BIN_DIR:$PATH"
    cd formal/metroflow_qim_theorems
    lake build
    lake env leanchecker MetroflowQim.Theorems
    ax_out="$(lake env lean MetroflowQim/CheckAxioms.lean 2>&1)"
    python3 - "$ax_out" << 'PY'
import re, sys
out = sys.argv[1]
allowed = {"propext", "Classical.choice", "Quot.sound"}
lines = [l.strip() for l in out.splitlines() if "depends on axioms:" in l]
assert len(lines) >= 19, f"expected >= 19 #print axioms outputs, got {len(lines)}"
for line in lines:
    m = re.search(r"\[(.*)\]", line)
    assert m, f"cannot parse axiom list: {line}"
    axioms = {a.strip() for a in m.group(1).split(",") if a.strip()}
    bad = axioms - allowed
    assert not bad, f"non-standard axioms detected in {line}: {bad}"
assert "sorryAx" not in out and "warning:" not in out.lower(), f"axiom hygiene failed:\n{out}"
PY
  )
  echo "  Lean 4.36.0 kernel + standard-axiom check OK (19 theorems)"
else
  echo "  ERROR: lake/leanchecker not found at $LEAN_BIN_DIR (fail-closed)" >&2
  exit 1
fi

echo "[3/5] Running off-host clean-room metroflow plan validate..."
HOME=/nonexistent_cleanroom_home target/release/metroflow plan validate --root . >/dev/null
echo "  PLAN v1.5.0 off-host validate OK"

echo "[4/5] Running Q06/Q08 legacy governance validators..."
python3 tools/research/q06_check_docs.py . >/dev/null
python3 tools/research/q08_validate_design_package.py . >/dev/null
echo "  Q06/Q08 governance validators OK"

echo "[5/5] Running native Q09 production auditor..."
if [ "$mode" = "--check" ]; then
  target/release/metroflow-q09-production-audit --root . --require-approved >/dev/null
  echo "replay.sh --check PASSED"
else
  target/release/metroflow-q09-production-audit --root . >/dev/null
  echo "replay.sh --pre-approval PASSED"
fi
