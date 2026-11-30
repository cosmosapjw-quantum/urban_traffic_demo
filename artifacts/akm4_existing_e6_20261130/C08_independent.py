"""Independent exact receipt audit (not a traffic solver). Reads immutable gzip artifacts."""
import collections, gzip, hashlib, json
from pathlib import Path
H=86400*32
HERE=Path(__file__).resolve().parent
ROOT=HERE.parent.parent
SOURCE=ROOT/'artifacts/akm3_k11_original_preflight_20261130/manifests/valley_weekday_s7.dt10.json'
sha=lambda b:hashlib.sha256(b).hexdigest()
enc=lambda x:json.dumps(x,separators=(',',':'),ensure_ascii=False).encode()
def gz(path):
    return gzip.decompress(path.read_bytes())
def audit(n,day):
    tag=f'n{n}_d{day}'
    prefix=HERE/f'C07_{tag}'
    road_raw=gz(Path(str(prefix)+'.road.json.gz'))
    ctx_raw=gz(Path(str(prefix)+'.context.json.gz'))
    env=json.loads(road_raw); outer=json.loads(ctx_raw); c=outer['context']
    p=env['payload'].encode(); st=json.loads(p)
    sv=json.loads(Path(str(prefix)+'.save.json').read_text())
    resumed=json.loads(gz(Path(str(prefix)+'.resume.json.gz')))
    reference_raw=gz(ROOT/f'artifacts/akm4_existing_e3_20261130/C07_n{n}_b1_g1.json.gz')
    reference=json.loads(reference_raw)
    e5=json.loads(gz(ROOT/f'artifacts/akm4_existing_e5_20261130/C07_n{n}_jump_r1.json.gz'))
    assert e5['arm']==reference
    assert resumed['arm']==reference and enc(resumed['arm'])==reference_raw.strip()
    assert sha(enc(c))==outer['context_sha256']==sv['context_sha256']
    assert sha(road_raw)==c['road_file_sha256']==sv['road_file_sha256']
    assert sha(p)==env['payload_sha']==c['state_sha256']==sv['state_sha256']
    assert sha(SOURCE.read_bytes())==c['source_sha256']==reference['source_sha256']
    assert len(road_raw)==c['road_bytes']==sv['road_bytes'] and len(ctx_raw)==sv['outer_bytes']
    assert c['prior']==reference['epochs'][:day]
    assert c['extra']==[i for x in c['prior'] for i in x['activated_after']]
    assert c['registry_sha256']==reference['initial_registry_sha256']
    assert c['population']==n and c['day']==day
    cut=(30600 if day==0 else 63000)*32
    assert st['tick']==c['tick']==cut
    e=reference['epochs'][day]; src=e5['profiles'][day]['source']
    assert c['input_sha256']==env['input_sha']==st['input_sha']==e['input_sha256']
    assert c['executed']+c['skipped']==cut//4
    rr=resumed['resume']
    assert rr['prefix_reintegrated_steps']==rr['prior_days_reintegrated']==0
    assert rr['suffix_steps']==(H-cut)//4
    assert rr['suffix_executed']+rr['suffix_skipped']==rr['suffix_steps']
    assert c['executed']+rr['suffix_executed']==e['executed_steps']
    assert c['skipped']+rr['suffix_skipped']==e['skipped_steps']
    runs=src['run_rows']; owners=src['road_owners']; freight=src['freight']; edges=src['edges']
    assert len(runs)==len(st['runs']) and len(owners)==len(st['people'])
    assert len(freight)==len(st['cargo']) and len(src['vehicles'])==len(st['vehicles'])
    assert len(edges)==len(st['ds'])==len(st['queues'])==len(st['pending'])==36
    assert st['cursor']==sum(r[5]<cut for r in runs)==sv['departure_cursor']
    rank=lambda i: {'Car':7680,'Bus':15360,'Truck':19200}[runs[i][0]]
    intervals=[[] for _ in runs]
    queue_count=pending_count=partial=0
    edge_summary=[]
    for i,(q,pend,d,edge) in enumerate(zip(st['queues'],st['pending'],st['ds'],edges)):
        L=edge['length_m']; f=L*32//40; b=L*32//20
        assert (d['f'],d['b'],d['k'],d['c'],d['n'],d['mode'])==(f,b,1920*L,800,cut//4,'Ring')
        hist=d['hist']; now=d['now']; k=d['k']; nn=d['n']
        assert len(hist)==max(f,b)+1 and hist[nn%len(hist)]==now
        old=None
        for j in range(max(0,nn-len(hist)+1),nn+1):
            h=hist[j%len(hist)]
            assert 0<=h['a']-h['b']<=k
            if old is not None:
                assert 0<=h['a']-old['a']<=800 and 0<=h['b']-old['b']<=800
            old=h
        def at(delay,field):
            return 0 if nn<=delay else hist[(nn-delay)%len(hist)][field]
        eligible=at(f,'a')-now['b']; vacancy=k+at(b,'b')-now['a']
        assert eligible>=0 and vacancy>=0
        for seq,is_pending in ((q,False),(pend,True)):
            prev=None
            for ordinal,z in enumerate(seq):
                ri=z['owner']; lo=z['lo'];hi=z['hi'];path=runs[ri][4]
                assert 0<=lo<hi<=rank(ri) and st['runs'][ri]['status']=='Active'
                assert not (prev and prev['owner']==ri and prev['hi']==lo)
                pos=0 if is_pending else path.index(i)+1
                if is_pending:assert path[0]==i
                intervals[ri].append((pos,ordinal,lo,hi))
                partial+=int(lo>0 or hi<rank(ri));prev=z
        a=sum(z['hi']-z['lo'] for z in q); w=sum(z['hi']-z['lo'] for z in pend)
        queue_count+=len(q);pending_count+=len(pend)
        assert a==now['a']-now['b']
        edge_summary.append([i,a,w,now['a'],now['b'],eligible,vacancy])
    assert edge_summary==sv['by_edge']==rr['by_edge']
    assert (queue_count,pending_count,partial)==(sv['queue_spans'],sv['pending_spans'],sv['partial_spans'])
    expected_a=[0]*36;expected_b=[0]*36
    expected_events=collections.Counter()
    def event(t,kind,r,i=None):expected_events[(t,kind,r,i)]+=1
    active=0; active_vehicles={}; vehicle_runs=collections.defaultdict(list)
    for i,(r,v,spans) in enumerate(zip(runs,st['runs'],intervals)):
        w=rank(i); dep=r[5]; arr=r[11]; path=r[4]; vehicle_runs[r[1]].append(i)
        assert r[8]=='Done' and r[10]==dep and r[9]==w
        fired=dep<cut; done=fired and arr<=cut
        assert v['status']==('Done' if done else 'Active' if fired else 'Planned')
        if not fired:
            assert v=={'status':'Planned','delivered':0,'boarded':[],'loaded':[],'actual_depart':None,'actual_arrival':None}
            assert not spans
            continue
        assert v['actual_depart']==dep and v['actual_arrival']==(arr if done else None)
        assert v['boarded']==r[12] and v['loaded']==r[13]
        assert len(v['boarded'])*16000000000<=r[6]
        assert sum(freight[j][1] for j in v['loaded'])<=r[7]
        event(dep,'Dispatch',i)
        for j in r[12]:event(dep,'Board',i,j)
        for j in r[13]:event(dep,'Load',i,j)
        delivered=v['delivered']
        if done:
            assert delivered==w and not spans
            event(arr,'Arrive',i)
            for j in r[12]:event(arr,'Alight',i,j)
            for j in r[13]:event(arr,'Deliver',i,j)
        else:
            assert 0<=delivered<w and r[1] not in active_vehicles
            active+=1;active_vehicles[r[1]]=i
            z=delivered
            for pos,ord,lo,hi in sorted(spans,key=lambda x:(-x[0],x[1])):
                assert lo==z and hi>lo
                z=hi
            assert z==w
        for k,edge in enumerate(path,1):
            expected_a[edge]+=delivered+sum(hi-lo for pos,_,lo,hi in spans if pos>=k)
            expected_b[edge]+=delivered+sum(hi-lo for pos,_,lo,hi in spans if pos>k)
    assert active==sv['active_runs']
    assert expected_a==[d['now']['a'] for d in st['ds']]
    assert expected_b==[d['now']['b'] for d in st['ds']]
    for i,v in enumerate(st['vehicles']):
        ids=sorted(vehicle_runs[i],key=lambda j:(runs[j][5],j));fired=[j for j in ids if runs[j][5]<cut]
        if i in active_vehicles:
            assert v=={'at':None,'active':active_vehicles[i],'ready':0}
        elif fired:
            j=fired[-1];assert runs[j][11]<=cut
            assert v=={'at':runs[j][3],'active':None,'ready':runs[j][11]+160}
        else:
            assert v=={'at':runs[ids[0]][2],'active':None,'ready':0}
    rows={r[0]:r for r in e['rows']}
    phases=collections.Counter(); due=collections.defaultdict(list);completed=0
    for i,(o,v) in enumerate(zip(owners,st['people'])):
        owner=int(o[0][1:]); assert o[2]==16000000000
        final=rows[owner][5]; legs=o[3]
        assert len(final)==len(legs)==2
        done=[t for t in final if t<cut]; j=len(done); completed+=j
        assert v['completed']==done and v['leg']==j
        for k,t in enumerate(done):event(t,'LegComplete',legs[k]['rides'][-1],i)
        if j==len(legs):
            expect='Done';ride=0
        else:
            l=legs[j];ri=l['rides'][0];assert len(l['rides'])==1
            assert final[j]==runs[ri][11]+l['access_out']
            if runs[ri][5]>=cut:
                release=l['release']-day*H
                ready=(release if j==0 else max(release,done[-1]+max(1,l['dwell_before'])))+l['access_in']
                expect={'Waiting':{'ready':ready}};ride=0
            elif runs[ri][11]>cut:
                expect={'On':{'run':ri}};ride=0
            else:
                expect={'Egress':{'due':final[j]}};ride=1
                assert final[j]>=cut
                due[final[j]].append(i)
        assert v['phase']==expect and v['ride']==ride
        phases[expect if isinstance(expect,str) else next(iter(expect))]+=1
    assert completed==sv['completed_legs']
    assert phases['On']==sv['onboard_people'] and phases['Egress']==sv['egress_people']
    assert len(due)==sv['due_buckets'] and sum(map(len,due.values()))==sv['due_people']
    cargo_phases=collections.Counter()
    for i,(o,v) in enumerate(zip(freight,st['cargo'])):
        r=runs[o[2]]
        expect='Waiting' if r[5]>=cut else {'On':{'run':o[2]}} if r[11]>cut else {'Delivered':{'tick':r[11]}}
        assert v==expect
        cargo_phases[expect if isinstance(expect,str) else next(iter(expect))]+=1
    assert cargo_phases['On']==sv['inflight_cargo']
    events=st['events']; ticks=[v['tick'] for v in events]
    assert all(x<=y for x,y in zip(ticks,ticks[1:])) and max(ticks)<=cut
    actual=collections.Counter((v['tick'],v['kind'],v['run'],v['owner']) for v in events)
    assert actual==expected_events and len(events)==sv['events']
    return {'population':n,'day':day,'cut_tick':cut,'state_sha256':c['state_sha256'],
      'run_records':len(runs),'person_records':len(owners),'cargo_records':len(freight),'vehicle_records':len(st['vehicles']),
      'ring_rows':sum(len(x['hist']) for x in st['ds']),'event_records':len(events),'edge_rank_ledgers':36,
      'active_runs':active,'queue_spans':queue_count,'pending_spans':pending_count,'partial_spans':partial,
      'phase_counts':dict(phases),'cargo_phases':dict(cargo_phases),'due_buckets':len(due),
      'actual_prior_activated_ids':len(c['extra']),'saved_prefix_steps':cut//4,'resumed_suffix_steps':rr['suffix_steps'],
      'prefix_steps_reintegrated':0,'final_arm_byte_identical':True,
      'road_bytes':len(road_raw),'outer_bytes':len(ctx_raw)}
arms=[audit(n,d) for n,d in [(1000,0),(100000,0),(100000,1)]]
print(json.dumps({'scope':'Independent exact snapshot reconstruction from prior terminal source and rank partitions, event multiset and chronological order, not independent transition reintegration or proof of authenticity','arms':arms,'totals':{k:sum(x[k] for x in arms) for k in ['run_records','person_records','cargo_records','vehicle_records','ring_rows','event_records','edge_rank_ledgers']}},sort_keys=True,separators=(',',':')))
