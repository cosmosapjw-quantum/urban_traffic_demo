#!/usr/bin/env python3
import sys, pathlib
p = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src/qim_luti.rs"
t = p.read_text()
old = '''            doors: stocks.iter().map(|&(id, _, _)| (id.to_string(), format!("n{id}"))).collect(),
        }'''
new = '''            doors: stocks.iter().map(|&(id, _, _)| (id.to_string(), format!("n{id}"))).collect(),
            services: vec![],
        }'''
assert t.count(old) == 1
p.write_text(t.replace(old, new))
print("l2 testfix")
