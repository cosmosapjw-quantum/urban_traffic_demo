#!/usr/bin/env bash
set -euo pipefail
cd /home/cosmosapjw/metroflow_akm4_execution_20261130
a=artifacts/akm4_e8_dictionary_20261201
r="$HOME/metroflow_e8_dictionary_raw_20261201"
test -s "$r/original25770.exit"
test -s "$r/result25770.json"
for l in original25770 recover25770 original25780; do
 if test -s "$r/$l.exit"; then
  cp "$r/$l.exit" "$a/C07_$l.exit";cp "$r/$l.time" "$a/C07_$l.time"
  gzip -n -c "$r/$l.stdout" > "$a/C07_$l.stdout.gz"
  gzip -n -c "$r/$l.stderr" > "$a/C07_$l.stderr.gz"
 fi
done
for t in 25770 25780; do
 if test -s "$r/result$t.json"; then
  cp "$r/result$t.json" "$a/C07_result$t.json"
  test "$(sha256sum "$r/result$t.bin"|cut -d' ' -f1)" = "$(jq -r .checkpoint_sha256 "$r/result$t.json")"
  jq -e --slurpfile p "$a/C07_SOURCE_RECOVERY.json" '.native_identity==$p[0].native_identity and .manifest_sha256==$p[0].manifest_sha256 and .byte_budget==6442450944 and .address_space_limit_bytes==8589934592' "$r/result$t.json"
 fi
done
if test -s "$r/recover25770.json"; then
 cp "$r/recover25770.json" "$a/C07_recover25770.json"
 jq -e --slurpfile p "$r/result25770.json" '.time_s==25770 and .checkpoint_sha256==$p[0].checkpoint_sha256 and .canonical_logical_sha256==$p[0].canonical_logical_sha256 and .ledger==$p[0].ledger' "$r/recover25770.json"
fi
test "$(sha256sum "$HOME/research_backups/metroflow_akm4_e8_exact_stage_loop_20261201/original-v4-25760.bin"|cut -d' ' -f1)" = ea388708088a981f7ec39818bb1acd720c2e4d7e802e1ed3f2cdfe3f75f841e2
for t in 25770 25780; do
 if test -s "$r/result$t.json"; then
  jq '{status,time_s,segments,failure,wall_s,advance_s,peak_rss_bytes,checkpoint_sha256,canonical_logical_sha256,events,road_base:.budget_trace.sites["road_base:components"],journey_owner:.budget_trace.sites["journey_owner:road step input/current/pending census"],capture:.budget_trace.sites["engine_admission:capture/validation"],exceeded:[.budget_trace.sites|to_entries[]|select(.value.exceeded>0)],record_counters:(.budget_trace.counters|with_entries(select(.key|test("road.state_|split.out_rows"))))}' "$r/result$t.json" > "$a/C07_SUMMARY$t.json"
  cat "$a/C07_SUMMARY$t.json"
 fi
done
echo SOURCE_AND_RESULT_BINDING_PASS
