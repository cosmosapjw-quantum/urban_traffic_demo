#!/usr/bin/env bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e8_exact_stage_loop_20261201
r="$HOME/metroflow_e8_exact_stage_loop_raw_20261201"
test -s "$r/original25760.exit"
test -s "$r/result25760.json"
for label in original25760 recover25760 original25780; do
 if test -s "$r/$label.exit"; then
   cp "$r/$label.exit" "$a/C07_$label.exit"
   cp "$r/$label.time" "$a/C07_$label.time"
   gzip -n -c "$r/$label.stdout" > "$a/C07_$label.stdout.gz"
   gzip -n -c "$r/$label.stderr" > "$a/C07_$label.stderr.gz"
 fi
done
for time in 25760 25780; do
 if test -s "$r/result$time.json"; then
   cp "$r/result$time.json" "$a/C07_result$time.json"
   test "$(sha256sum "$r/result$time.bin"|cut -d' ' -f1)" = "$(jq -r .checkpoint_sha256 "$r/result$time.json")"
   jq -e --slurpfile p "$a/C07_SOURCE_RECOVERY.json" '.native_identity==$p[0].native_identity and .manifest_sha256==$p[0].manifest_sha256 and .byte_budget==6442450944 and .address_space_limit_bytes==8589934592' "$r/result$time.json"
 fi
done
if test -s "$r/recover25760.json"; then
 cp "$r/recover25760.json" "$a/C07_recover25760.json"
 jq -e --slurpfile p "$r/result25760.json" '.time_s==25760 and .checkpoint_sha256==$p[0].checkpoint_sha256 and .canonical_logical_sha256==$p[0].canonical_logical_sha256 and .ledger==$p[0].ledger' "$r/recover25760.json"
fi
test "$(sha256sum "$HOME/research_backups/metroflow_v03_adaptive_rank_20261128/original-v4-25750.bin"|cut -d' ' -f1)" = 3f9ce8a967d39c0110fe521f299100d71d2698b10a419cb2dfc0f47c443e54e0
jq '{status,time_s,failure,wall_s,advance_s,peak_rss_bytes,checkpoint_sha256,canonical_logical_sha256,budget_trace:{road_allowance:.budget_trace.sites["phase_allowance:road step"],journey_owner:.budget_trace.sites["journey_owner:road step input/current/pending census"],capture:.budget_trace.sites["engine_admission:capture/validation"],rejected_guards:[.budget_trace.sites|to_entries[]|select(.value.exceeded>0)]},record_counters:(.budget_trace.counters|with_entries(select(.key|test("road.state_|road.*record|split.out_rows"))))}' "$r/result25760.json" > "$a/C07_FIRST_SUMMARY.json"
cat "$a/C07_FIRST_SUMMARY.json"
echo SOURCE_AND_RESULT_BINDING_PASS
