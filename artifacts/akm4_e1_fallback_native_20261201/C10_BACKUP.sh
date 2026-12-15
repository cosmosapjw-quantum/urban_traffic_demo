#!/bin/bash
# Preservation/restoration only; scientific disposition is C10_DISPOSITION.json.
# Usage: bash metroflow_akm4_e1_fallback_native_backup_20261201.sh FINAL_HEAD
# Prepared for C10 execution; this script deliberately requires all 20 stage receipts.
set -euo pipefail
if test "$#" -ne 1; then
  printf 'usage: %s FINAL_HEAD\n' "$0" >&2
  exit 2
fi
requested_head=$1
[[ "$requested_head" =~ ^[0-9a-f]{40}$ ]]
root=/home/cosmosapjw/metroflow_akm4_execution_20261130
cd "$root"
base=/home/cosmosapjw/research_backups
old=$base/metroflow_akm4_e8_service_native_20261201
new=$base/metroflow_akm4_e1_fallback_native_20261201
baseline=917250eddca6b6fd99abd7625e609525dabaed86
prereq=1a562195882c1c1d988cd655896d983ce0552df2
planning=448c2c2984e72378dd79344b715c85f3801795f9
ref=refs/heads/research/akm4-foundation-execution-20261130
plan=refs/heads/planning/akm4-foundation-blockers-20261130
a=artifacts/akm4_e1_fallback_native_20261201
receipt=/home/cosmosapjw/metroflow_akm4_e1_fallback_native_push_receipts_20261201.tsv
script=/home/cosmosapjw/metroflow_akm4_e1_fallback_native_backup_20261201.sh
head=$(git rev-parse HEAD)
test "$head" = "$requested_head"
test "$(git symbolic-ref HEAD)" = "$ref"
test "$(git rev-parse "$plan")" = "$planning"
test "$(git ls-remote origin "$ref" | cut -f1)" = "$head"
test -z "$(git status --porcelain)"
test ! -e "$new"
test ! -L "$new"
test -d "$old"
test ! -L "$old"
command -v timeout >/dev/null
command -v gzip >/dev/null

# Validate the exact stage sequence and gather the required 158 historical trees.
heads=$(python3 - "$old/DEPENDENCIES.json" "$receipt" "$head" "$baseline" "$prereq" <<'PY'
import hashlib,json,re,sys
from pathlib import Path
prior=json.load(open(sys.argv[1]))
rows=[line.rstrip('\n').split('\t') for line in open(sys.argv[2])]
head,baseline,prereq=sys.argv[3:]
assert len(rows)==20 and all(len(row)==2 for row in rows), rows
assert [row[0] for row in rows]==[f'R{i}' for i in range(1,11)]+[f'C{i}' for i in range(1,11)]
assert all(re.fullmatch(r'[0-9a-f]{40}',row[1]) for row in rows)
assert rows[-1][1]==head and len({row[1] for row in rows})==20
assert prior['head']==baseline and prior['prerequisite_head']==prereq
assert prior['bundle_sha256']=='5f2fc34c388286ab6d36c65928d3ed0a1a3031a3ec91ff2baece7aa6e32050d1'
assert prior['bundle_bytes']==70652105 and prior['restore_verified'] is True
pack=Path(sys.argv[1]).parent/'metroflow.increment.bundle'
assert pack.is_file() and not pack.is_symlink() and pack.stat().st_size==70652105
with pack.open('rb') as stream:
 assert hashlib.file_digest(stream,'sha256').hexdigest()==prior['bundle_sha256']
previous_list=prior['prior_heads_restored']+[prior['head']]
previous=set(previous_list)
assert len(previous_list)==len(previous)==138 and all(re.fullmatch(r'[0-9a-f]{40}',h) for h in previous)
combined=previous|{row[1] for row in rows}
assert len(combined)==158
print(*sorted(combined),sep='\n')
PY
)
previous=$baseline
while IFS=$'\t' read -r stage revision; do
  test "$(git rev-parse "$revision^")" = "$previous"
  previous=$revision
done < "$receipt"
test "$previous" = "$head"
test "$(git rev-list --count "$baseline..$head")" = 20

