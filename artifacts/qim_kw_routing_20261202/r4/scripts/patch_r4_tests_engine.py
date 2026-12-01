#!/usr/bin/env python3
"""R4 (part 2): route tests for exit waits and the nominal factor during closures; engine: strict
METROFLOW_QIM_TRIP_CELLS, OD progress recomputed on decode, freight test fails without its
manifest, and an engine test of the switch contract and restart with real switches."""
import sys

W = '/home/cosmosapjw/metroflow_qim_routing_20261202/crates/metroflow-rust/src'
P = W + '/v1_qim_route.rs'
s = open(P, encoding='utf-8').read()
R = [
("""        assert_eq!(r.closure_wait(2, 500.), 500.);
        assert_eq!(r.closure_wait(2, 1500.), 0.);
        assert!((r.mu(2, 500., 1.) - 0.125).abs() < 1e-12, "closed: rate after reopening");
        assert!((r.factor(2, 1500.) - 0.5).abs() < 1e-12);
    }""", """        assert_eq!(r.closure_wait(2, 500.), 500.);
        assert_eq!(r.closure_wait(2, 1500.), 0.);
        assert!((r.mu(2, 500., 1.) - 0.25).abs() < 1e-12, "closed: nominal rate, the later window is not read");
        assert!((r.mu(2, 1500., 1.) - 0.125).abs() < 1e-12, "window in force");
        assert!((r.factor(2, 1500.) - 0.5).abs() < 1e-12);
        // A closure that starts while the vehicle is on the link holds it at the exit: entering c
        // at 995 s (open) and reaching its end at 1,015 s inside a closure on [1,010, 1,100) costs
        // 85 s more, so the path via b (65 s) wins; entry-only waiting would have taken c (55 s).
        let mut x = router(serde_json::json!([[2, 1010.0, 1100.0, 0.0]]));
        let free = x.free.clone();
        assert_eq!(x.td_path(&free, 0, 4, 985., &[], f64::INFINITY).0, Some((65.0, vec![0, 1, 4])));
        assert_eq!(x.path_cost(&free, &vec![0.; 5], &[0, 2, 3, 4], 985.), (140.0, 85.0));
    }"""),
]
for old, new in R:
    if s.count(old) != 1:
        sys.exit('route test anchor')
    s = s.replace(old, new)
open(P, 'w', encoding='utf-8').write(s)

E = W + '/v1_qim_engine.rs'
s = open(E, encoding='utf-8').read()
R = [
("""        let watch: Vec<usize> = std::env::var("METROFLOW_QIM_TRIP_CELLS")
            .ok()
            .map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect())
            .unwrap_or_default();""", """        let watch: Vec<usize> = match std::env::var("METROFLOW_QIM_TRIP_CELLS") {
            Ok(s) => s
                .split(',')
                .filter(|x| !x.trim().is_empty())
                .map(|x| x.trim().parse::<usize>().map_err(|_| bad("METROFLOW_QIM_TRIP_CELLS: cell indices")))
                .collect::<CoreResult<Vec<_>>>()?,
            Err(_) => Vec::new(),
        };"""),
("""        if r.i != bytes.len() { return Err(bad("QIM state trailing bytes")); }
        self.road_state = rs;""", """        if r.i != bytes.len() { return Err(bad("QIM state trailing bytes")); }
        self.road_state = rs;
        // OD snapshot progress is not state: snapshots due by the last completed step start were
        // taken by the run that saved the state.
        let (t_now, dt) = (self.road_state.t, self.dt);
        if let Some(route) = self.route.as_mut() {
            route.od_next = route.od_times.iter().filter(|&&x| x <= t_now - dt + 1e-9).count();
        }"""),
("""        let Some(manifest) = valley_manifest() else {
            eprintln!("Valley manifest missing; freight tour test skipped");
            return;
        };""", """        let manifest = valley_manifest().expect("Valley manifest (artifacts/akm3_k11_original_preflight_20261130) is required");"""),
]
for old, new in R:
    if s.count(old) != 1:
        sys.exit('engine anchor: ' + old[:60])
    s = s.replace(old, new)
