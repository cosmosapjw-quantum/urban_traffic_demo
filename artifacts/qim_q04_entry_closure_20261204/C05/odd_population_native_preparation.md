# Actual native odd-population preparation check

Status: implementation-verified PASS for the reported preparation fixtures. No physical day, backend rebuild, shared-source edit or Git mutation was performed.

The suspected integration defect was that native LUTI preparation might already round mandatory school/work mass before transfer_q04 checks it against the continuous formula. Source inspection and an actual native integration check refute that defect.

## Actual execution

The standalone checker links the existing native backend rlib at:

/home/cosmosapjw/metroflow_q04_native_economy_target_20261204/release/deps/lib_metroflow_rust.rlib

RLIB SHA256: 954f4ec4a48ff60536686542a1b188c7350726950558eed83aebbce102074d7e.

It imports the actual current full_response.rs and transfer.rs without modifying them. For each of the completed v1 long-city n0 sources, it:

1. Reads and hashes the actual checkpoint, state, snapshot, manifest and full access record; compares their identities with the retained checkpoint.
2. Overrides only the in-memory fixture increment to1001. This is explicitly a preparation fixture and is not represented as the realized calibrated growth request.
3. Calls production qim_luti::step, which performs actual native Rule-B allocation, materializes the next block stocks/snapshot, and calls the actual prepare_snapshot generator.
4. Checks that1001 people are placed with pending0, producing P=104001.
5. Reads the fresh purpose targets, compares work/school against independently specified continuous model formulae, calls actual transfer_q04 with the actual rate response, and checks the explicit rounded target values.
6. Saves native next state, snapshot, growth summary, fresh manifest and transferred manifest under its own directory, then verifies that every consumed input/source file remains unchanged.

## Results

| Case | P after | Placed / pending | Fresh work | Fresh school | Transferred work | Transferred school |
|---|---:|---:|---:|---:|---:|---:|
| Valley weekday | 104001 | 1001 / 0 | 40000 | 5200.05 | 40000 | 5200 |
| River weekday | 104001 | 1001 / 0 | 40000 | 5200.05 | 40000 | 5200 |
| Coastal weekend | 104001 | 1001 / 0 | 10400.1 | absent (zero mass) | 10400 | absent (zero mass) |

Fresh service target values are15600.150000000001 for both weekday cities and40000 for Coastal. After the actual calibrated service-rate transfer, their service quotas are15753,15795 and40000 respectively. Coastal's desired integer service request is41817, of which1817 is explicitly capped by the40000 service stock. All transfer bounds and prior-rate/quota consistency assertions passed.

The positive pre-balance work excess in the weekday transferred manifests is expected: T_new is6.620822303735714 persons for Valley and1.0305499943432705 for River. The production chain subsequently applies its separate minimal-L1 work-capacity balancing step. This fixture does not claim that the unbalanced intermediate manifests are final physical inputs or that final fluid capacity has already been enforced.

## Why the source is compatible

qim_luti::step calls v1_prepare_city::prepare_snapshot after applying the actual native growth plan to the snapshot. The generator computes, in binary64:

- Weekday work: min(0.5 P,J).
- Weekday school: 0.25 min(0.2 P,J).
- Weekend work: min(0.1 P,J).
- Weekend school: zero, so its target is omitted.

It writes these masses directly into the target rows. It does not call round on them. At P104001 and J40000, the weekday school target is5200.05, and the weekend work target is10400.1.

transfer_q04 first verifies these continuous fresh quantities within its existing1e-7-person comparison, then explicitly rounds mandatory aggregate work/school quotas. Its prior-input checks intentionally expect the prior Q04 output's rounded values. This fresh-continuous/prior-rounded distinction is compatible with the actual generator.

These are aggregate continuous assignment and Q04 quota rules. They do not assert per-purpose exact equality with the subsequent hierarchical integerized requested-person ledger, and do not add an integer work_requested<=J acceptance requirement.

## Source and artifact identity

| Source | SHA256 |
|---|---|
| qim_luti.rs | 278bd776d3a8f25d44c5f1fdac71507cd11fa9570ba27640df92c2809425326d |
| v1_prepare_city.rs | b7e82ed87fdc92c4a91fe47b169c70da86d01561a1f8b021726e4dc4d1c23d50 |
| full_response.rs | 3df14cba85af95816dfb48e3d89c4e5e4f00348772af42b103820f22c16a88cc |
| transfer.rs | 7b2015bb039e41bea4079c24c1ac58b1b53c3901467cc4cb93f97c6359c2c896 |
| release_matrix.json | 1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a |
| frozen v1 full-Q04 contract | 8cb1e040df5197012ea4aa9868300670326aa78f6e1213aa0481c16b5533421a |

| Artifact | SHA256 |
|---|---|
| check.rs | 6340fdc96c9c0ce4697b9bc3115e9d098ad9c4a7a2d7b39a20a68a56761985f4 |
| check executable | 69fc7d41df3b92f7f913eaf8a464a0c9cf5e9c86a3937f3e876565477efff536 |
| result.json | 455c2eabb3ade8f98f9277279e89cdb3cfba5bfcfd2f4666d9c16e9012ffa272 |

All input and native output hashes are retained in result.json. build.exit=0 and run.exit=0.

The first standalone-link attempt selected the other cached sha2 major-version artifact, whose digest output does not implement LowerHex, and therefore failed at compile time before any scientific code executed. That diagnostic and exit1 are retained as build_attempt1.stderr and build_attempt1.exit. The corrected check uses libsha2-bc912f733d587550.rlib from the same release/deps set. This was an isolated checker dependency-selection error, not a model or production implementation failure.

Scope: actual allocation/calendar/response/transfer preparation only. No physical day, actual next-epoch accessibility, final work balancing, long trajectory, or Q04 completion is claimed by this receipt.
