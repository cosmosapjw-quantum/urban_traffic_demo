# Prospective v2 road manifest preparation

Status: native preparation PASS. No physics, city-engine construction, campaign run, contract modification, production source modification, shared Cargo build, Git mutation, or original-file mutation occurred.

## Frozen outputs

| File | SHA256 |
| --- | --- |
| road_h0.json | daf73a30e758772e8a4b51cd0a05bc96cb3bf906f88f8cab29d2ae7ebb2b72f7 |
| road_h1.json | 13198469d23bcbbbcd915200d9304d0e53fbe04b229203a0704733920660f6f3 |
| delta.json | f933b864933181a368376a3745dec845994c9e105881340bdbe17754863b6eb5 |
| geometry_contrast.json | 145b835cbc00a3e0b7469752ece9a1c340717f6008f702e7554dcb8b3bfc4497 |
| generate.rs | be8d0afa3c77cf5c8a22bf45e4377427b8b84cc9fbdc7dfe63a0b9c0577b3afe |
| generate | d57a9cc40913f79131a671033a97e2088d102d0695381621e6708248f0c1c8f3 |

Only two exact JSON pointers change in each original manifest:

- `/static/windows/0/2`: 36000.0 -> 86400.0.
- `/static/identity`: derived using the existing native seal.

The common window changes from `[44,21600.0,36000.0,0.1]` to `[44,21600.0,86400.0,0.1]`. All other native JSON scalar representations, arrays, keys and values are preserved. The generator reverses the two authorized fields and compares canonical native serialization against each original; after writing, it also reparses and checks complete exact native roundtrip. Serde JSON is the current dependency with float_roundtrip enabled.

H0 has 1586 links; H1 has 1587 links with the unchanged added crossing `b:g9:20>g9:22|0`. The full H0->H1 static contrast, excluding the derived identity, has exactly 10 changed leaf paths. Original and new contrast records are identical, including all before/after values; the proof artifact is geometry_contrast.json.

New static identities:

- H0: eccab1ce5643187bd03d18bb357291d6cf1765cd045aba65d21446fccce775de
- H1: 2172fe8d7790d9fa4a460a6b726c97859fb0a25ecb9e9a676c7f98db2852d5cf

## Original inputs and native validation

Original full-file hashes match the immutable ROAD_ZERO/ROAD_ONE constants in full_q04.rs, and were checked again after generation:

- H0 original: 373327e481fb2193c767f1fd237bcfcc6fc7fb86a34406c3925c46fcd0fe863e.
- H1 original: 320a5ff433e3b11345ab212c469c4c7a0e2f8f445eb59f1fcb5f4451d5d96514.
- Unpatched base: adf06da234307ab75f83733aea18f05643b7beda20b17213c9015b5df4ff854c.

The executable links the current native library and invokes the real `qim_luti::apply_road_patch` on an untouched copy of ROAD_BASE, once for each new manifest. Both resulting static objects equal the generated static objects exactly. The current native library SHA256 is 954f4ec4a48ff60536686542a1b188c7350726950558eed83aebbce102074d7e and was checked before and after generation.

Provenance qualification: both original declared static identity strings differ from resealing those original objects with the current native serialization algorithm. This historical fact is recorded explicitly in delta.json, along with both declared and recomputed values; originals were neither modified nor relabeled. The new static identities use the existing current native algorithm and exactly match the real native patch function.

Full typed `transfers=live` binding requires the actual future resealed MM sidecar. The optional attempt without MM correctly failed that API precondition; source, executable, partial H0, log and exit status are preserved under attempt1/. That attempt executed no physics. The completed preparation uses the authorized alternative, native apply_road_patch, and explicitly defers full MM/spec binding to campaign initialization. No weakened or fabricated full binding success is reported.

## Reproduction and logs

The first dependency selection used another sha2 version present in the shared target and failed at compile time; compile.log preserves it. The successful dependency is sha2-bc912f733d587550. compile3.log is empty, compile3.exit is 0, generate.exit is 0, and generate.log reports complete_preparation_pass=true.

Successful compile command:

```sh
rustc --edition 2021 -C opt-level=2 \
  -L dependency=/home/cosmosapjw/metroflow_q04_native_economy_target_20261204/release/deps \
  --extern serde_json=/home/cosmosapjw/metroflow_q04_native_economy_target_20261204/release/deps/libserde_json-78a5ae4e3dc6ca5a.rlib \
  --extern sha2=/home/cosmosapjw/metroflow_q04_native_economy_target_20261204/release/deps/libsha2-bc912f733d587550.rlib \
  --extern _metroflow_rust=/home/cosmosapjw/metroflow_q04_native_economy_target_20261204/release/deps/lib_metroflow_rust.rlib \
  /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/research_repair1/manifest_generator/generate.rs \
  -o /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/research_repair1/manifest_generator/generate
```

Generation command was `./generate /home/cosmosapjw/metroflow_q04_entry_closure_raw_20261204/research_repair1/manifest_generator`. It refuses to overwrite any existing output. A future reproduction needs a fresh output directory containing the identical generate.rs, the pinned original inputs and the pinned native library; it must not overwrite these frozen files. The standalone command writes only inside its supplied output directory and launches no child process.
