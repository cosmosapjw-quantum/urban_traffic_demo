#!/bin/bash
set -euo pipefail
cd ~/metroflow_akm4_execution_20261130
a=artifacts/akm4_native_economy_20261130
raw=$(cat "$a/C01_raw_dir.txt")
b="$HOME/research_backups/metroflow_akm4_e8_fixed_nodes_20261130"
printf 'rep\tworkload\tvariant\twall_s\tmax_rss_kib\n' > "$a/C08_timings.tsv"
one() {
 local rep="$1" work="$2" variant="$3" cap="$4" ref="$5";shift 5
 local tag="$work-$variant-$rep"
 timeout 180 /usr/bin/time -f '%e %M' -o "$raw/$tag.time" prlimit --as="$cap" -- "$@" > "$raw/$tag.json" 2> "$raw/$tag.stderr"
 cmp "$raw/$tag.json" "$ref"
 read -r wall rss < "$raw/$tag.time"
 printf '%s\t%s\t%s\t%s\t%s\n' "$rep" "$work" "$variant" "$wall" "$rss" >> "$a/C08_timings.tsv"
 printf 'PASS %s %s s %s KiB\n' "$tag" "$wall" "$rss"
}
for rep in 1 2 3;do
 if test "$rep" = 2;then modes=(parallel4 auto scalar baseline);else modes=(baseline scalar auto parallel4);fi
 for mode in "${modes[@]}";do
  case "$mode" in
   baseline) one "$rep" e1 "$mode" 2147483648 "$raw/e1_base.json" "$b/metroflow-akm4-e1" matrix;;
   scalar) one "$rep" e1 "$mode" 2147483648 "$raw/e1_base.json" target/release/metroflow-akm4-e1 matrix-scalar;;
   auto) one "$rep" e1 "$mode" 2147483648 "$raw/e1_base.json" target/release/metroflow-akm4-e1 matrix;;
   parallel4) one "$rep" e1 "$mode" 2147483648 "$raw/e1_base.json" target/release/metroflow-akm4-e1 matrix-parallel 4;;
  esac
 done
 if test "$rep" = 2;then modes=(rust4 rust2 rust1 python);else modes=(python rust1 rust2 rust4);fi
 for mode in "${modes[@]}";do
  if test "$mode" = python;then
   one "$rep" e7 "$mode" 6442450944 "$raw/e7_python.json" python3 artifacts/akm4_existing_e7_20261130/C08_independent.py
  else
   one "$rep" e7 "$mode" 6442450944 "$raw/e7_rust1.json" target/release/metroflow-akm4-e7 audit . "${mode#rust}"
  fi
 done
done
