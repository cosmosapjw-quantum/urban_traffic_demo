"""Test-only execution of the original Python trip aggregation block."""
import ast,csv,math,statistics,json,os,sys,pathlib
source,out,*files=sys.argv[1:]
tree=ast.parse(pathlib.Path(source).read_text())
bits=next(n for n in tree.body if isinstance(n,ast.Assign) and any(isinstance(t,ast.Name) and t.id=='BITS' for t in n.targets))
nodes=[bits]+[n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name in ('trips','pct','dist')]
summary=next(n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name=='summarize')
block=next(n for n in summary.body if isinstance(n,ast.If) and ast.unparse(n.test)=='tr is not None')
g={'csv':csv,'math':math,'statistics':statistics,'os':os}
exec(compile(ast.Module(body=nodes,type_ignores=[]),source,'exec'),g)
c=compile(ast.Module(body=[block],type_ignores=[]),source,'exec')
results={}
for p in map(pathlib.Path,files):
 g['E']=str(p.parent);name=p.name.removesuffix('.trips.csv')
 g['tr']=g['trips'](name);g['s']={}
 exec(c,g)
 results[name]=g['s']
json.dump(results,open(out,'x'),sort_keys=True,allow_nan=False)
