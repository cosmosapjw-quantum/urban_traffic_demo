#!/usr/bin/env python3
"""Recover the qim_luti.rs versions between patch scripts from the final file: every replacement a
script made to qim_luti.rs (sub(L, old, new) calls and the direct replacements of patch_l2_testfix and
patch_l2_budget, read with ast) is undone in reverse order. Writes OUTDIR/qim_luti.<stage>.rs for the
stage before each script ('initial' = as first written). usage: reverse_luti.py FINAL OUTDIR"""
import ast, pathlib, sys

S = pathlib.Path('/home/cosmosapjw/metroflow_qim_luti_raw_20261202/scripts')
ORDER = ['patch_l6_luti.py', 'patch_l2_luti.py', 'patch_l2_testfix.py', 'patch_l7_roadpatch.py', 'patch_l2_budget.py',
         'patch_l6_perturb.py', 'patch_l6_c2.py']


def edits(name):
    tree = ast.parse((S / name).read_text())
    out = []
    consts = {}
    for node in ast.walk(tree):
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name) and isinstance(node.value, ast.Constant):
            consts[node.targets[0].id] = node.value.value
    for node in ast.walk(tree):
        if isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id == 'sub':
            a = node.args
            if isinstance(a[0], ast.Name) and a[0].id == 'L':
                count = a[3].value if len(a) > 3 else 1
                out.append((node.lineno, a[1].value, a[2].value, count))
    out.sort()
    res = [(o, n, c) for _, o, n, c in out]
    if name == 'patch_l2_testfix.py':
        res = [(consts['old'], consts['new'], 1)]
    if name == 'patch_l2_budget.py':
        res = [(consts['old3'], consts['new3'], 1)]
    return res


final, outdir = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
outdir.mkdir(parents=True, exist_ok=True)
text = final.read_text()
stages = ['initial'] + ORDER
for k in range(len(ORDER) - 1, -1, -1):
    for old, new, count in reversed(edits(ORDER[k])):
        n = text.count(new)
        if n != count:
            raise SystemExit(f'{ORDER[k]}: expected {count} of new text, found {n}: {new[:60]!r}')
        text = text.replace(new, old)
    (outdir / f'qim_luti.before_{ORDER[k]}.rs').write_text(text)
print('initial written:', outdir / 'qim_luti.before_patch_l6_luti.py.rs')
