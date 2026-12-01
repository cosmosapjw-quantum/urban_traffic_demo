#!/usr/bin/env bash
# Compact backup of the QIM audit (incremental git bundle + raw evidence archive) with restore checks.
# Nothing is deleted. Large rebuildable binaries and state files are listed by checksum only.
set -eu
WT=/home/cosmosapjw/metroflow_qim_audit_20261201
RAW=/home/cosmosapjw/metroflow_qim_raw_20261201
MAIN=/home/cosmosapjw/urban_traffic_v03_20261116
BK=/home/cosmosapjw/research_backups/metroflow_qim_audit_20261201
BR=research/qim-structural-audit-20261201
BASE=81922513
mkdir -p $BK
cd $WT
HEAD=$(git rev-parse $BR)
git bundle create $BK/qim_audit_incremental.bundle $BASE..$BR
git bundle verify $BK/qim_audit_incremental.bundle > $BK/bundle_verify.log 2>&1
# Restore check 1: fetch the bundle into a throw-away clone that shares the main object store.
TMP=$(mktemp -d /tmp/qim_restore.XXXXXX)
git clone -q --no-checkout --shared $MAIN $TMP/repo
git -C $TMP/repo fetch -q $BK/qim_audit_incremental.bundle $BR:restored
RT=$(git -C $TMP/repo rev-parse restored^{tree}); OT=$(git rev-parse $BR^{tree})
RH=$(git -C $TMP/repo rev-parse restored)
# Raw evidence archive (small files only), with a checksum list of every file in RAW.
cd $RAW
find . -type f | sort | xargs sha256sum > $BK/RAW_ALL_SHA256SUMS
find . -type f -size -20M ! -name '*.bin' ! -name 'metroflow-*-run*' ! -path './c3a/metroflow-qim-run*' | sort > $BK/raw_included_files.txt
tar -cJf $BK/qim_audit_raw_evidence.tar.xz -T $BK/raw_included_files.txt
mkdir -p $TMP/raw && tar -xJf $BK/qim_audit_raw_evidence.tar.xz -C $TMP/raw
awk 'NR==FNR{inc[$0]=1;next} ($2 in inc)' $BK/raw_included_files.txt $BK/RAW_ALL_SHA256SUMS > $BK/raw_included.sha256
( cd $TMP/raw && sha256sum -c --quiet $BK/raw_included.sha256 ) > $BK/raw_restore_check.log 2>&1 && RAWOK=yes || RAWOK=no
# Original checkpoints: read-only, record identity.
for f in /home/cosmosapjw/research_backups/metroflow_akm3_k14_product_contract_20261130/original-v4-25750.bin \
         /home/cosmosapjw/research_backups/metroflow_akm4_e8_junction_20261201/original-v4-25760.bin; do
  stat -c '%n %s %y' $f
  sha256sum $f
done > $BK/ORIGINAL_CHECKPOINTS.txt
cat > $BK/BACKUP_RECEIPT.txt <<EOF
branch $BR head $HEAD base $BASE
bundle $(sha256sum $BK/qim_audit_incremental.bundle | cut -d' ' -f1) $(stat -c %s $BK/qim_audit_incremental.bundle) bytes
bundle_restore_head $RH tree_equal $( [ "$RT" = "$OT" ] && echo yes || echo no ) ($RT)
raw_archive $(sha256sum $BK/qim_audit_raw_evidence.tar.xz | cut -d' ' -f1) $(stat -c %s $BK/qim_audit_raw_evidence.tar.xz) bytes, files $(wc -l < $BK/raw_included_files.txt), restore_checksums_ok $RAWOK
excluded: *.bin state/checkpoint files, metroflow-*-run executables (rebuildable from the commits and diag_accounting.patch; listed in RAW_ALL_SHA256SUMS)
deleted: nothing
EOF
rm -rf $TMP
cat $BK/BACKUP_RECEIPT.txt
