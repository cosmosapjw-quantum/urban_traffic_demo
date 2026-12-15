# MetroFlow source consolidation proposal — no backup mutations executed

Source inventory: source_bundle_candidates.json. There are 48 regular bundles and six aliases.
47 regular payloads (2,421,643,551 bytes) are candidates only after a new standalone
source backup has been independently restored and all recorded old commits/trees checked.
The K15 630,609,418-byte bundle and its ten exact-byte dictionary deltas remain untouched.
All unique raw archives/offload links remain untouched. This source inventory does not
cover latest nodewait untracked/raw evidence.

## Install into the new consolidated backup

Copy restore_source.py, verify_source_coverage.py and source_bundle_candidates.json into:
  /home/cosmosapjw/research_backups/metroflow_q04_native_economy_20261204

Create SOURCE_BUNDLE_CHAIN.json with real filenames and measured hashes:
{
  "schema": 1,
  "inventory": "source_bundle_candidates.json",
  "inventory_sha256": "ACTUAL_FINAL_INVENTORY_SHA256",
  "bundles": [
    {"file": "ACTUAL_C09_ALLREFS_BUNDLE", "sha256": "ACTUAL_SHA256"}
  ],
  "current": {
    "ref": "refs/heads/research/q04-native-economy-20261204",
    "commit": "ACTUAL_C09_COMMIT",
    "tree": "ACTUAL_C09_TREE"
  }
}

After C10 push, add the actual incremental bundle to bundles and update current.
The C10 incremental bundle must advertise the named branch, not only the literal HEAD:
  git bundle create C10.increment.bundle refs/heads/BRANCH ^C09_COMMIT

The first bundle must be standalone. Restoration checks every bundle SHA and git bundle
verify before its fetch, and git fsck --full --strict at the end. Fetches only local
verified bundle files into refs/source-archive; old advertised refs are then explicitly
pinned to their recorded old object IDs. Current branch names are never used as a
substitute for an old SHA.

## Actual verification before payload removal

From the consolidated backup:
  python3 restore_source.py CURRENT NEW_BARE_RESTORE
  python3 verify_source_coverage.py source_bundle_candidates.json NEW_BARE_RESTORE COVERAGE.json

This verifies all old object/tree identities without repeating 54 complete Git restores.
The source restore supports:
  python3 restore_source.py OLD_ARCHIVE_DIRECTORY NEW_BARE_RESTORE
  python3 restore_source.py OLD_ARCHIVE_DIRECTORY NEW_CHECKOUT --worktree
  python3 restore_source.py OLD_ARCHIVE_DIRECTORY NEW_CHECKOUT --worktree --ref HISTORICAL_REF

The independently restored repo must have no object-alternates dependency. A successful
receipt claims source/commit/tree restoration, never old bundle-byte identity or
raw-archive coverage.

## New pointers at old backup directories

For each eligible regular or alias entry, add new SOURCE_RESTORE.json containing:
- old bundle path, measured old byte hash and size, advertised old refs/commits/trees;
- replacement directory, chain file and invocation of restore_source.py;
- explicit identity CONTENT_IDENTITY / commit-tree, not BYTE_IDENTITY;
- unchanged raw restoration location.

Add restore-source.sh calling the central Python script with that old archive directory
and forwarding destination and optional --worktree/--ref arguments. Add CURRENT_RESTORE.md
that says:
  Historical source bundle payloads were consolidated. Use ./restore-source.sh NEW_DEST
  (bare) or ./restore-source.sh NEW_DEST --worktree. The original integrated restore.sh,
  RESTORE.md and SHA256SUMS are immutable historical records and may refer to retired
  source-bundle files; they are not the current source-restoration command. Unique raw
  evidence and its original raw manifest/archive/extractor remain unchanged.

Do not modify any historical manifest/script bytes, and do not symlink a differently
encoded full bundle under an old bundle filename. Six existing alias symlinks can be
removed only as explicitly listed superseded source pointers; their lstat/link targets
must match the inventory first.

Immediately before unlinking each eligible regular payload, recheck its type, size,
SHA-256 and inventory coverage. Delete only those exact paths. Keep K15 even though its
commit is covered because the compressed byte-deltas depend on its exact archive bytes.
Record actual removed regular bytes separately from net disk gain and alias counts.

Existing original SHA256SUMS can include restore.sh and retired bundle hashes. The new
source workflow does not relabel their old checks as PASS. Raw validation must use the
original raw-specific manifest (raw.sha256/raw_inventory/raw_manifest/etc.) or verify
the explicit retained raw members from the old checksum manifest; never blanket-ignore
missing files in an original manifest.
