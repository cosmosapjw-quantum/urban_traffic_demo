# H1A1 final physical verification: actual runtime readback

The one authorized C07 invocation completed with wrapper exit 0. The native final physical receipt is passed:true for witness_h1a1/update12, case valley_weekday_s7. The source checkpoint's native_epoch remains 3. This closes this final input's physical obligation; full Q04 completion is not claimed.

Receipt: /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/verify_v2/witness_h1a1/verification.json
SHA256: 0a32f004d34f60565deee41eff1f91074ba38712f6936fe72b57ece2e9564a67.

Validator C07 SHA256 a725384107743c1e4b0f5212d34f946f383d7e5ab73d281e328c0d8519d701c5; original producer C05 SHA256 7c9df1d27bda0bb954d637d7aa2590453fb0c57c6053422d0ebbaadd0ac099c9; physical engine SHA256 4f75bcf24ac8ce40366b31de65fee3f26dda9411d68a1b73c5bcd0a38e95b0ad. All were rehashed after completion and matched the launch pins.

## Observed verification

The original actual day and two new full-day executions have recorded process identities 3367294, 3408791, 3466000. Both fresh runs matched 218447 scientific leaves, 375236 access leaves and the exact recorded trip-table digest. The full-day horizon is 86400 seconds at step 5 seconds. The original job, checkpoint, receipt, execution record, manifest, MM, day, access, state, snapshot and trips were rehashed after completion; all launch/source pins matched.

Both exact refinement pairs 10→5 and 5→2.5 passed at 28800 seconds, using full-dt5 offered demand 109326. Outward mean 540.0604825079423 seconds, road mean 333.59202736592266 seconds and every checked cumulative completion curve had exact zero pair differences. Return completion was absent in both compared runs and used the contract's explicit NA rule. The actual dt5 prefix matched the original full-run checkpoint.

Save at 28800 and resume to 86400 passed the native restart consumer: 786 retained scientific leaves and canonical full-state bytes matched. Active-routing exclusions and inactive-routing-observer exclusions were both empty. The retained receipt explicitly limits restart reporting to q.report fields and canonical state: standalone access/choice exports and pre-restart reporting history are not emitted by --resume. The process workspace diagnostic is excluded as recorded. Final canonical state SHA256 is 133c0bfc360d4b786e3c04aff50b192d6b9d76f99e34bc36a0d84886a287bc5d.

## Actual new child records

All seven native children exited 0. Times below exclude their separately recorded admission queue. Each record binds the frozen engine and the same two-slot flock mechanism.

| Phase | Recorded launcher PID | Child wall, s | Peak RSS, bytes | Queue, s | Slot |
|---|---:|---:|---:|---:|---:|
| repeat_1 | 3408791 | 363.887682071 | 654475264 | 491.989374808 | 0 |
| repeat_2 | 3466000 | 362.778346948 | 654778368 | 1009.108108188 | 1 |
| dt10 | 3509994 | 58.537506604 | 654401536 | 655.86547824 | 1 |
| dt5 | 3536274 | 63.022626006 | 654487552 | 441.029857066 | 0 |
| dt2.5 | 3541036 | 63.047353452 | 653426688 | 42.240832919 | 1 |
| restart_save | 3551022 | 59.459957233 | 653803520 | 181.97932976 | 0 |
| restart_resume | 3553398 | 301.294997927 | 654880768 | 0.00001564 | 0 |

The frozen Runner applies 7200 seconds and 8 GiB address-space/RSS caps per physical child and one worker; the actual peak was 654880768 bytes. Wrapper PID 3388198 and controller PID 3388206 terminated normally. External GNU time records 1:08:16 elapsed, 1267.04 seconds user CPU, 6.24 seconds system CPU, 639532 KiB maxRSS and exit 0. These measurements include queue and controller overhead where appropriate; final all-owned-attempt overlap/census closure remains the aggregate consumer's responsibility.

Controller stdout, empty stderr, GNU time, exit and launch identity remain outside the native result directory at /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/verify_v2/witness_h1a1.controller.*. Exact artifact hashes and all unchanged source pins are in H1A1_PHYSICAL_RUNTIME.json. Raw native receipts retain their original exact integer timestamp tokens; this summary does not rewrite them.

The two planned actual aggregate identity controls remain unexecuted, pending a complete positive SCIENTIFIC_GATE and root's execution signal. No source edit, build, Git mutation, effects launch or rerun of the completed H1A0/alias controls occurred in this task.