for binary in metroflow metroflow-akm3-k06 metroflow-akm4-e1; do
  test -f "target/release/$binary"
  test ! -L "target/release/$binary"
  test -x "target/release/$binary"
done
for artifact in C10_DISPOSITION.json C10_PINS.txt R01_INPUT_PINS.txt PLAN_PINS.txt \
    C06_K06_4_auto.json C06_K06_COVERAGE_4_auto.json C07_MATRIX.json.gz; do
  git cat-file -e "$head:$a/$artifact"
done
mkdir "$new"
cp "$old/BASE_SHA256SUM" "$new/BASE_SHA256SUM"
sha256sum -c "$new/BASE_SHA256SUM" > "$new/BASE_VERIFY.log"
git bundle create "$new/metroflow.increment.bundle" "$ref" "$plan" "^$prereq"
git bundle list-heads "$new/metroflow.increment.bundle" > "$new/BUNDLE_HEADS.txt"
printf '%s\n' "$head" > "$new/HEAD.txt"
printf '%s\n' "$baseline" > "$new/BASELINE_HEAD.txt"
cp "$receipt" "$new/STAGE_PUSH_RECEIPTS.tsv"
git show "$head:$a/C10_DISPOSITION.json" > "$new/C10_DISPOSITION.json"
for binary in metroflow metroflow-akm3-k06 metroflow-akm4-e1; do
  cp "target/release/$binary" "$new/$binary"
  cmp "target/release/$binary" "$new/$binary"
done
sha256sum target/release/metroflow target/release/metroflow-akm3-k06 \
  target/release/metroflow-akm4-e1 > "$new/SOURCE_BINARY_SHA256SUM"
cp "$script" "$new/BACKUP_SCRIPT.sh"
tmp=$(mktemp -d /tmp/metroflow_akm4_e1_fallback_restore_XXXXXX)
printf 'RESTORE_DIR %s\n' "$tmp"
printf '%s\n' "$heads" > "$tmp/heads"
git init --bare -q "$tmp/repo.git"

