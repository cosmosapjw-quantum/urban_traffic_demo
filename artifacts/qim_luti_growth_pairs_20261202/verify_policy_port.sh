#!/usr/bin/env bash
# One explicit archival Python oracle. All new policy and scientific calculations run in Rust.
set -euo pipefail
if [[ $# -ne 3 ]]; then echo 'usage: verify_policy_port.sh COMPLETE_ARCHIVE_PARENT NATIVE_BINARY NEW_OUTPUT' >&2; exit 2; fi
archive=$(realpath "$1")
binary=$(realpath "$2")
out=$(realpath -m "$3")
mkdir "$out"
repo=$(cd "$(dirname "$0")/../.." && pwd -P)
git -C "$repo" show 4c3e3b6fc38ac263d0475589626a2b1a762da3b1:artifacts/qim_luti_feedback_20261202/scripts/policy_compare.py > "$out/oracle.py"
names=(pC3_ah pC3_ah_bridge pC3_ah_thru10 pC3_ah_thru10_cross2 pC3_ah_x5 pC3_prior_load)
for n in 1 2 3; do
    /usr/bin/time -f '%e %U %S %M' -o "$out/python-$n.time" python3 "$out/oracle.py" "$archive" "$out/oracle-$n.json" "${names[@]}" > "$out/oracle-$n.stdout"
    for w in 1 4; do
        RAYON_NUM_THREADS=$w /usr/bin/time -f '%e %U %S %M' -o "$out/rust-$w-$n.time" "$binary" "$archive" "${names[@]}" > "$out/rust-$w-$n.json"
        cmp "$out/rust-1-1.json" "$out/rust-$w-$n.json"
    done
done
python3 - "$out" <<'PY'
# Independent validation of original fields only. Native v1 adds named support and exact count fields.
import json, math, pathlib, sys
p = pathlib.Path(sys.argv[1])
a = json.loads((p/'oracle-1.json').read_bytes())
b = json.loads((p/'rust-1-1.json').read_bytes())
stats = {"compared": 0, "numbers": 0, "max_absolute_numeric_difference": 0}
def compare(x, y, key):
    if isinstance(x, dict):
        for k,v in x.items():
            compare(v, y[k], key+[k])
    elif isinstance(x, list):
        assert len(x) == len(y), key
        for i,(u,v) in enumerate(zip(x,y)):
            compare(u,v,key+[i])
    else:
        stats["compared"] += 1
        if isinstance(x,(int,float)):
            err=abs(x-y)
            assert math.isclose(x,y,rel_tol=1e-13,abs_tol=1e-15), (key,x,y)
            stats["numbers"] += 1
            stats["max_absolute_numeric_difference"]=max(stats["max_absolute_numeric_difference"], err)
        else:
            assert x==y, (key,x,y)
compare(a,b,[])
stats["campaigns"] = len(a['epochs'])
stats["epochs"] = sum(len(v) for v in a['epochs'].values())
stats["timings"]={f.stem:list(map(float,f.read_text().split())) for f in sorted(p.glob("*.time"))}
stats["timing_columns"]=["wall_s","user_s","system_s","max_rss_kib"]
(p/"differential.json").write_text(json.dumps(stats,indent=2)+"\n")
print(json.dumps(stats))
PY
