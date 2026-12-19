set -eu
cd formal/metroflow_qim_theorems
lake build
lake build MetroflowQim.Q10Theorems MetroflowQim.Q13
for m in Theorems Q10Theorems Q13; do lake env leanchecker MetroflowQim.$m; done
for f in CheckAxioms Q10CheckAxioms Q13CheckAxioms; do lake env lean MetroflowQim/$f.lean; done
