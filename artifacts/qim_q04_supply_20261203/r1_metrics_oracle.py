"""Independent historical Python day metrics block, extracted without mutation."""
import ast,json,sys,pathlib
src,out,*paths=sys.argv[1:]
node=next(n for n in ast.parse(pathlib.Path(src).read_text()).body if isinstance(n,ast.FunctionDef) and n.name=='metrics')
g={}
exec(compile(ast.Module(body=[node],type_ignores=[]),src,'exec'),g)
m={p:g['metrics'](json.load(open(p))) for p in paths}
with open(out,'x') as f:json.dump(m,f,sort_keys=True,allow_nan=False)
