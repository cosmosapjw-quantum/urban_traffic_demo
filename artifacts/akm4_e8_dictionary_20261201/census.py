import sys,struct,json,hashlib
from pathlib import Path
from collections import Counter
P=Path(sys.argv[1]); size=P.stat().st_size
def census(f):
 def read(n):
  b=f.read(n); assert len(b)==n,(f.tell(),n,len(b)); return b
 def u(): return struct.unpack('<Q',read(8))[0]
 def skip(n):
  assert n>=0 and f.tell()+n<=size
  f.seek(n,1)
 assert read(8)==b'MFWHOLE4'
 identity=read(u()).decode();road=read(u()).decode();t=struct.unpack('<d',read(8))[0]
 rows=0;packets=0
 def queue():
  nonlocal rows,packets
  prev=0;codes=0
  for _ in range(u()):
   skip(8); n=u();k=u();assert n>0 and 0<=k<=7
   rows+=n;packets+=1
   if k==1:skip(48*n);continue
   skip(16)
   if k==0:skip(24*n);continue
   if k&1:assert prev==n
   else:skip(8*n)
   prev=n
   if k<4:skip(16*n);continue
   vals=u();assert 1<=vals<=256;skip(16*vals)
   if k&2:assert codes==n
   else:skip(n)
   codes=n
 for _ in range(u()):
  skip(64);queue();skip(16*u())
 for _ in range(u()):queue()
 skip(56);skip(40*u())
 for w in [40,40,8,8,8]:skip(w*u())
 n=u();events=n;packed=u()
 if packed:
  while n:
   k=u();assert 0<k<=n;skip(20+24*k);n-=k
 else:
  for _ in range(n):skip(16);flag=u();assert flag in (0,1);skip(8*flag+32)
 start=f.tell();jt=struct.unpack('<d',read(8))[0];assert jt==t
 stats=[]
 for name in ('entry','egress','internal'):
  n=u();hist=Counter();savings=Counter()
  for k in range(0,n,256):
   m=min(256,n-k);block=list(struct.iter_unpack('<QQQQ',read(m*32)))
   cap=max(4,1<<(m-1).bit_length())
   counts=[len(set(r[j] for r in block)) for j in (1,2,3)]
   assert max(r[0] for r in block)<=0xffffffff
   hist['blocks']+=1;hist['rows']+=m
   for field,c in zip(('mass','birth','delay'),counts):
    hist[field+'_unique_sum']+=c
    hist[field+'_constant_blocks']+=c==1
   # packed row baseline 28 bytes, per-column dense 8 or u8 code+8*K.
   # Candidate: one byte buffer, fixed 4-byte leg, separate field slices;
   # conservatively charge 128 additional bytes for boxed metadata/allocation.
   cost=4*m+sum(min(8*m,m+8*c) for c in counts)+128
   savings['all_columns_net_lower']+=max(0,28*cap-cost)
   cost2=20*m+min(8*m,m+8*counts[2])+128
   savings['delay_only_net_lower']+=max(0,28*cap-cost2)
   hist['compact_candidates']+=cost<28*cap
  stats.append({'name':name,**hist,**savings})
 return dict(scope='independent wire offset and decoded Access block census; not full checkpoint validation',time_s=t,identity=identity,road_rows=rows,road_packets=packets,event_rows=events,journey_offset=start,stages=stats,stage_end=f.tell())
with P.open('rb',buffering=1024*1024) as f: print(json.dumps(census(f),indent=2))
