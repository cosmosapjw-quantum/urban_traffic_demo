set -eu
a=artifacts/q13_route_certification
q=results/q13_route_certification
c=crates/metroflow-control
{ git ls-files "$q" |grep -E '/(B0[01]|R[0-9]{2}|C0[1-9])/' ; printf '%s\n' "$a"/{contract.json,PLAN_1_5_1.json,raw/SHA256SUMS} "$c"/src/{q10_tdsp,q10_theory,bin/metroflow-q13-{compare,rows,policy},bin/metroflow-q10-product-integration}.rs crates/metroflow-rust/src/{fabric_eval,v1_road,v1_qim_engine}.rs "$c/tests/metroflow_boundary.rs"; }|sort -u|xargs sha256sum > "$a/candidate.sha256"
sha256sum "$a/candidate.sha256"