# Engine test of the route-choice contract with real switches (bridge closure 07:00-12:00).
old = """                    assert!(q.consignment_done[k].is_finite() && q.consignment_done[k] >= c.ready, "consignment {k} completion time");
                }
            }
        }
    }
}"""
new = """                    assert!(q.consignment_done[k].is_finite() && q.consignment_done[k] >= c.ready, "consignment {k} completion time");
                }
            }
        }
    }

    /// Route-choice contract with real switches: Valley with both directions of the g10 bridge
    /// closed 07:00-12:00 (announced). Only cars switch; a switched route keeps the trip's first and
    /// last link and is a chain of allowed turns; en-route switches respect route_max (also 0); the
    /// state round-trips through encode/decode in a fresh engine during the closure and both
    /// engines stay bit-identical afterwards.
    #[test]
    fn qim_dynamic_routing_switch_contract_and_restart() {
        let mut manifest = valley_manifest().expect("Valley manifest is required");
        {
            let st = manifest["static"].as_object_mut().unwrap();
            let w = st.get_mut("windows").unwrap().as_array_mut().unwrap();
            w.push(serde_json::json!([0, 25200.0, 43200.0, 0.0]));
            w.push(serde_json::json!([1, 25200.0, 43200.0, 0.0]));
            st.insert("identity".into(), serde_json::json!("test-bridge-closure"));
        }
        let (engine, _, _) = build_native_input(manifest.clone(), 1).unwrap();
        for (spec, max_switch) in [("kinematic-wave;routing=dynamic", 2u8), ("kinematic-wave;routing=dynamic;route_max=0", 0u8)] {
            let cfg = QimRunConfig::parse(spec).unwrap();
            let make = || {
                let mut routing = QimRouting::from_manifest(&manifest).unwrap();
                let mut q = QimEngine::new(&engine, &cfg, Some(&mut routing)).unwrap();
                q.attach_routing(QimRouter::from_manifest(&manifest).unwrap(), cfg.routing.clone(), Vec::new()).unwrap();
                q
            };
            let mut q = make();
            let mut wall = 0.;
            q.advance(30000., &mut wall).unwrap();
            q.check().unwrap();
            let bytes = q.encode();
            let mut q2 = make();
            q2.decode(&bytes).unwrap();
            assert_eq!(q2.encode(), bytes, "routing state round trip");
            q.advance(50000., &mut wall).unwrap();
            q2.advance(50000., &mut wall).unwrap();
            assert_eq!(q.encode(), q2.encode(), "restart with switched trips diverges");
            let r = q.route.as_ref().unwrap();
            let router = q.router.as_ref().unwrap();
            let ext = q.road_state.extra_routes.clone();
            let (mut dep, mut enr) = (0usize, 0usize);
            for (&id, tr) in &r.trips {
                let v = &q.vtrips[id as usize];
                assert_eq!(v.mode, 0, "only cars switch");
                assert!(tr.enroute <= max_switch, "route_max exceeded");
                let (po, pf) = (q.road.qim_path_ext(&ext, tr.orig_tag), q.road.qim_path_ext(&ext, v.tag));
                assert_eq!(po.first(), pf.first(), "origin link changed");
                assert_eq!(po.last(), pf.last(), "destination link changed");
                for k in 1..pf.len() {
                    assert!(router.succ[pf[k - 1]].contains(&(pf[k] as u32)), "switched route is not a chain of allowed turns");
                }
                assert_eq!(q.road.qim_class_ext(&ext, tr.orig_tag), q.road.qim_class_ext(&ext, v.tag), "class changed");
                dep += tr.departure as usize;
                enr += (tr.enroute > 0) as usize;
            }
            println!("QIM_ROUTE_CONTRACT {spec}: switched {} (departure {dep}, en route {enr}), routes {}", r.trips.len(), r.dyn_routes.len());
            assert!(dep > 0, "the closure must cause departure switches");
            if max_switch == 0 {
                assert_eq!(enr, 0, "route_max=0 allows no en-route switch");
            }
        }
    }
}"""
if s.count(old) != 1:
    sys.exit('engine test anchor')
s = s.replace(old, new)
open(E, 'w', encoding='utf-8').write(s)
print('patched')
