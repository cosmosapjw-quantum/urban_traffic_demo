#!/usr/bin/env python3
import sys, pathlib
p = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src/v1_qim_mm.rs"
lines = p.read_text().split("\n")
n = 0
for i, l in enumerate(lines):
    if l.endswith("alight: 0., runs,"):
        lines[i] = l + " detour: vec![None], closed: vec![Vec::new()],"
        n += 1
assert n == 3, n
p.write_text("\n".join(lines))
print("l4 testfix")
