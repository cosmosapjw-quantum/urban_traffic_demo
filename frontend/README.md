# MetroFlow Python frontend: Q04 receipts and native commands

## Native desktop viewer

From the repository root, install with `python3 -m pip install './frontend[studio]'` and run
`metroflow-ui` or `metroflow-studio`. The full checkout bundles the three city replays
with both wheels. Tk, Noto Sans CJK and DejaVu Sans are system requirements for the window.
Use `metroflow-ui --studio --help` for replay options or `metroflow-studio --page river --png river.png`
for the passenger attribution screen without a display. The installed frontend and the source
command `python3 -m experiments.dynamic_traffic.dynamic` use the same Rust observations.
The plain JSON commands below require neither Tk nor Pillow.

The installed package forwards commands to Rust and displays Rust JSON receipts.
It imports no scientific Python implementation and has no calculation fallback.
The Q04 response, allocation, physical runs and acceptance predicates execute in
the native backend. This maintenance does not declare Q05 complete.

## Read a native receipt

```sh
python -m pip install ./frontend
metroflow-ui ENTRY_GATE_JSON --sha256 EXPECTED_SHA256
metroflow-ui ALLOCATION_FIXTURES_JSON
metroflow-ui NATIVE_REPORT_JSON --raw
```

The default Q04 view copies native status, pass flags, gates, selected source,
contract and executable/source hashes verbatim. It leaves large epoch histories,
allocation fixtures, grid matrices and consumed-file inventories in the full
receipt, available with `--raw`. Displaying a receipt does not independently
validate its scientific verdict.

`complete_prerequisite_pass` is the original nodewait prerequisite result.
`complete_frontier_pass` is a separate frontier result.
`full_q04_completion` is the full completion field when supplied by Rust.
A true prerequisite or component `passed` value is never converted into full
completion. False values remain false, and absent fields remain absent.

## Forward to the native QIM backend

```sh
metroflow-v1 --bin-dir LAUNCHER_BIN_DIR native qim-luti full-q04 plan NEW_JOBS_JSON
python -m metroflow.v1 --bin-dir LAUNCHER_BIN_DIR native qim-luti full-q04 plan NEW_JOBS_JSON
```

Both forms use the existing path
`Python dispatch -> metroflow -> metroflow-qim-luti`. Arguments, paths with
spaces and the backend exit status are preserved. `--bin-dir` selects the
launcher directory; it must contain both `metroflow` and the intended
`metroflow-qim-luti`. A four-binary research physics bundle without the
`metroflow` control executable is not, by itself, a frontend launcher bundle.

A reviewed launcher directory may contain links to the selected binaries.
Keep the C03 frozen controller/physics selection and the C04 validator selection
distinct; do not replace binaries in an active frozen campaign directory.

### Frozen C03 physical campaign

The following is a launch example, not a read-only inspection command. It starts
new physical days and needs a fresh output directory and the frozen job contract.
`C03_LAUNCHER` selects the frozen C03 controller; the positional
`C03_PHYSICS_BIN` supplies its original scientific binaries.

```sh
metroflow-v1 --bin-dir C03_LAUNCHER native qim-luti full-q04 suite \
  ROOT MATRIX CHECKPOINT_ROOT C03_PHYSICS_BIN JOBS_JSON NEW_CAMPAIGN_DIR
```

For an already started campaign, use its retained native continuation contract
and original executable identities. A new validator binary is not permission to
relabel previous physical runs or change their controller.

### C04 validators over retained data

These commands read existing scientific inputs and write fresh receipts. They do
not launch physical days. The tiny allocation fixture command performs its
calibration and actual Rule B computations in Rust.

```sh
metroflow-v1 --bin-dir C04_LAUNCHER native qim-luti full-q04-entry \
  FROZEN_CONTRACT HISTORICAL_NODEWAIT_RAW NEW_ENTRY_DIR

metroflow-v1 --bin-dir C04_LAUNCHER native qim-luti full-q04-fixtures \
  NEW_ALLOCATION_JSON

metroflow-v1 --bin-dir C04_LAUNCHER native qim-luti full-q04-audit \
  COMPLETED_CAMPAIGN C03_PHYSICS_BIN NEW_AUDIT_JSON
```

The audit's positional binary directory identifies the original physical
execution and controller. The C04 launcher identifies the validator. Native
source/input bindings and their original scopes remain authoritative.

## Frontend verification without physical runs

The ordinary frontend tests check exact forwarding, failure exit codes, omitted
large payloads and preservation of negative, missing and prerequisite-only
statuses. To include actual retained C04 receipts, supply their raw root:

```sh
PYTHONPATH=frontend/src \
METROFLOW_Q04_NATIVE_FIXTURE_ROOT=/absolute/path/to/q04_raw \
python -m unittest discover -s frontend/tests -p 'test_*.py' -v
```

The actual-receipt tests read `entry/ENTRY_GATE.json` and
`allocation_fixtures.json`. They also execute the receipt-display CLI with
and without `--raw`; no physical backend is invoked.

An optional actual-process forwarding test additionally accepts
`METROFLOW_Q04_CONTROL_BIN`, `METROFLOW_Q04_C03_LUTI_BIN` and
`METROFLOW_Q04_C04_LUTI_BIN`. It builds temporary launcher views, asks C03 only
for a job plan, and asks C04 only for native allocation fixtures. It never
starts a physical day. Without those three explicit paths that integration
check is reported as skipped, not passed.


## Complete Q04 scientific admission

The current completion receipt also exposes `scientific_q04_pass`,
`publication_and_backup_pending` and `native_scientific_consumer`. The frontend
copies each value exactly. A successful scientific snapshot can still carry
`full_q04_completion: false` while publication and restore verification remain
pending. Missing fields are not synthesized, and duplicate JSON keys at any
depth are rejected rather than allowing a later value to replace a verdict.
This is receipt presentation; the native consumer remains the scientific judge.

The final C05 producer and C07 scientific consumer have separate identities.
The launcher selects the C07 `metroflow-qim-luti` validator and an appropriate
`metroflow` control executable; the positional original directory always selects
the frozen C05 production binaries. These commands consume retained evidence
and create new audit output directories without starting physical days:

```sh
metroflow-v1 --bin-dir C07_LAUNCHER native qim-luti full-q04-audit \
  COMPLETED_CAMPAIGN C05_ORIGINAL_BIN_DIR C05_PRODUCER_SHA256 NEW_AUDIT_JSON

metroflow-v1 --bin-dir C07_LAUNCHER native qim-luti full-q04-completion \
  ROOT C05_ORIGINAL_BIN_DIR COMPLETION_INPUTS_JSON NEW_COMPLETION_DIR

metroflow-v1 --bin-dir FINAL_CONTROL_LAUNCHER plan validate --root ROOT
```

The native plan1.3 adapter admits only the frozen complete scientific receipt,
its eight component reports, exact previous plan/Q03 source evidence, and
unchanged consumed files and recorded attempt set. Its live input graph uses
the retained canonical paths in that receipt. Preserve those original paths;
removing independently restored temporary verification copies does not remove
any of these inputs. The adapter does not convert the scientific receipt into
the separate final publication/backup closeout.
