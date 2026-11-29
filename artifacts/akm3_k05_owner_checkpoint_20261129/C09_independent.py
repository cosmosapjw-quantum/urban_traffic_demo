"""Independent K05 test oracle. No backend calls for the reference evolution.
Full absolute history and individual integer atoms; no rank-span production code.
Run: python3 C09_independent.py MATRIX CHECKPOINT_DIR NATIVE_CONTROL
"""
import collections
import hashlib
import json
import pathlib
import struct
import subprocess
import sys

lengths=(10,20,40,10,20)
maxu=(1<<64)-1
check_ticks=(256,640,1280,3808)
def owners():
    result=[]
    for i in range(48):
        c=i%3
        sched=3800 if i==23 else (128+(i%8)*32 if i>=24 else (i%8)*64)
        result.append(dict(id=i,source=i%2,destination=3+(i//2)%2,schedule=sched,
          parent=i-24 if i>=24 else None,dwell=16*c,rank=480+i*37%1200,
          footprint_m=(4,5,8)[c],class_=c,people=0 if c==2 else 1+i%4,
          cargo_g=10000+100*i if c==2 else 0,birth_tick=sched,velocity_mm_s=4000+125*i))
        result[-1]['class']=result[-1].pop('class_')
    return result

def spans(seq):
    out=[]
    for o,j in seq:
        if out and out[-1]['owner']==o and out[-1]['hi']==j:
            out[-1]['hi']=j+1
        else:
            out.append(dict(owner=o,lo=j,hi=j+1))
    return out

def progress(release,delivered,arrival):
    return [dict(released=a,delivered=b,arrival=c) for a,b,c in zip(release,delivered,arrival)]

def partition_check(os,release,delivered,queues,pending):
    bins=[list(range(d)) for d in delivered]
    for q in [*queues,*pending]:
        for o,j in q:
            bins[o].append(j)
    for i,o in enumerate(os):
        if release[i] is None:
            assert bins[i]==[]
        else:
            assert sorted(bins[i])==list(range(o['rank']))

def oracle(row,cpdir,native):
    sp=row['spec']; k=sp['segments']; dt=sp['step']; red=sp['red']
    os=owners(); assert os==row['physical']['owners']
    n=5*k; fs=[lengths[i//k]*32//(10*dt*k) for i in range(n)]
    bs=[2*f for f in fs]; ks=[lengths[i//k]*1920//k for i in range(n)]
    cap=200*dt; factors=[40//o['footprint_m'] for o in os]
    assert all(v==cap*(f+b) for v,f,b in zip(ks,fs,bs))
    A=[[0] for _ in range(n)]; B=[[0] for _ in range(n)]
    qs=[collections.deque() for _ in range(n)]; pend=[collections.deque(),collections.deque()]
    release=[None]*48; arrival=[None]*48; delivered=[0]*48
    trace=bytes(32); events=0; slots=0; checked=0; live_partition=0
    for t in range(0,3840,dt):
        end=t+dt; j=end//dt
        for i,o in enumerate(os):
            parent=o['parent']; a=arrival[parent] if parent is not None else None
            if release[i] is None and t>=o['schedule'] and (parent is None or (a is not None and t>a and t>=a+o['dwell'])):
                release[i]=t;pend[o['source']].extend((i,p) for p in range(o['rank']))
        send=[min(cap,A[i][max(0,j-fs[i])]-B[i][-1]) for i in range(n)]
        recv=[min(cap,ks[i]+B[i][max(0,j-bs[i])]-A[i][-1]) for i in range(n)]
        assert min(send+recv)>=0
        ent=[0]*n; leave=[0]*n; oc=[2880*dt]*5; ic=oc.copy()
        staged=[collections.deque() for _ in range(n)]
        for i in reversed(range(n)):
            link=i//k; external=i%k==k-1
            while send[i]:
                o,p=qs[i][0]; f=factors[o]; dst=os[o]['destination']
                z=(i+1 if not external else 2*k if link<2 else dst*k if link==2 else None)
                if external and link==2 and dst==4 and red and 320<=t<960:break
                if external and oc[link]<f:break
                if z is not None and (recv[z]==0 or (external and ic[z//k]<f)):break
                qs[i].popleft();send[i]-=1;leave[i]+=1;events+=1
                if external:oc[link]-=f
                if z is None:
                    assert delivered[o]==p and arrival[o] is None
                    delivered[o]+=1
                    if delivered[o]==os[o]['rank']:arrival[o]=end
                else:
                    recv[z]-=1;ent[z]+=1;staged[z].append((o,p))
                    if external:ic[z//k]-=f
        for l in range(2):
            z=l*k
            while pend[l] and recv[z] and ic[l]>=factors[pend[l][0][0]]:
                o,p=pend[l].popleft();recv[z]-=1;ent[z]+=1;ic[l]-=factors[o]
                staged[z].append((o,p));events+=1
        for i in range(n):
            qs[i].extend(staged[i]);A[i].append(A[i][-1]+ent[i]);B[i].append(B[i][-1]+leave[i])
            assert 0<=A[i][-1]-B[i][-1]==len(qs[i])<=ks[i]
        vals=[end]
        for l in range(5):vals.extend((A[l*k][-1],B[(l+1)*k-1][-1]))
        for a,b,c in zip(release,delivered,arrival):vals.extend((maxu if a is None else a,b,maxu if c is None else c))
        trace=hashlib.sha256(trace+struct.pack('<'+'Q'*len(vals),*vals)).digest()
        if end in check_ticks:
            path=cpdir/f"red{str(red).lower()}-k{k}-dt{dt}-{end}.json"
            env=json.loads(path.read_text()); raw=env['payload'].encode()
            assert hashlib.sha256(raw).hexdigest()==env['sha256'] and env['schema']=='akm3-k05-owner-span-checkpoint-v0'
            state=json.loads(raw)
            assert state['spec']==sp and state['tick']==end and state['mode']=='Compact'
            assert state['owners']==os and state['progress']==progress(release,delivered,arrival)
            assert state['queues']==[spans(q) for q in qs] and state['pending']==[spans(q) for q in pend]
            assert bytes(state['trace'])==trace
            partition_check(os,release,delivered,qs,pend);live_partition+=1
            for i,d in enumerate(state['ds']):
                size=max(fs[i],bs[i])+1
                hist=[dict(a=0,b=0) for _ in range(size)]
                for ix in range(max(0,j-size+1),j+1):
                    hist[ix%size]=dict(a=A[i][ix],b=B[i][ix])
                assert d==dict(f=fs[i],b=bs[i],k=ks[i],c=cap,hist=hist,mode='Ring',n=j,now=dict(a=A[i][j],b=B[i][j]))
                slots+=size
            # separate native OS process, not in-memory reload; independently compare complete final state
            restored=json.loads(subprocess.check_output([str(native),'native','k05','resume',str(red).lower(),str(k),str(dt),str(path)]))
            assert restored['physical']==row['physical']
            checked+=1
    partition_check(os,release,delivered,qs,pend);live_partition+=1
    led=[dict(owners=0,rank=0,count=0,people=0,cargo_g=0) for _ in range(3)]
    for i,o in enumerate(os):
        z=led[0 if release[i] is None else 2 if arrival[i] is not None else 1]
        z['owners']+=1;z['rank']+=o['rank'];z['count']+=o['rank']*factors[i];z['people']+=o['people'];z['cargo_g']+=o['cargo_g']
    actual=dict(tick=3840,owners=os,progress=progress(release,delivered,arrival),
      links=[spans(a for i in reversed(range(l*k,(l+1)*k)) for a in qs[i]) for l in range(5)],
      pending=[spans(q) for q in pend],ledger=led,boundary=[dict(a=A[l*k][-1],b=B[(l+1)*k-1][-1]) for l in range(5)],trace_sha256=trace.hex())
    assert actual==row['physical'],sp
    assert events==row['atoms_transfers'],(events,row['atoms_transfers'])
    return dict(spec=sp,cell_ticks=n*(3840//dt),atom_transfers=events,checkpoint_ring_slots=slots,
      fresh_process_resumes=checked,partition_checks=live_partition,trace_sha256=trace.hex())

def main():
    matrix,cpdir,native=map(pathlib.Path,sys.argv[1:])
    m=json.loads(matrix.read_text())
    rows=[oracle(r,cpdir,native.resolve()) for r in m['network_rows']]
    summary=dict(status='VERIFIED_SCOPED',oracle='full absolute-history individual atom reference; native fresh process resumes',
      arms=len(rows),cases=rows)
    for field in ('cell_ticks','atom_transfers','checkpoint_ring_slots','fresh_process_resumes','partition_checks'):
        summary[field]=sum(r[field] for r in rows)
    print(json.dumps(summary,indent=2))
if __name__=='__main__':
    main()
