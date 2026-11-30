// Independent original-source, ground, fixed bus and mixed rank audit. No MetroFlow imports.
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::Path,
};
const Q: u64 = 16000000000;
const H: u64 = 86400 * 32;
fn a(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}
fn n(v: &Value) -> u64 {
    v.as_u64().unwrap_or_else(|| {
        let x = v.as_f64().unwrap();
        assert!(x >= 0. && x.fract() == 0.);
        x as u64
    })
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn read(p: &Path) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}
fn eq(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-7_f64.max(1e-11 * a.abs().max(b.abs())),
        "{a} != {b}"
    )
}
fn u(t: f64, a: [f64; 2]) -> f64 {
    ((t - a[0]) / (a[1] - a[0])).clamp(0., 1.)
}
struct Graph<'a> {
    ids: Vec<&'a str>,
    ix: BTreeMap<&'a str, usize>,
    nodes: BTreeMap<&'a str, usize>,
    ends: Vec<[usize; 2]>,
    adj: Vec<Vec<usize>>,
    starts: Vec<Vec<usize>>,
    trees: BTreeMap<usize, (Vec<usize>, Vec<usize>)>,
}
impl<'a> Graph<'a> {
    fn new(m: &'a Value) -> Self {
        let st = &m["static"];
        let ids = a(&st["link_ids"]).iter().map(s).collect::<Vec<_>>();
        let ix = ids
            .iter()
            .enumerate()
            .map(|(i, &x)| (x, i))
            .collect::<BTreeMap<_, _>>();
        let all = a(&st["route_arcs"])
            .iter()
            .flat_map(|r| [s(&r[1]), s(&r[2])])
            .collect::<BTreeSet<_>>();
        let nodes = all
            .into_iter()
            .enumerate()
            .map(|(i, v)| (v, i))
            .collect::<BTreeMap<_, _>>();
        let mut ends = vec![[0; 2]; ids.len()];
        let mut starts = vec![vec![]; nodes.len()];
        let mut adj = vec![vec![]; ids.len()];
        for r in a(&st["route_arcs"]) {
            let i = ix[s(&r[0])];
            ends[i] = [nodes[s(&r[1])], nodes[s(&r[2])]];
            starts[ends[i][0]].push(i);
        }
        for r in a(&st["allowed_turns"]) {
            let i = ix[s(&r[0])];
            let j = ix[s(&r[1])];
            assert_eq!(ends[i][1], ends[j][0]);
            adj[i].push(j);
        }
        for v in starts.iter_mut().chain(adj.iter_mut()) {
            v.sort_unstable_by_key(|&i| ids[i]);
        }
        Self {
            ids,
            ix,
            nodes,
            ends,
            adj,
            starts,
            trees: BTreeMap::new(),
        }
    }
    fn tree(&mut self, o: usize) {
        if self.trees.contains_key(&o) {
            return;
        }
        let mut pred = vec![usize::MAX; self.ids.len()];
        let mut end = vec![usize::MAX; self.nodes.len()];
        let mut q = VecDeque::new();
        for &i in &self.starts[o] {
            pred[i] = usize::MAX - 1;
            q.push_back(i);
        }
        while let Some(i) = q.pop_front() {
            let d = self.ends[i][1];
            if end[d] == usize::MAX {
                end[d] = i;
            }
            for &j in &self.adj[i] {
                if pred[j] == usize::MAX {
                    pred[j] = i;
                    q.push_back(j);
                }
            }
        }
        self.trees.insert(o, (pred, end));
    }
    fn has(&mut self, o: usize, d: usize) -> bool {
        if o == d {
            return false;
        }
        self.tree(o);
        self.trees[&o].1[d] != usize::MAX
    }
    fn add_path(&mut self, o: usize, d: usize, q: u64, rank: &mut [u64]) {
        assert!(self.has(o, d));
        let (p, e) = &self.trees[&o];
        let mut i = e[d];
        loop {
            rank[i] += q;
            if p[i] == usize::MAX - 1 {
                break;
            }
            i = p[i];
        }
    }
    fn named(&self, path: &Value, rank: u64, v: &mut [u64]) {
        let p = a(path).iter().map(|x| self.ix[s(x)]).collect::<Vec<_>>();
        assert!(!p.is_empty() && p.iter().copied().collect::<BTreeSet<_>>().len() == p.len());
        for w in p.windows(2) {
            assert!(self.adj[w[0]].contains(&w[1]));
        }
        for i in p {
            v[i] += rank;
        }
    }
}
#[derive(Clone, Debug)]
struct Co {
    id: u64,
    m: u64,
    origin: String,
    dest: String,
    out: [u64; 2],
    home: [u64; 2],
    aa: u64,
    bb: u64,
    law: Option<String>,
    on: usize,
    dn: usize,
}
#[derive(Clone, Debug)]
struct Slot {
    id: String,
    dep: u64,
    cap: u64,
}
fn max_mean(a: [f64; 2], b: [f64; 2]) -> f64 {
    // Independent polynomial integral with endpoint products, not Simpson code.
    let mut k = [a[0], a[1], b[0], b[1]];
    k.sort_by(f64::total_cmp);
    k[3] - k
        .windows(2)
        .map(|z| {
            let (l, r) = (z[0], z[1]);
            let (x, y, z, w) = (u(l, a), u(r, a), u(l, b), u(r, b));
            (r - l) * (2. * x * z + x * w + y * z + 2. * y * w) / 6.
        })
        .sum::<f64>()
}
fn audit(case: &str, raw: &Path, root: &Path) -> Value {
    let m = read(&root.join(format!(
        "artifacts/akm3_k11_original_preflight_20261130/manifests/{case}.dt10.json"
    )));
    let orig = read(&raw.join(format!("{case}_original.json")));
    let alt = read(&raw.join(format!("{case}_residual.json")));
    assert_eq!(orig["case"], case);
    assert_eq!(alt["case"], case);
    assert_eq!(orig["source_sha256"], alt["source_sha256"]);
    assert_eq!(orig["background_sha"], alt["background_sha"]);
    assert_eq!(orig["ground"], alt["ground"]);
    let c = &m["calendar"];
    let st = &m["static"];
    let labels = a(&c["labels"]);
    let mut graph = Graph::new(&m);
    let acts = a(&st["activities"])
        .iter()
        .map(|r| {
            let mx = a(&r[5]).iter().map(|p| f(&p[0])).fold(f(&r[6]), f64::max);
            (
                s(&r[0]),
                (s(&r[1]), graph.nodes[s(&r[3])], mx.ceil() as u64),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let lawkeys = a(&c["laws"])
        .iter()
        .map(|r| {
            (
                (n(&r[0]), n(&r[1]), n(&r[2])),
                s(&labels[n(&r[3]) as usize]),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let laws = a(&st["intrazonal_laws"])
        .iter()
        .map(|r| (s(&r[0]), a(&r[1])))
        .collect::<BTreeMap<_, _>>();
    let win = |i: u64| {
        let p = &c["profiles"][i as usize];
        assert_eq!(a(p).len(), 1);
        [n(&p[0][0]), n(&p[0][1])]
    };
    let mut source = vec![];
    let mut next = 0;
    let mut rank = vec![0u64; graph.ids.len()];
    let mut road_car = 0;
    let mut same = 0;
    let mut missing = 0;
    let mut road_cohorts = 0;
    let mut bus_sum = 0;
    for h in a(&c["homes"]) {
        let hi = n(&h[0]);
        let (ob, on, aa) = acts[s(&labels[hi as usize])];
        for t in a(&c["targets"]) {
            let pi = n(&t[0]);
            let out = win(n(&t[1]));
            let home = win(n(&t[2]));
            for d in a(&t[6]) {
                let di = n(&d[0]);
                let mass = n(&h[1]) * n(&t[3]) * n(&d[1]);
                if mass == 0 {
                    continue;
                }
                let (db, dn, bb) = acts[s(&labels[di as usize])];
                let law = lawkeys.get(&(hi, di, pi)).map(|&x| x.to_owned());
                let cq = mass * 12 / 5;
                assert_eq!(mass * 12 % 5, 0);
                assert_eq!(mass * 3 % 5, 0);
                if law.is_none() {
                    if on == dn {
                        same += 2 * cq
                    } else if graph.has(on, dn) && graph.has(dn, on) {
                        road_car += 2 * cq;
                        road_cohorts += 1;
                        graph.add_path(on, dn, 4 * cq, &mut rank);
                        graph.add_path(dn, on, 4 * cq, &mut rank);
                    } else {
                        missing += 2 * cq
                    }
                }
                source.push(Co {
                    id: next + 1,
                    m: mass,
                    origin: ob.into(),
                    dest: db.into(),
                    out,
                    home,
                    aa,
                    bb,
                    law,
                    on,
                    dn,
                });
                next += 3;
                bus_sum += mass;
            }
        }
        next += n(&h[2]);
    }
    let g = &orig["ground"];
    let rows = a(&g["rows"]);
    let mut rowidx = 0;
    let mut gq = [0u64; 2];
    let mut cdf = vec![[0f64; 2]; 97];
    let mut fast = [0.; 2];
    let mut elapsed = [0.; 2];
    let mut atoms = 0;
    for z in source.iter().filter(|z| z.law.is_some()) {
        let r = &rows[rowidx];
        rowidx += 1;
        let key = z.law.as_ref().unwrap();
        assert_eq!(r["law"], *key);
        assert_eq!(n(&r["id"]), z.id);
        let mass = [z.m * 12 / 5, z.m * 3 / 5];
        assert_eq!([n(&r["car_q"]), n(&r["noncar_q"])], mass);
        assert_eq!(r["outward"], json!(z.out));
        assert_eq!(r["home"], json!(z.home));
        let l = laws[key.as_str()];
        assert_eq!(n(&r["atoms"]), l.len() as u64);
        atoms += l.len();
        let norm = l.iter().map(|p| f(&p[1])).sum::<f64>();
        assert!((norm - 1.).abs() < 1e-12);
        let o = z.out.map(|t| t as f64);
        let h = z.home.map(|t| t as f64);
        let mut e = [0.; 2];
        let mut mx = 0f64;
        let mut fr = 0.;
        for p in l {
            let d = f(&p[0]);
            let w = f(&p[1]) / norm;
            assert!(d >= 0. && w >= 0.);
            let y = h[1].max(o[1] + d + 3600.) + d;
            mx = mx.max(y);
            assert!(y <= 86400.);
            e[0] += w * d;
            e[1] +=
                w * (max_mean(h, [o[0] + d + 3600., o[1] + d + 3600.]) - (h[0] + h[1]) / 2. + d);
            if d <= 120. {
                fr += w * u(43200. - d, o)
            }
            for (k, v) in cdf.iter_mut().enumerate() {
                let t = k as f64 * 900.;
                let prob = u(t - d, o) + u(t - d, h) * u(t - 2. * d - 3600., o);
                for i in 0..2 {
                    v[i] += mass[i] as f64 / Q as f64 * w * prob;
                }
            }
        }
        eq(e[0], f(&r["mean_out_s"]));
        eq(e[1], f(&r["mean_home_s"]));
        eq(mx, f(&r["max_arrival_s"]));
        eq(fr, f(&r["fast_out_fraction"]));
        for i in 0..2 {
            gq[i] += 2 * mass[i];
            fast[i] += fr * mass[i] as f64 / Q as f64;
            elapsed[i] += (e[0] + e[1]) * mass[i] as f64 / Q as f64;
        }
    }
    assert_eq!(rowidx, rows.len());
    assert_eq!(g["completed_leg_q"], json!(gq));
    assert_eq!(n(&g["atom_occurrences"]), atoms as u64);
    for (k, v) in cdf.iter().enumerate() {
        for i in 0..2 {
            eq(v[i], f(&g["cdf_completed_person_leg_equiv"][k][i]));
        }
    }
    for i in 0..2 {
        eq(fast[i], f(&g["fast_out_person_equiv"][i]));
        eq(elapsed[i], f(&g["person_leg_elapsed_s"][i]));
    }
    let mut slots = BTreeMap::<(String, String), Vec<Slot>>::new();
    let mut left = BTreeMap::new();
    let paths = a(&st["corridor_routes"])
        .iter()
        .map(|r| (s(&r[0]), &r[1]))
        .collect::<BTreeMap<_, _>>();
    for r in a(&st["corridors"]) {
        let x = Slot {
            id: s(&r[0]).into(),
            dep: n(&r[3]),
            cap: n(&r[4]) * Q,
        };
        left.insert(x.id.clone(), x.cap);
        slots
            .entry((s(&r[1]).into(), s(&r[2]).into()))
            .or_default()
            .push(x.clone());
        graph.named(paths[x.id.as_str()], 12 * Q, &mut rank);
    }
    assert!(slots
        .keys()
        .all(|(a, b)| !slots.contains_key(&(b.clone(), a.clone()))));
    for x in slots.values_mut() {
        x.sort_by_key(|r| r.dep)
    }
    let mut original = BTreeMap::new();
    let mut reservations = vec![];
    for z in &source {
        let ready = z.out[1] + z.aa;
        if let Some(r) = slots
            .get(&(z.origin.clone(), z.dest.clone()))
            .and_then(|v| v.iter().find(|r| r.dep >= ready))
        {
            let k = left.get_mut(&r.id).unwrap();
            let q = z.m.min(*k);
            *k -= q;
            if q > 0 {
                assert!(original.insert(z.id, q).is_none());
                reservations.push(json!({"id":z.id,"run":r.id,"mass_q":z.m,"q":q,"release_s":z.out[1],"ready_s":ready,"egress_s":z.bb}));
            }
        }
    }
    let orig_q = original.values().sum::<u64>();
    let old = read(&root.join("artifacts/akm4_ready_dispatch_20261130/C07_matrix.json"));
    let reg = &a(&old["cases"])
        .iter()
        .find(|r| r["case"] == case && r["stress"] == false)
        .unwrap()["registry"];
    assert_eq!(&alt["registry"]["prior_registry"], reg);
    let mut added = BTreeMap::<u64, u64>::new();
    for line in a(&reg["lines"]) {
        for r in a(&line["owners"]) {
            let z = &r["cohort"];
            let id = n(&z["id"]);
            let q = n(&z["mass_q"]) - original.get(&id).copied().unwrap_or(0);
            if q > 0 {
                assert!(added.insert(id, q).is_none());
            }
        }
    }
    // Reconstruct all supported cargo rank paths and exact source ids/grams.
    let depot_block = s(&st["depot_block_id"]);
    let depot = acts
        .values()
        .find(|(b, _, _)| *b == depot_block)
        .map(|x| x.1)
        .unwrap_or_else(|| graph.nodes[s(&st["depot_node_or_None"])]);
    let mut cargo = BTreeMap::new();
    let mut cargo_u = 0;
    for r in a(&c["freight"]) {
        let id = s(&r[0]);
        let q = (f(&r[2]) * 1000.).round() as u64;
        let d = acts[s(&labels[n(&r[1]) as usize])].1;
        if graph.has(depot, d) {
            graph.add_path(depot, d, q * (Q / 100000), &mut rank);
            cargo.insert(id, q);
        } else {
            cargo_u += q
        }
    }
    let mut result = vec![];
    for (x, ad) in [(&orig, BTreeMap::new()), (&alt, added.clone())] {
        let mut rank = rank.clone();
        let mut orig_completed = 0;
        let mut orig_board = 0;
        assert_eq!(n(&x["original"]["reserved_q"]), orig_q);
        let runmap = a(&x["original"]["runs"])
            .iter()
            .map(|r| (s(&r["id"]), r))
            .collect::<BTreeMap<_, _>>();
        assert_eq!(runmap.len(), 24);
        for r in runmap.values() {
            assert_eq!(&r["path"], paths[s(&r["id"])]);
            assert_eq!(r["status"], "Done");
            assert_eq!(r["actual_depart"], r["departure_tick"]);
            assert_eq!(n(&r["reserved_q"]) + left[s(&r["id"])], n(&r["seats_q"]));
        }
        let rr = a(&x["original"]["rows"]);
        assert_eq!(rr.len(), reservations.len());
        for (r, want) in rr.iter().zip(&reservations) {
            assert_eq!(&r["reservation"], want);
            let v = runmap[s(&want["run"])];
            let board = n(&v["actual_depart"]);
            assert!(board >= n(&want["ready_s"]) * 32);
            assert_eq!(n(&r["actual_board_tick"]), board);
            assert_eq!(r["carrier_arrival_tick"], v["actual_arrival"]);
            let end = n(&v["actual_arrival"]) + 32 * n(&want["egress_s"]);
            let q = n(&want["q"]);
            orig_board += q;
            if end <= H {
                assert_eq!(n(&r["completed_tick"]), end);
                orig_completed += q
            } else {
                assert!(r["completed_tick"].is_null())
            }
        }
        assert_eq!(n(&x["original"]["completed_outward_q"]), orig_completed);
        assert_eq!(n(&x["original"]["boarded_q"]), orig_board);
        assert_eq!(n(&x["original"]["completed_chain_q"]), 0);
        let added_runs = a(&x["added_runs"]);
        let mut byrun = BTreeMap::new();
        let mut seats = BTreeMap::<u64, u64>::new();
        let mut owner_complete = 0;
        let mut chains = 0;
        for r in added_runs {
            assert!(byrun.insert(n(&r["index"]), r).is_none());
            assert_eq!(r["status"], "Done");
            assert_eq!(r["delivered"], r["rank"]);
            assert_eq!(n(&r["rank"]), 12 * Q);
            graph.named(&r["path"], n(&r["rank"]), &mut rank);
        }
        let mut seen = BTreeSet::new();
        for p in a(&x["added_owners"]) {
            let id = n(&p["id"]);
            let q = n(&p["q"]);
            assert_eq!(ad[&id], q);
            assert!(seen.insert(id));
            let z = &source[source.binary_search_by_key(&id, |z| z.id).unwrap()];
            assert!(q + original.get(&id).copied().unwrap_or(0) <= z.m);
            let legs = a(&p["legs"]);
            let times = a(&p["completed"]);
            assert_eq!(legs.len(), 2);
            assert_eq!(times.len(), 2);
            for (j, l) in legs.iter().enumerate() {
                let (rel, ac, eg) = if j == 0 {
                    (z.out[1], z.aa, z.bb)
                } else {
                    (z.home[1], z.bb, z.aa)
                };
                assert_eq!(n(&l["release"]), rel * 32);
                assert_eq!(n(&l["access_in"]), ac * 32);
                assert_eq!(n(&l["access_out"]), eg * 32);
                assert_eq!(n(&l["dwell_before"]), if j == 0 { 0 } else { 3600 * 32 });
                let rides = a(&l["rides"]);
                let mut ready = rel * 32 + ac * 32;
                if j == 1 {
                    ready = ready.max(n(&times[0]) + 3600 * 32 + ac * 32);
                }
                let mut last = None;
                for i in rides {
                    let ix = n(i);
                    *seats.entry(ix).or_default() += q;
                    let r = byrun[&ix];
                    let dep = n(&r["actual_depart"]);
                    let ar = n(&r["actual_arrival"]);
                    assert!(dep >= ready && ar >= dep);
                    if let Some(v) = last {
                        assert_eq!(r["from"], v);
                    }
                    last = Some(r["to"].clone());
                    ready = ar + 160;
                }
                let end = n(&byrun[&n(rides.last().unwrap())]["actual_arrival"]) + eg * 32;
                assert_eq!(n(&times[j]), end);
                assert!(end <= H);
                owner_complete += q;
            }
            chains += q;
        }
        assert_eq!(seen.len(), ad.len());
        assert!(added_runs.len() <= 24);
        for r in added_runs {
            let q = seats.get(&n(&r["index"])).copied().unwrap_or(0);
            assert_eq!(n(&r["reserved_q"]), q);
            assert_eq!(n(&r["boarded_q"]), q);
            assert!(q <= n(&r["seats_q"]));
        }
        let aq = ad.values().sum::<u64>();
        let mut reasons = [0u64; 3];
        for z in &source {
            let b = original.get(&z.id).copied().unwrap_or(0);
            let a = ad.get(&z.id).copied().unwrap_or(0);
            assert!(b + a <= z.m);
            let reason = match slots.get(&(z.origin.clone(), z.dest.clone())) {
                None => 0,
                Some(v) => {
                    if v.iter().any(|r| r.dep >= z.out[1] + z.aa) {
                        2
                    } else {
                        1
                    }
                }
            };
            reasons[reason] += z.m - b - a;
        }
        let un = reasons.iter().sum::<u64>();
        let res = &x["bus_residual"];
        assert_eq!(n(&res["source_q"]), 2 * bus_sum);
        assert_eq!(
            res["unallocated_outward"],
            json!({"no_direct_service_od_q":reasons[0],"no_ready_fixed_departure_q":reasons[1],"fixed_capacity_or_unselected_q":reasons[2]})
        );
        assert_eq!(n(&res["return_without_reverse_service_q"]), orig_q);
        assert_eq!(n(&res["return_without_parent_support_q"]), un);
        assert_eq!(n(&res["unsupported_leg_q"]), orig_q + 2 * un);
        assert_eq!(n(&x["road_added_bus"]["completed_leg_q"]), owner_complete);
        assert_eq!(n(&x["road_added_bus"]["completed_chain_q"]), chains);
        assert_eq!(n(&x["road_car"]["completed_leg_q"]), road_car);
        assert_eq!(n(&x["source_census"]["car_cohorts"]), road_cohorts);
        assert_eq!(
            x["car_unsupported"],
            json!({"same_service_access_model_unimplemented_q":same,"other_missing_legal_roundtrip_q":missing})
        );
        let modes = &x["modes"];
        let car_q = 2 * bus_sum * 12 / 5;
        let non_q = 2 * bus_sum * 3 / 5;
        for (mode, src, sup, done, unsup) in [
            (
                "car",
                car_q,
                road_car + gq[0],
                road_car + gq[0],
                same + missing,
            ),
            (
                "bus",
                2 * bus_sum,
                orig_q + 2 * aq,
                orig_completed + owner_complete,
                orig_q + 2 * un,
            ),
            ("noncar", non_q, gq[1], gq[1], non_q - gq[1]),
        ] {
            assert_eq!(src, sup + unsup);
            assert_eq!(
                modes[mode],
                json!({"source_q":src,"supported_q":sup,"completed_q":done,"supported_incomplete_q":sup-done,"unsupported_q":unsup,"source_incomplete_q":src-done})
            );
        }
        let cc = &x["cargo"];
        let mut mass = 0;
        let mut ids = BTreeSet::new();
        for z in a(&cc["rows"]) {
            let id = s(&z["id"]);
            assert!(ids.insert(id));
            let q = cargo[id];
            assert_eq!(n(&z["grams"]), q);
            assert_eq!(z["state"]["Delivered"]["tick"], z["arrival"]);
            mass += q;
        }
        assert_eq!(mass + cargo_u, 1000000);
        assert_eq!(n(&cc["delivered_g"]), mass);
        assert_eq!(n(&cc["unsupported_g"]), cargo_u);
        let counts = &x["road_run_counts"];
        assert_eq!(counts["completed"], counts["source"]);
        assert_eq!(n(&counts["cancelled"]) + n(&counts["active"]), 0);
        assert_eq!(
            n(&counts["source"]),
            2 * road_cohorts + 24 + cargo.len() as u64 + added_runs.len() as u64
        );
        assert_eq!(a(&x["road_totals"]).len(), rank.len());
        for (i, r) in a(&x["road_totals"]).iter().enumerate() {
            assert_eq!(r, &json!([rank[i], rank[i]]), "edge {}", graph.ids[i]);
        }
        result.push(json!({"arm":x["arm"],"modes":modes,"original_completed_q":orig_completed,"added_completed_q":owner_complete,"added_pair_chain_q":chains,"added_runs":added_runs.len(),"added_owners":ad.len(),"bus_reasons":res,"cargo_delivered_g":mass,"cargo_unsupported_g":cargo_u,"physical_state_sha":x["actual_state_sha"]}));
    }
    json!({"case":case,"cohorts":source.len(),"ground_rows":rowidx,"ground_atom_occurrences":atoms,"ground_completed_q":gq,"ground_mean_elapsed_s":[elapsed[0]/(gq[0]as f64/Q as f64),elapsed[1]/(gq[1]as f64/Q as f64)],"ground_fast_out_person_equiv":fast,
 "road_car_cohorts":road_cohorts,"road_rank_ledgers":rank.len()*2,"fixed_original_allocations":reservations.len(),"original_q":orig_q,"same_portal_car_q":same,"other_missing_car_q":missing,"arms":result})
}
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let raw = Path::new(&args[1]);
    let root = Path::new(&args[2]);
    let v = [
        "valley_weekday_s7",
        "river_weekday_s17",
        "coastal_weekend_s41",
    ]
    .into_iter()
    .map(|c| audit(c, raw, root))
    .collect::<Vec<_>>();
    println!(
        "{}",
        json!({"scope":"Independent source factors, ground marginal pushforward, original allocation and actual added owner clock/capacity, exact full road rank reconstruction; no independent traffic reintegration","cities":v})
    );
}
