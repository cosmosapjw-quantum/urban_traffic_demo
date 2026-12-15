# C06 frontier audit: observed I/O delay and completed result

Date: 2026-12-04 UTC. This was a read-only diagnosis; no process was stopped, no physical simulation was launched, and no repository source or frozen artifact was changed.

## Actual command and outcome

```
/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/bin_c06_candidate1/metroflow-qim-luti full-q04-completion frontier /home/cosmosapjw/metroflow_q04_entry_closure_20261204 /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/bin_c05 /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/frontier_v2 /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/frontier_audit_v2_1
```

The preserved `/home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/frontier_audit_v2_1.exit` contains `0`. `frontier_audit_v2_1/FRONTIER_AUDIT.json` has SHA256 `98dc73325c7a99f6fead28f9be2b15b2efc8121ba6ba6f5dac27199d4e25385e` and reports schema `metroflow-full-q04-frontier-audit-v1`, `passed:true`, `component_only:true`, `scientific_q04_pass:false`, `full_q04_completion:false`, and `new_physical_processes:0`.

The actual reconstructed frontier is epoch 15 to 16. The original reserve is 30787; consumed reserve changes 6000 to 7500; remaining reserve changes 24787 to 23287. This is a component result and does not claim complete Q04 science or publication.

The fresh `frontier_audit_v2_1/entry_native/ENTRY_GATE.json` has `complete_prerequisite_pass:true`, `evaluator_wall_s:367.212741091`, 293 consumed files, `new_physical_runs:0`, and `full_q04_completion:false`.

GNU time in `frontier_audit_v2_1.time` records elapsed 9:11.27, user 10.73s, system 3.78s, CPU 2%, maximum RSS 306592 KiB, 406 major faults, 100247 minor faults, 27560 voluntary and 8606 involuntary context switches, no swaps, 3013800 filesystem-input blocks, 760 filesystem-output blocks, and exit 0. Filesystem input/output values are GNU time block counters, not byte counts.

## Live evidence of forward progress

PID 3167621 (parent 3167620) was observed at elapsed 5:17 with CPU time 7s, 2.4% CPU, RSS 180740 KiB, state `D+`, and wait channel `rq_qos_wait`. `/proc/3167621/task/3167621/children` was empty. fd0 was `socket:[12358340]`; fd1/fd2 were the diagnostic stdout/stderr and fd3 its timing output. fd4 pointed to `/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/checkpoint_v6/state.bin` (22163878 bytes). No physical-slot file descriptor or child process was present.

An intermediate `/proc/3167621/io` sample recorded rchar 2571218200, wchar 1300083, syscr 78252, syscw 106, read_bytes 1184223232, and write_bytes 249856. The contemporaneous host `/proc/pressure/io` sample was:

```
some avg10=98.44 avg60=96.56 avg300=69.25 total=2900849956
full avg10=84.77 avg60=84.28 avg300=62.28 total=2667078446
```

The process cgroup was `0::/user.slice/user-1000.slice/session-c1.scope`. This establishes high host I/O pressure; it does not identify a specific storage device, competing process, or cgroup throttle as the cause.

At elapsed 7:34 the same PID had CPU time 13s, 2.9% CPU, RSS 306520 KiB, state `Dl+`, and wait channel `rq_qos_wait`. fd4 had advanced to `/home/cosmosapjw/metroflow_q04_nodewait_raw_20261204/campaign_v6/dt1.25/pareto_16/day/day.json`, with position 1835008 and inode 8418136. rchar had increased to 3105414800, read_bytes to 1441931264, and syscr to 91205. The fresh entry gate file already existed at this point (249104 bytes). A separate fdinfo sample advanced to inode 8402964; its offset is not attributed to the earlier state.bin observation.

These observations and final successful completion distinguish an I/O-bound reconstruction from a physical-slot deadlock. The process was actively reading historical evidence, and the later entry report plus changing open file identify forward progress. Low CPU alone would not have established this conclusion.

## Exact redundant read path

The source base is `crates/metroflow-rust/src/bin/qim_adaptive_growth/full_completion.rs`, SHA256 `ddb780797f42ab3941f9fee0199d2f485a9d31cef9d29ec0c88139c8886d91ef`. The prerequisite consumer `full_entry.rs` has SHA256 `34558d1c0302a5778e9ec2f64c39321bdb2d69885afa8a28018d4a48c6f76a34`.

`full_entry::run` performs `inv.verify()` before returning its newly computed report and inventory. Both the complete consumer and frontier diagnostic then immediately call `merge_inventory` on this same returned inventory. `merge_inventory` calls `pinned_sha`/`pin` for each entry and rereads every file. Both consumers later call the full `unchanged(&pins)` hash sweep before writing a positive final result. Thus one immediate complete prerequisite-inventory reread is redundant with native verification followed by the retained final hash sweep, provided adoption rejects conflicts and can only receive the freshly verified in-process inventory.

The proposed C07 patch is separate and unapplied. It targets only this demonstrated duplicate read. The saved physical, effects, slow-restart, and all-epoch envelope inventories keep their existing strict immediate hash verification. No improvement in elapsed time is claimed before a centrally built C07 comparison. Existing C06 runtime and science artifacts remain untouched.
