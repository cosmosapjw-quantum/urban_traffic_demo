# C09/C10 backup capacity: actual metadata and phase decision

This note is an administrative capacity plan. No archive, independent restore, deletion, Git mutation, or physical simulation was performed. The exact checked helper/SCI/resource hashes and actual metadata observations are in PHASE_PLAN.json.

## Actual observed bytes

At2026-12-04T23:38:48.745761+00:00, current closure RAW contains4,768 regular files with6,171,114,784 logical bytes; nodewait RAW contains1,184 regular files with948,359,257 logical bytes. The unchanged final-ledger collector finds3,675 source records;182 external copy payloads total274,583,145 bytes. Thus the complete three-root capture starts at7,394,057,186 logical bytes, before its generated copy map and later admission/control records. Ten opaque symlinks are retained without following them in the raw scan.

The protected two source bundles total747,604,462 bytes. Their122 advertised tips exclude all but383 presently reachable new Git objects, totaling7,755,176 uncompressed bytes. The current pending source/artifact files were measured separately:129 regular files totaling2,877,482 bytes at23:40:20.773601UTC. They are included in the source planning scope; they are not yet a C09 commit.

## Conservative phase envelopes

| Item | Allowance | Meaning |
| --- | ---: | --- |
| Each raw archive |8 GiB|No compression benefit assumed; C10 is conservatively allowed a full-data delta.|
| Each independent raw restoration |8 GiB|Full path/file payload plus allocation and metadata margin.|
| Each source phase |3 GiB|New increment, fresh bare restoration of the full protected chain, Git pack temporary allowance.|
| External consumed copies and maps |0.5 GiB|Actual external payload is274,583,145B; unchanged originals remain in place.|
| Held-free reserve |1 GiB|Kept beyond the calculated phase allocations.|

The raw envelope includes up to512MiB of new admission/controller/log/copy-map data beyond this snapshot. The source envelope explicitly includes current uncommitted files and up to128MiB additional source/artifact growth. Source allowance is a conservative operating budget; it does not bound arbitrary changed Git configuration or unrelated writers. Root should recheck the final actual inputs after admission/build.

C09 requires8+8+3+0.5+1=20.5GiB =22,011,707,392B available. Current observed free space supports this phase without speculative compression. Both phases at their simultaneous full no-compression envelopes require39.5GiB =42,412,802,048B; that stronger bound does not fit the current roughly32GiB free space. This is not a reason to delete protected data.

Proceed with actual C09 capture and independent restoration. After they finish, inspect their actual archive/restoration allocations and current free space. Keeping C09 copies and all archive layers, the C10 additional envelope is8+8+3+1=20GiB =21,474,836,480B. Only the already observed C09 footprint may be used for that decision. Do not credit a projected C09 or C10 compression ratio. If the C10 threshold is not met, stop for an exact changed-file bound or reviewed additional-storage transport; do not silently lower retention or delete an unverified copy.

These measurements do not reserve disk space. Root should finish admission/build, quiesce owned writers, and recheck free bytes immediately before each phase; unrelated disk activity can change the result. The plan author performed no capture/restore/cleanup and is quiescent after this note.

A possible narrower C10 alternative is to compare actual added/changed files against the frozen C09 full manifest and the GNU incremental .snar metadata used by capture. This task did not perform that future calculation or an extra experiment; root may use it only if the actual post-C09 free-space check needs it.
