#!/usr/bin/env python3
"""L5 patch (run side): full-denominator realized accessibility of the completed day, bound to its manifest."""
import sys, pathlib
S = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src"

def sub(path, old, new, count=1):
    p = S / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f"{path}: expected {count} of {old[:70]!r}, found {n}")
    p.write_text(t.replace(old, new))

M = "v1_qim_mm.rs"
sub(M, '''            "outward_by_mode": modes, "blocks": rows, "d08_rows": d08, "route_cost_verification": verify})
    }
}
''', r'''            "outward_by_mode": modes, "blocks": rows, "d08_rows": d08, "route_cost_verification": verify})
    }

    /// Full-denominator realized accessibility of the completed day (qim-access-full-v1). Every
    /// requested outward person-leg counts once at its origin block door with its fate at the end
    /// of the run: completed (door-to-door cost = completion - release, every mode), unreachable
    /// (no legal path, stop, line or service at release), unfinished (released, not completed:
    /// stranded, waiting, on board, walking, on the road) or model-unsupported (no representation).
    /// Measures over all requested persons of the origin: completion probability, completion
    /// within each budget, mean of exp(-cost/tau) with 0 for every person not completed (and its
    /// standard error), the full-denominator median cost (the ceil(r/2)-th smallest cost with every
    /// person not completed ranked last; null when fewer than half completed), and the survivor
    /// mean over completed persons (the legacy D08 input). A block without a request has no
    /// observation; it is not an inaccessible block. OD rows keep the requested pairs only.
    pub(crate) fn mm_full_access(&self) -> serde_json::Value {
        let Some(mm) = self.mm.as_ref() else { return serde_json::Value::Null };
        let end = self.road_state.t;
        let tau = ACCESS_TAU;
        // Per origin door: completed costs (one entry per person) and
        // [requested, unreachable, stranded, other unfinished, unsupported].
        let mut costs: BTreeMap<u32, Vec<f64>> = BTreeMap::new();
        let mut cnt: BTreeMap<u32, [f64; 5]> = BTreeMap::new();
        // Per requested (origin, destination): [requested, completed, within b0, within b1, sum cost, sum exp].
        let mut od: BTreeMap<(u32, u32), [f64; 6]> = BTreeMap::new();
        let mut hours = vec![[0f64; 24]; 5];
        let mut add = |o: u32, d: u32, m: usize, persons: f64, release: f64, complete: f64, fate: u8| {
            let c = cnt.entry(o).or_insert([0.; 5]);
            c[0] += persons;
            if (1..=4).contains(&fate) {
                c[fate as usize] += persons;
            }
            let e = od.entry((o, d)).or_insert([0.; 6]);
            e[0] += persons;
            if m < 5 && release.is_finite() {
                hours[m][((release / 3600.).floor().max(0.) as usize).min(23)] += persons;
            }
            if fate == 0 {
                let x = complete - release;
                let v = costs.entry(o).or_default();
                for _ in 0..persons.round() as usize {
                    v.push(x);
                }
                e[1] += persons;
                if x <= ACCESS_BUDGETS[0] {
                    e[2] += persons;
                }
                if x <= ACCESS_BUDGETS[1] {
                    e[3] += persons;
                }
                e[4] += persons * x;
                e[5] += persons * (-x / tau).exp();
            }
        };
        let done = |c: f64| c.is_finite() && c <= end + 1e-9;
        for v in self.vtrips.iter().filter(|v| v.mode == 0 && self.legs[v.leg as usize].2.is_none()) {
            let (o, d) = mm.leg_doors[v.leg as usize];
            add(o, d, 0, v.occupants as f64, v.release, v.complete, if done(v.complete) { 0 } else { 3 });
        }
        for it in self.itrips.iter().filter(|it| self.legs[it.leg as usize].2.is_none()) {
            let (o, d) = mm.leg_doors[it.leg as usize];
            add(o, d, 1, it.persons as f64, it.release, it.complete, if done(it.complete) { 0 } else { 3 });
        }
        for tr in mm.trips.iter().filter(|t| self.legs[t.leg as usize].2.is_none()) {
            let m = match tr.mode { MODE_TRANSIT => 2, MODE_WALK => 3, _ => 4 };
            let fate = match tr.status {
                ST_DONE if done(tr.complete) => 0,
                ST_UNREACHABLE => 1,
                ST_STRANDED => 2,
                _ => 3,
            };
            add(tr.origin, tr.dest, m, 1., tr.release, tr.complete, fate);
        }
        let mut uns: Vec<(u32, u32)> = mm.leg_persons.iter().map(|(&l, &c)| (l, c)).collect();
        uns.sort_unstable();
        for (l, c) in uns {
            let (md, o, d, _, _) = mm.leg_mm[l as usize];
            if md == MODE_UNSUPPORTED && self.legs[l as usize].2.is_none() {
                add(o, d, 5, c as f64, f64::NAN, f64::NAN, 4);
            }
        }
        let name = |o: u32| if o == u32::MAX { "no_door".to_string() } else { mm.net.door_block[o as usize].clone() };
        let total_jobs: f64 = mm.jobs.iter().map(|j| j.1).sum();
        let job_of: HashMap<u32, f64> = mm.jobs.iter().map(|j| (j.0, j.1)).collect();
        let mut rows = Vec::new();
        for &(o, residents, _) in &mm.homes {
            let c = cnt.get(&o).copied().unwrap_or([0.; 5]);
            let r = c[0];
            if r <= 0. {
                rows.push(serde_json::json!({"block": name(o), "door": o, "residents": residents, "requested": 0., "no_observation": true}));
                continue;
            }
            let mut v = costs.get(&o).cloned().unwrap_or_default();
            v.sort_by(f64::total_cmp);
            let k = v.len() as f64;
            let within: Vec<f64> = ACCESS_BUDGETS.iter().map(|b| v.iter().filter(|&&x| x <= *b).count() as f64).collect();
            let e1: f64 = v.iter().map(|x| (-x / tau).exp()).sum();
            let e2: f64 = v.iter().map(|x| (-2. * x / tau).exp()).sum();
            let imp = e1 / r;
            let var = (e2 / r - imp * imp).max(0.);
            let mid = ((r / 2.).ceil() as usize).max(1);
            let median = if v.len() >= mid { Some(v[mid - 1]) } else { None };
            let cov: f64 = od.range((o, 0)..=(o, u32::MAX)).filter(|(_, x)| x[0] > 0.).map(|(&(_, d), _)| job_of.get(&d).copied().unwrap_or(0.)).sum();
            rows.push(serde_json::json!({"block": name(o), "door": o, "residents": residents, "requested": r, "completed": k,
                "unreachable": c[1], "stranded": c[2], "unfinished": c[2] + c[3], "unsupported": c[4],
                "within_budget": within, "completion_probability": k / r,
                "budget_probability": within.iter().map(|w| w / r).collect::<Vec<_>>(),
                "impedance_mean": imp, "impedance_se": (var / r).sqrt(), "median_full_s": median,
                "conditional_mean_s": if k > 0. { Some(v.iter().sum::<f64>() / k) } else { None },
                "requested_opportunity_coverage": if total_jobs > 0. { cov / total_jobs } else { 0. }, "no_observation": false}));
        }
        let mut tot = [0f64; 6];
        for (o, c) in &cnt {
            tot[0] += c[0];
            tot[1] += costs.get(o).map_or(0., |v| v.len() as f64);
            for j in 1..5 {
                tot[j + 1] += c[j];
            }
        }
        let od_rows: Vec<serde_json::Value> = od.iter().filter(|(_, x)| x[0] > 0.)
            .map(|(&(o, d), x)| serde_json::json!([name(o), name(d), x[0], x[1], x[2], x[3], x[4], x[5]])).collect();
        let hnames = ["car", "intrazonal", "transit", "walk", "bike"];
        let mut hrs = serde_json::Map::new();
        for (k, n) in hnames.iter().enumerate() {
            hrs.insert(n.to_string(), serde_json::json!(hours[k].to_vec()));
        }
        serde_json::json!({"schema": "qim_access_full_v1", "end_s": end, "budgets_s": ACCESS_BUDGETS, "tau_s": tau,
            "opportunities": "jobs by destination block (support of every purpose)", "total_opportunities": total_jobs,
            "totals": {"requested": tot[0], "completed": tot[1], "unreachable": tot[2], "stranded": tot[3],
                "unfinished": tot[3] + tot[4], "unsupported": tot[5]},
            "rows": rows, "od_columns": ["origin", "destination", "requested", "completed", "within_b0", "within_b1", "sum_cost_s", "sum_exp"],
            "od": od_rows, "requests_by_release_hour": hrs})
    }
}
''')

E = "v1_qim_engine.rs"
sub(E, '''    let mm_input = cfg.load_mm(&manifest)?;
    let mm_manifest = mm_input.as_ref().map(|_| manifest.clone());
    let mut routing = QimRouting::from_manifest(&manifest)?;''', '''    let mm_input = cfg.load_mm(&manifest)?;
    let mm_manifest = mm_input.as_ref().map(|_| manifest.clone());
    let binding = serde_json::json!({"manifest_static_identity": manifest["static"]["identity"],
        "city_identity": manifest["calendar"]["city_identity"], "model_identity": cfg.identity(), "run_spec": cfg.canonical()});
    let mut routing = QimRouting::from_manifest(&manifest)?;''')
sub(E, '''            let out = serde_json::json!({"snapshots": q.mm.as_ref().map(|m| m.access_rows.clone()), "realized": realized,''',
    '''            let mut binding = binding.clone();
            binding["end_s"] = serde_json::json!(q.road_state.t);
            let out = serde_json::json!({"binding": binding, "full": q.mm_full_access(), "snapshots": q.mm.as_ref().map(|m| m.access_rows.clone()), "realized": realized,''')
print("patched l5")
