#!/usr/bin/env python3
"""Compile fix after patch_m2_luti.py: the epoch-0 state gets the new provenance fields (filled by
the binary once mm_0 is prepared). usage: patch_m2_fix.py WORKTREE"""
import pathlib, sys

p = pathlib.Path(sys.argv[1]) / 'crates/metroflow-rust/src/qim_luti.rs'
t = p.read_text()
old = '''        services: vec![if config_prior(&s_cfg_service) { "arterial-base".to_string() } else { s_cfg_service.clone() }],
    };'''
new = '''        services: vec![if config_prior(&s_cfg_service) { "arterial-base".to_string() } else { s_cfg_service.clone() }],
        mm_identity: String::new(),
        run_spec: String::new(),
    };'''
assert t.count(old) == 1
p.write_text(t.replace(old, new))
print('init state fields added')
