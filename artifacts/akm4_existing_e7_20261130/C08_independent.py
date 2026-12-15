"""Independent geometry/source/terminal rank audit. No MetroFlow runtime imports."""
import collections as C, gzip, hashlib, json, math, struct
from pathlib import Path
HERE=Path(__file__).resolve().parent
ROOT=HERE.parent.parent
M=ROOT/'artifacts/akm3_k11_original_preflight_20261130/manifests'
HZ=32; DAY=86400*HZ; Q=16000000000
CASES={'valley':'valley_weekday_s7','river':'river_weekday_s17','coastal':'coastal_weekend_s41'}
sha=lambda b:hashlib.sha256(b).hexdigest()
enc=lambda x:json.dumps(x,separators=(',',':'),ensure_ascii=False).encode()
def read(p):
    return json.loads(p.read_bytes())
def gz(p):
    return gzip.decompress(p.read_bytes())
def manifest(city):
    p=M/(CASES[city]+'.dt10.json')
    return p.read_bytes(),read(p)
def independent_geometry(city,g):
    raw,m=manifest(city);s=m['static']
    ids=s['link_ids'];ends={r[0]:tuple(r[1:]) for r in s['route_arcs']}
    assert sha(raw)==g['source_sha256']
    assert s['city_identity']==g['source_city'] and s['schedule_identity']==g['source_schedule']
    assert len(ids)==g['original_links']==len(ends)
    nodes=sorted({x for a in ends.values() for x in a})
    assert g['stops']==nodes and len(nodes)==g['original_nodes']
    turns={tuple(x) for x in s['allowed_turns']}
    assert len(turns)==g['original_turns']
    # Independent SCC decomposition by iterative DFS postorder and reverse reachability.
    adj={x:[] for x in ids};rev={x:[] for x in ids};start=C.defaultdict(list)
    for u,v in turns:
        assert ends[u][1]==ends[v][0]
        adj[u].append(v);rev[v].append(u)
    for x in ids:start[ends[x][0]].append(x)
    for z in list(adj.values())+list(start.values()):z.sort()
    seen=set();order=[]
    for u in ids:
        if u in seen:continue
        seen.add(u);stack=[(u,iter(adj[u]))]
        while stack:
            v,it=stack[-1]
            w=next(it,None)
            if w is None:stack.pop();order.append(v)
            elif w not in seen:seen.add(w);stack.append((w,iter(adj[w])))
    seen=set();components=[]
    for u in reversed(order):
        if u in seen:continue
        group={u};q=[u];seen.add(u)
        while q:
            v=q.pop()
            for w in rev[v]:
                if w not in seen:seen.add(w);group.add(w);q.append(w)
        components.append(group)
    keep=min(components,key=lambda c:(-len(c),min(c)))
    assert len(keep)==g['scc_links']
    incoming={ends[x][1] for x in keep};outgoing={ends[x][0] for x in keep}
    candidates=sorted({a[3] for a in s['activities'] if json.loads(a[0]).get('kind')=='residential' and a[3] in incoming and a[3] in outgoing})
    assert len(candidates)==g['eligible_anchors']>=16
    anchors=[candidates[i*(len(candidates)-1)//15] for i in range(16)]
    assert anchors==[nodes[i] for i in g['anchors']]
    bridge=min((x.rsplit('|',1)[0] for x in keep if x.startswith('b:')),default=None)
    assert bridge==g['selected_bridge_prefix']
    ban={x for x in ids if bridge is not None and x.rsplit('|',1)[0]==bridge}
    def bfs(o,d,excluded):
        q=C.deque(x for x in start[o] if x in keep and x not in excluded);pred={x:None for x in q}
        while q:
            u=q.popleft()
            if ends[u][1]==d:
                p=[]
                while u is not None:p.append(u);u=pred[u]
                return p[::-1]
            for v in adj[u]:
                if v in keep and v not in excluded and v not in pred:pred[v]=u;q.append(v)
        return None
    lengths={x:g0[0] for x,g0 in zip(ids,s['groups'])}
    chosen=g['edges'];chosen_ids=[e['id'] for e in chosen]
    ix={e:i for i,e in enumerate(chosen_ids)}
    used=set(); paths={}; rounding=[]; lens=[]; hops=[]; detours=[]
    assert len(g['routes'])==240
    for r in g['routes']:
        h,d=r['h'],r['d']
        assert h!=d and (h,d) not in paths
        primary=bfs(anchors[h],anchors[d],set())
        assert primary is not None
        alternate=bfs(anchors[h],anchors[d],ban) if set(primary)&ban else None
        assert [chosen_ids[i] for i in r['primary']]==primary
        assert (None if r['alternate'] is None else [chosen_ids[i] for i in r['alternate']])==alternate
        for path in [primary]+([alternate] if alternate else []):
            assert len(set(path))==len(path) and all(z in turns for z in zip(path,path[1:]))
            used.update(path)
            original=sum(lengths[x] for x in path);aligned=sum(chosen[ix[x]]['length_m'] for x in path)
            assert 0<=aligned-original<5*len(path)+1e-8
            rounding.append(aligned-original)
        pl=sum(chosen[ix[x]]['length_m'] for x in primary);lens.append(pl);hops.append(len(primary))
        if alternate:detours.append(sum(chosen[ix[x]]['length_m'] for x in alternate)-pl)
        paths[h,d]=r
    assert used==set(chosen_ids)
    assert chosen_ids==[x for x in ids if x in used]
    assert g['closed_edges']==[i for i,x in enumerate(chosen_ids) if x in ban]
    for e in chosen:
        x=e['id'];l=lengths[x];aligned=e['length_m']
        assert tuple(nodes[i] for i in (e['from'],e['to']))==ends[x]
        assert e['original_length_bits']==struct.unpack('<Q',struct.pack('<d',l))[0]
        assert aligned%5==0 and 0<=aligned-l<5
        assert 1920*aligned==800*(4*aligned//5+8*aligned//5)
    freight=[(x[0],round(x[2]*1000)) for x in m['calendar']['freight']]
    assert len({x[0] for x in freight})==len(freight) and sum(x[1] for x in freight)==1000000
    stats={'original_links':len(ids),'scc_links':len(keep),'eligible_anchors':len(candidates),
       'anchors':anchors,'projected_links':len(chosen),'primary_paths':len(paths),'alternates':len(detours),
       'closed_edges':[chosen_ids[i] for i in g['closed_edges']],
       'primary_min_m':min(lens),'primary_max_m':max(lens),'primary_mean_m':sum(lens)/len(lens),
       'primary_max_hops':max(hops),'max_path_rounding_m':max(rounding),
       'max_path_free_time_bias_s':max(rounding)/10,'freight_source_rows':len(freight)}
    return paths,freight,stats
def destination(i,h):
    side=1-h//8 if i//16%2==0 else h//8
    return 8*side+(h%8+1+i//32%7)%8
def cohort(i,n,w):
    cursor=0;used=0
    for p,tot in [(0,n//10 if w else n*40//100),(1,0 if w else n*5//100),(2,n*40//100 if w else n*15//100)]:
        car=tot*60//100;bus=(n//8 if w else n*15//100)-used if p==2 else tot*25//100
        used+=bus
        for mode,count in [('Car',car),('Bus',bus),('Walk',tot-car-bus)]:
            if cursor<=i<cursor+count:return p,mode
            cursor+=count
    return 3,'Stationary'
def windows(p,w):
    return ([(32400,36000,50400,54000),(36000,39600,50400,54000),(36000,43200,57600,64800)] if w else
            [(25200,32400,61200,68400),(28800,32400,54000,57600),(36000,39600,46800,50400)])[p]
def nominal(i,p,j,w):
    lo,hi=windows(p,w)[2*j:2*j+2]
    return HZ*(lo+(i*2654435761+(j+1)*104729)%(hi-lo))
def audit_arm(x,paths,freight):
    city=x['city'];n=x['population'];w=x['weekend'];g=x['geometry'];edges=g['edges']
    assert not x['release_accepted']
    assert len(x['epochs'])==3 and x['status']=='COMPLETE_THREE_DAYS'
    extra=[];stock=[0]*16;day_out=[]
    counts=C.Counter()
    for day,e in enumerate(x['epochs']):
        assert e['day']==day and e['absolute_start_tick']==day*DAY
        assert e['observation_tick']==day*DAY+43200*HZ and e['update_tick']==(day+1)*DAY
        assert e['extra_before']==extra
        assert all(e['boundary'].values())
        assert e['executed_steps']+e['skipped_steps']==DAY//4==e['work']['steps']
        assert all(not q for q in e['queues']+e['pending'])
        runs=e['road_runs'];owners=e['road_owners'];rows=e['rows'];cargo=e['cargo'];vehicles=e['vehicles']
        assert len(rows)==n and len(runs)==2*len(vehicles)
        assert e['road_completed_runs']==len(runs) and e['road_cancelled_runs']==e['road_active_runs']==0
        counts.update({'owner_day_records':len(rows),'road_owner_records':len(owners),'vehicle_runs':len(runs),'vehicle_records':len(vehicles),
                       'cargo_records':len(cargo),'rank_ledgers':len(edges)})
        expected_rank=[0]*len(edges);run_pairs=C.defaultdict(list);riders=C.defaultdict(list);loads=C.defaultdict(list)
        for i,r in enumerate(runs):
            cl,v,o,d,path,dep,seats,cg,st=r
            h=g['anchors'].index(o);dest=g['anchors'].index(d);q=paths[h,dest]
            expected=(q['alternate'] or q['primary']) if (v//16+v)%2==0 else q['primary']
            assert path==expected
            rank={'Car':7680,'Bus':15360,'Truck':19200}[cl]
            assert st['status']=='Done' and st['delivered']==rank and st['actual_depart']==dep
            assert dep<st['actual_arrival']<=DAY
            assert st['actual_arrival']-dep>=sum(edges[j]['length_m']*16//5 for j in path)
            assert len(st['boarded'])*Q<=seats
            assert sum(cargo[j][0]['grams'] for j in st['loaded'])<=cg
            run_pairs[v].append(i)
            for j in path:expected_rank[j]+=rank
        assert e['road_totals']==[[r,r] for r in expected_rank]
        for v,pair in run_pairs.items():
            assert len(pair)==2
            a,b=map(runs.__getitem__,pair)
            assert a[0]==b[0] and (a[2],a[3])==(b[3],b[2])
            assert a[-1]['actual_arrival']+160<=b[5]
            assert vehicles[v]=={'at':a[2],'active':None,'ready':b[-1]['actual_arrival']+160}
        byid={}
        for i,(o,st) in enumerate(owners):
            owner=int(o['id'][1:]);assert o['q']==Q and owner not in byid
            byid[owner]=(i,o,st)
            assert st['phase']=='Done' and st['leg']==2 and st['ride']==0
            assert len(o['legs'])==2 and len(st['completed'])==2
            for leg,t in zip(o['legs'],st['completed']):
                ri,=leg['rides'];riders[ri].append(i)
                assert t==runs[ri][-1]['actual_arrival']+leg['access_out']
        mass=0
        for i,((o,z),(oid,grams)) in enumerate(zip(cargo,freight,strict=True)):
            assert (o['id'],o['grams'])==(oid,grams)
            ri=o['run'];r=runs[ri]
            assert r[0]=='Truck' and z=={'Delivered':{'tick':r[-1]['actual_arrival']}}
            assert o['ready']==day*DAY+r[5]
            dep=r[5]//HZ;lo=32400 if i*5<len(freight)*3 else 54000
            assert lo<=dep<lo+3600
            loads[ri].append(i);mass+=grams
        assert mass==e['cargo_requested_g']==e['cargo_delivered_g']==1000000
        for i,r in enumerate(runs):
            assert sorted(r[-1]['boarded'])==riders[i] and sorted(r[-1]['loaded'])==loads[i]
        access=[[0,0] for _ in range(16)];free=[[0,0] for _ in range(16)]
        modes=C.defaultdict(lambda:[0,0,0]);req=elapsed=cross=0
        for i,r in enumerate(rows):
            owner,h,mode,d,rel,done=r
            assert owner==i and h==i%16
            p,base_mode=cohort(i,n,w)
            if i in extra:p,base_mode=2,'Car'
            assert mode==base_mode
            modes[mode][0]+=1
            if mode=='Stationary':
                assert d is None and rel is None and not done and i not in byid
                continue
            assert d==destination(i,h) and len(rel)==len(done)==2
            for j in range(2):
                lo,hi=windows(p,w)[2*j:2*j+2]
                assert lo*HZ<=rel[j]<hi*HZ and rel[j]<=done[j]<=DAY
            assert done[1]>=done[0]+3600*HZ
            if mode=='Walk':
                assert i not in byid
                L=200 if h//8==d//8 else 500
                travel=(L*5*HZ+7*4-1)//(7*4)*4+HZ
                assert done==[rel[0]+travel,max(rel[1],rel[0]+travel+3600*HZ)+travel]
                lower=travel
            else:
                k,o,st=byid[i]
                assert o['class']==mode and st['completed']==done
                for j,l in enumerate(o['legs']):
                    assert l['release']==rel[j]+day*DAY and l['access_in']==0 and l['access_out']==HZ
                    ri,=l['rides'];rr=runs[ri]
                    assert rr[5]==rel[j]
                    assert [rr[2],rr[3]]==[g['anchors'][a] for a in ([h,d] if j==0 else [d,h])]
                    if mode=='Car':assert rel[j]==nominal(i,p,j,w)
                    else:
                        rep=min(int(owners[z][0]['id'][1:]) for z in riders[ri])
                        assert len(riders[ri])<=25 and rel[j]==nominal(rep,p,j,w)
                lower=sum(edges[j]['length_m']*16//5 for j in runs[o['legs'][0]['rides'][0]][4])+HZ
            if mode=='Walk':assert all(rel[j]==nominal(i,p,j,w) for j in (0,1))
            assert done[0]-rel[0]>=lower
            req+=2;elapsed+=sum(t-r for t,r in zip(done,rel));cross+=2*int(h//8!=d//8)
            access[h][1]+=1;access[h][0]+=int(done[0]<=43200*HZ and done[0]-rel[0]<=120*HZ)
            free[h][1]+=1;free[h][0]+=int(lower<=120*HZ and rel[0]+lower<=43200*HZ)
            modes[mode][1]+=2;modes[mode][2]+=2
        met=e['metrics']
        assert met=={'requested':req,'completed':req,'censored':0,'truncated_ticks':elapsed,'completed_chains':req//2,
                     'cross_side_requested':cross,'cross_side_completed':cross,'by_mode':dict(modes),'access':access}
        assert req==2*(n*(50 if w else 60)//100+len(extra))
        assert sha(enc([r[:5] for r in rows]))==e['source_od_sha256']
        new=[];used=[0]*16;quota=(n+1599)//1600
        if day<2:
            prior=set(extra)
            for i in range(n*(50 if w else 60)//100,n):
                h=i%16;d=destination(i,h);a,b=access[h]
                if i not in prior and used[h]<quota and b>0 and 2*a>=b and stock[d]<2*quota:
                    used[h]+=1;stock[d]+=1;new.append(i)
        assert new==e['activated_after'] and stock==e['destination_spare_used']
        extra.extend(new)
        counts['requested_legs']+=req
        assert all(a<=f and b==c for (a,b),(f,c) in zip(access,free))
        day_out.append({'day':day,'requested':req,'completed':req,'mean_elapsed_s':elapsed/HZ/req,
          'fast_access_good':sum(a for a,b in access),'fast_access_total':sum(b for a,b in access),
          'max_home_access_fraction':max(a/b for a,b in access if b),
          'max_home_free_time_upper_fraction':max(a/b for a,b in free if b),
          'homes_free_upper_can_qualify':sum(b>0 and 2*a>=b for a,b in free),
          'fast_access_free_upper':sum(a for a,b in free),'qualifying_homes':sum(b>0 and 2*a>=b for a,b in access),
          'new_activated':len(new),'road_completed_runs':len(runs),'cargo_delivered_g':mass,
          'actual_rank_sum':sum(expected_rank),'transfer_operations':e['work']['transfer_operations']})
    return {'city':city,'population':n,'weekend':w,'days':day_out,'counts':dict(counts)}
arms=[];geo={};total=C.Counter();gdata={};source={}
for city in CASES:
    for day in ('weekday','weekend'):
        p=HERE/f'C07_{city}_{day}_n1000_r1.json.gz';x=json.loads(gz(p))
        if city not in geo:
            paths,freight,stats=independent_geometry(city,x['geometry']);geo[city]=stats
            gdata[city]=x['geometry'];source[city]=(paths,freight)
        assert x['geometry']==gdata[city]
        a=audit_arm(x,*source[city]);arms.append(a);total.update(a['counts'])
for city,day in [('river','weekday'),('coastal','weekend')]:
    x=json.loads(gz(HERE/f'C07_{city}_{day}_n100000_r1.json.gz'))
    assert x['geometry']==gdata[city]
    a=audit_arm(x,*source[city]);arms.append(a);total.update(a['counts'])
pairs=[]
for city in CASES:
    a,b=[next(x for x in arms if x['city']==city and x['population']==1000 and x['weekend']==w)['days'][0] for w in (False,True)]
    pairs.append({'city':city,'weekday_mean_s':a['mean_elapsed_s'],'weekend_mean_s':b['mean_elapsed_s'],
                  'weekend_minus_weekday_s':b['mean_elapsed_s']-a['mean_elapsed_s'],
                  'relative_change':b['mean_elapsed_s']/a['mean_elapsed_s']-1})
old=[]
for city in ['river','coastal']:
    p=ROOT/f'artifacts/akm3_k13_heldout_cities_20261130/runs/{CASES[city]}/full.json'
    x=read(p);c=x['plan']['census'];last=x['phases'][-1]
    assert last['time_s']==86400
    requested=c['source_car_q']+c['source_bus_q']+c['source_noncar_q']
    done=last['car']['completed_q']+last['bus']['completed_q']
    assert requested%Q==0
    old.append({'city':city,'scope':'historical K13 original-source weighted reference, distinct law and denominator',
                'requested_person_legs':requested/Q,'completed_person_legs':done/Q,'uncompleted_or_unsupported_person_legs':(requested-done)/Q,
                'car_completed':last['car']['completed_q']/Q,'bus_completed':last['bus']['completed_q']/Q,
                'noncar_unassessed':c['source_noncar_q']/Q,'cargo_delivered_g':last['cargo']['delivered_g'],
                'source_receipt_sha256':sha(p.read_bytes())})
print(json.dumps({'scope':'Independent Python offline reconstruction of frozen source geometry, BFS and path legality, aligned lengths, actual owner clocks/rank/vehicle/cargo/activation and day-type contrasts; not independent solver or original source equivalence',
 'geometry':geo,'arms':arms,'totals':dict(total),'paired_day_type':pairs,'historical_original_source':old,
 'matched_geometry':True,'primary_days':24},sort_keys=True,separators=(',',':')))
