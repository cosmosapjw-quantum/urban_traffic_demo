set -euo pipefail
test -e "$Q/C05/3/receipt.json"
r=$Q/C06/1
mkdir -p "$Y/rows"
for f in fresh witness; do test -e "$Y/$f" || ln -s "$W/$f" "$Y/$f"; done
for key in $(awk '$1~/legacy$/{print $2}' "$r/keys.tsv"|sort -u); do
  for ext in sha256 zst; do test -e "$Y/rows/$key.$ext" || ln "$W/rows/$key.$ext" "$Y/rows/$key.$ext"; done
done
bash "$r/rows.sh" "$B" "$N" "$OLD" "$Y"
bash "$r/compare.sh" "$B/metroflow-q13-compare" "$N" "$OLD" "$Y"
bash "$r/negative.sh" "$B/metroflow-q13-compare" "$N" "$Y" > "$Y/negative.log"
"$B/metroflow-q13-policy" "$Y" results/q10_release_recovery/C06/2/policy.json > "$Y/policy.json"
cmp "$Y/policy.json" "$W/policy.json"
while read -r label old; do
 key=$(cut -f2 "$Y/rows/$label.key")
 cmp "$Y/rows/$key.zst" "$W/rows/$old.zst"
 printf '%s\t%s\t%s\n' "$label" "$old" "$key"
done < "$r/keys.tsv" > "$Y/equivalence.tsv"
echo VERIFIED
