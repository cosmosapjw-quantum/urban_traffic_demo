#!/usr/bin/env bash
# Restore the original verified Q04-v2 H0 slow stock and checkpoint from the compact backup.
# The five primary Q05 inputs are bound in the A01 contract; this script never overwrites them.
set -euo pipefail
if [[ $# -ne 2 ]]; then echo 'usage: a11_restore_slow_history.sh COMPACT_BACKUP_ZIP INPUTS_DIR' >&2; exit 64; fi
umask 077
zip=$1
dest=$2/history
mkdir -p "$dest"
stage=$(mktemp -d "$dest/.restore.XXXXXXXX")
trap 'rm -f -- "$stage/state.json" "$stage/checkpoint.json"; rmdir -- "$stage"' EXIT
while read -r h name; do
    unzip -p "$zip" "objects/$h" > "$stage/$name"
    actual=$(sha256sum -- "$stage/$name")
    [[ ${actual%% *} == "$h" ]]
    if [[ -e "$dest/$name" ]]; then
        cmp -s -- "$stage/$name" "$dest/$name"
    else
        ln -- "$stage/$name" "$dest/$name"
    fi
done <<'OBJECTS'
c7fa4dbf730e72c3aa0fc6a5879b346fce1e44020898adf2e021dc872241152e state.json
1ce311e128f9916af41374d885d85e6d07418a0abb9ff4d09b2335db3fb2f061 checkpoint.json
OBJECTS
