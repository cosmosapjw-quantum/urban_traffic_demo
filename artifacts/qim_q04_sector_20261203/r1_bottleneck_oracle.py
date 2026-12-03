"""Test-only exact historical Python bottleneck block from prior source."""
import ast,json,os,sys,pathlib
src,r1,t04,g4c,out=sys.argv[1:]
tree=ast.parse(pathlib.Path(src).read_text())
nodes=[n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name in ('load','wait')]
nodes += [n for n in tree.body if isinstance(n,ast.For) and isinstance(n.target,ast.Name) and n.target.id=='v']
assert len(nodes)==3
g={'os':os,'json':json,'R1':r1,'T04':t04,'G4C':g4c,'res':{'bottleneck':{}}}
exec(compile(ast.Module(body=nodes,type_ignores=[]),src,'exec'),g)
with open(out,'x') as fp:json.dump(g['res']['bottleneck'],fp,sort_keys=True,allow_nan=False)
