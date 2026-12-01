#!/usr/bin/env bash
# Replay of the original failing transition 25,760 -> 25,770 s (AKM4 E8 frontier)
# with the research-branch build of the ORIGINAL engine (commit C1 trace build; trace
# env vars set only for the census, they do not alter state). Same flags, same
# manifest, same source-recovery file, same checkpoint as
# /home/cosmosapjw/metroflow_e8_coupled_rank_raw_20261201/original25770.time.
# The checkpoint is only read; its SHA-256 is recorded before and after.
set -u
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
CK=/home/cosmosapjw/research_backups/metroflow_akm4_e8_junction_20261201/original-v4-25760.bin
sha256sum $CK > $RAW/replay25770.ckpt_before.sha256
cd $WT
/usr/bin/time -v -o $RAW/replay25770.time timeout 600 prlimit --as=8589934592 -- env -i HOME=$HOME LC_ALL=C \
  METROFLOW_BUDGET_TRACE=record METROFLOW_TRACE_SOURCE_ATTRIBUTION=off METROFLOW_NATIVE_EXACT_RESTART=1 \
  METROFLOW_NATIVE_LINK_RESUME=1 METROFLOW_NATIVE_COMPACT_WIRE=1 METROFLOW_NATIVE_EVENT_WIRE=1 \
  METROFLOW_EXPERIMENTAL_RECEIVING_LIFETIMES=1 METROFLOW_EXPERIMENTAL_EVENT_INDEX_INCOMING=1 \
  METROFLOW_EXPERIMENTAL_ARC_PAIR_BUDGET=source_pair_only METROFLOW_NATIVE_STREAM_SINKS=1 \
  METROFLOW_NATIVE_STREAM_SOURCE=1 METROFLOW_NATIVE_PACKED_REF=1 METROFLOW_NATIVE_PACKED_EVENTS=1 \
  METROFLOW_NATIVE_MOMENT_DICT=1 METROFLOW_NATIVE_DICTIONARY_WIRE=1 METROFLOW_NATIVE_SEMANTIC_DIGEST=1 \
  METROFLOW_NATIVE_PACKED_STAGE=1 METROFLOW_NATIVE_STAGE_DICTIONARY=1 METROFLOW_NATIVE_E8_FUSED_HEAD=1 \
  METROFLOW_NATIVE_E8_JUNCTION_CENSUS=1 METROFLOW_NATIVE_E8_RATE_MEMO=1 METROFLOW_NATIVE_SEGMENT_S=10 \
  $RAW/metroflow-native-run.c1 artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json \
  25770 1 $RAW/replay25770.json $RAW/replay25770.bin artifacts/akm4_e8_dictionary_20261201/C07_SOURCE_RECOVERY.json $CK \
  > $RAW/replay25770.stdout 2> $RAW/replay25770.stderr
echo $? > $RAW/replay25770.exit
sha256sum $CK > $RAW/replay25770.ckpt_after.sha256
rm -f $RAW/replay25770.bin