verify_restored_pins() {
  local pinfile=$1 revision=$2 expected_count=$3 count=0 hash path actual
  git -C "$tmp/repo.git" show "$head:$a/$pinfile" > "$tmp/$pinfile"
  cp "$tmp/$pinfile" "$new/$pinfile"
  while read -r hash path || test -n "$hash$path"; do
    [[ "$hash" =~ ^[0-9a-f]{64}$ ]]
    case "$path" in ""|/*|..|../*|*/..|*/../*) return 1 ;; esac
    actual=$(git -C "$tmp/repo.git" show "$revision:$path" | sha256sum | cut -d' ' -f1)
    test "$actual" = "$hash"
    count=$((count+1))
    printf 'PIN_MATCH %s %s %s\n' "$revision" "$pinfile" "$path"
  done < "$tmp/$pinfile"
  if test "$expected_count" -gt 0; then test "$count" = "$expected_count"; else test "$count" -gt 0; fi
  printf 'PIN_FILE_MATCH %s count=%s\n' "$pinfile" "$count"
}
{
  git -C "$tmp/repo.git" bundle verify "$base/metroflow_akm3_k15_terminal_synthesis_20261130/metroflow.bundle"
  git -C "$tmp/repo.git" fetch "$base/metroflow_akm3_k15_terminal_synthesis_20261130/metroflow.bundle" 'refs/heads/*:refs/heads/*'
  git -C "$tmp/repo.git" bundle verify "$base/metroflow_rust_backend_recovery_20261130/metroflow.increment.bundle"
  git -C "$tmp/repo.git" fetch "$base/metroflow_rust_backend_recovery_20261130/metroflow.increment.bundle" 'refs/heads/*:refs/heads/*'
  git -C "$tmp/repo.git" bundle verify "$new/metroflow.increment.bundle"
  git -C "$tmp/repo.git" fetch "$new/metroflow.increment.bundle" 'refs/heads/*:refs/heads/*'
  git -C "$tmp/repo.git" fsck --connectivity-only --no-dangling
  test "$(git -C "$tmp/repo.git" rev-parse "$ref")" = "$head"
  test "$(git -C "$tmp/repo.git" rev-parse "$plan")" = "$planning"
  test "$(git -C "$tmp/repo.git" rev-parse "$baseline")" = "$baseline"
  test "$(wc -l < "$tmp/heads")" = 158
  while read -r revision; do
    test "$(git rev-parse "$revision^{tree}")" = "$(git -C "$tmp/repo.git" rev-parse "$revision^{tree}")"
  done < "$tmp/heads"
  printf 'TREE_MATCH 158 heads\n'
  cp "$tmp/heads" "$new/RESTORED_HEADS.txt"
  # The nine R1 inputs are pinned at this cycle's original baseline.
  verify_restored_pins R01_INPUT_PINS.txt "$baseline" 9
  verify_restored_pins PLAN_PINS.txt "$head" 16
  verify_restored_pins C10_PINS.txt "$head" 0

  # Explicitly restore all four frozen K06 inputs from the bare Git repository.
  # No input or current working-tree path is implicitly resolved by the restored CLI.
  manifest=artifacts/akm2_g06_service_certificate_20261129/valley-original.manifest.json
  g06=artifacts/akm2_g06_service_certificate_20261129/C07_service.json
  k05=artifacts/akm3_k05_owner_checkpoint_20261129/C07_matrix.json
  matrix=artifacts/akm3_k06_timetable_20261129/C07_matrix.json
  mkdir "$tmp/inputs"
  for input in "$manifest" "$g06" "$k05" "$matrix"; do
    mkdir -p "$tmp/inputs/$(dirname "$input")"
    git -C "$tmp/repo.git" show "$baseline:$input" > "$tmp/inputs/$input"
    printf 'K06_INPUT_RESTORED %s %s\n' "$baseline" "$input"
  done
  git -C "$tmp/repo.git" show "$head:$a/C06_K06_4_auto.json" > "$tmp/k06.expected.json"
  git -C "$tmp/repo.git" show "$head:$a/C06_K06_COVERAGE_4_auto.json" > "$tmp/k06.coverage.expected.json"
  (
    cd "$tmp/inputs"
    timeout --signal=TERM --kill-after=10s 120s "$new/metroflow" --bin-dir "$new" native k06 \
      audit-receipt "$manifest" "$g06" "$k05" "$matrix" 4 auto
  ) > "$new/K06_RESTORE_AUDIT.json"
  cmp "$new/K06_RESTORE_AUDIT.json" "$tmp/k06.expected.json"
  printf 'K06_RECEIPT_RESTORE_BYTE_MATCH\n'
  (
    cd "$tmp/inputs"
    timeout --signal=TERM --kill-after=10s 120s "$new/metroflow" --bin-dir "$new" native k06 \
      audit-receipt-coverage "$manifest" "$g06" "$k05" "$matrix" 4 auto
  ) > "$new/K06_RESTORE_COVERAGE.json"
  cmp "$new/K06_RESTORE_COVERAGE.json" "$tmp/k06.coverage.expected.json"
  printf 'K06_RECEIPT_COVERAGE_RESTORE_BYTE_MATCH\n'

  git -C "$tmp/repo.git" show "$head:$a/C07_MATRIX.json.gz" | gzip -dc > "$tmp/e1.expected.json"
  (
    cd "$tmp"
    timeout --signal=TERM --kill-after=30s 1800s "$new/metroflow" --bin-dir "$new" native akm4-e1 \
      affine-refine-matrix 4 4
  ) > "$new/E1_RESTORE_MATRIX.json"
  cmp "$new/E1_RESTORE_MATRIX.json" "$tmp/e1.expected.json"
  printf 'E1_AFFINE_REFINE_MATRIX_RESTORE_BYTE_MATCH workers=4 max_level=4\n'

  python3 - "$old/DEPENDENCIES.json" <<'PY'
import hashlib,json,sys
from pathlib import Path
prior=json.load(open(sys.argv[1]))
assert prior['required_base_bundles']==[
 '/home/cosmosapjw/research_backups/metroflow_akm3_k15_terminal_synthesis_20261130/metroflow.bundle',
 '/home/cosmosapjw/research_backups/metroflow_rust_backend_recovery_20261130/metroflow.increment.bundle']
items=prior['required_original_checkpoints']
assert len(items)==1
item=items[0]
assert item['path']=='/home/cosmosapjw/research_backups/metroflow_v03_adaptive_rank_20261128/original-v4-25750.bin'
assert item['bytes']==2159987994
assert item['sha256']=='3f9ce8a967d39c0110fe521f299100d71d2698b10a419cb2dfc0f47c443e54e0'
p=Path(item['path'])
assert p.is_file() and not p.is_symlink() and p.stat().st_size==item['bytes']
with p.open('rb') as stream:
 assert hashlib.file_digest(stream,'sha256').hexdigest()==item['sha256']
print('CHECKPOINT_MATCH',p,'bytes',item['bytes'])
PY
  test "$(git rev-parse HEAD)" = "$head"
  test "$(git ls-remote origin "$ref" | cut -f1)" = "$head"
  test -z "$(git status --porcelain)"
  cmp "$receipt" "$new/STAGE_PUSH_RECEIPTS.tsv"
  printf 'RESTORE_PASS %s\n' "$head"
} > "$new/RESTORE_VERIFY.log" 2>&1
tail -45 "$new/RESTORE_VERIFY.log"

python3 - "$old" "$new" "$baseline" <<'PY'
import hashlib,json,sys
from pathlib import Path
old,new=map(Path,sys.argv[1:3])
baseline=sys.argv[3]
prior=json.loads((old/'DEPENDENCIES.json').read_text())
head=(new/'HEAD.txt').read_text().strip()
restored=(new/'RESTORED_HEADS.txt').read_text().splitlines()
assert len(restored)==len(set(restored))==158 and head in restored and baseline in restored
with (new/'metroflow.increment.bundle').open('rb') as stream:
 digest=hashlib.file_digest(stream,'sha256').hexdigest()
d=dict(prior)
d.update(schema='metroflow.akm4.backup.e1-fallback-native',
 head=head,baseline_head=baseline,bundle_sha256=digest,
 bundle_bytes=(new/'metroflow.increment.bundle').stat().st_size,
 restore_verified=True,restored_tree_count=158,
 prior_heads_restored=[h for h in restored if h!=head],
 previous_backup_metadata_and_unique_binaries=str(old),
 restored_native_checks=[
  'K06 audit-receipt: four baseline-pinned inputs from bare Git; workers 4 auto; byte equality',
  'K06 audit-receipt-coverage: four baseline-pinned inputs from bare Git; workers 4 auto; byte equality',
  'E1 affine-refine-matrix 4 4: complete frozen matrix byte equality'],
 restore_runtime_limits_seconds={'k06_each':120,'e1_matrix':1800},
 scientific_disposition='See C10_DISPOSITION.json; restoration does not change scientific acceptance.',
 preserved_binaries=['metroflow','metroflow-akm3-k06','metroflow-akm4-e1'])
(new/'DEPENDENCIES.json').write_text(json.dumps(d,indent=2)+'\n')
PY

# Delete only this invocation's successfully verified, exclusively owned restore.
case "$tmp" in
  /tmp/metroflow_akm4_e1_fallback_restore_??????) rm -rf -- "$tmp" ;;
  *) printf 'temporary restore retained at %s\n' "$tmp" ;;
esac
(
  cd "$new"
  sha256sum metroflow.increment.bundle metroflow metroflow-akm3-k06 metroflow-akm4-e1 \
    HEAD.txt BASELINE_HEAD.txt STAGE_PUSH_RECEIPTS.tsv C10_DISPOSITION.json \
    SOURCE_BINARY_SHA256SUM RESTORE_VERIFY.log RESTORED_HEADS.txt \
    K06_RESTORE_AUDIT.json K06_RESTORE_COVERAGE.json E1_RESTORE_MATRIX.json \
    R01_INPUT_PINS.txt PLAN_PINS.txt C10_PINS.txt \
    BASE_SHA256SUM BASE_VERIFY.log BUNDLE_HEADS.txt DEPENDENCIES.json BACKUP_SCRIPT.sh > SHA256SUMS
  sha256sum -c SHA256SUMS
)
