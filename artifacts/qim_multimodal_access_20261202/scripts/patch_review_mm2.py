"""Review repairs (qim-mm-v2), part 2: imports, ledger totals for the engine report, CSA test."""
import sys

p, e = sys.argv[1], sys.argv[2]
s = open(p).read()


def sub(a, b, cnt=1):
    global s
    n = s.count(a)
    assert n == cnt, (n, a[:90])
    s = s.replace(a, b)


sub("""use std::collections::VecDeque;
""", """use std::collections::{HashSet, VecDeque};
""")
# test constructor: ride labels
sub("""            conns, walk_max_crow: 1500., access_max: 900., transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns], egress_w: vec![0.; ns],
            estamp: vec![0; ns], trip_in: vec![0; 4], tstamp: vec![0; 4], stamp: 0, node_out: vec![Vec::new(); nn], node_in: vec![Vec::new(); nn],
        }
    }
""", """            conns, walk_max_crow: 1500., access_max: 900., transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns],
            rbest: vec![0.; ns], rpar: vec![0; ns], rstamp: vec![0; ns], egress_w: vec![0.; ns],
            estamp: vec![0; ns], trip_in: vec![0; 4], tstamp: vec![0; 4], stamp: 0, node_out: vec![Vec::new(); nn], node_in: vec![Vec::new(); nn],
        }
    }

    /// Review finding (multimodal round): stops O1 = 0, F = 1, S2 = 2, O2 = 3, X = 4; line A
    /// O1 -> F (dep 100, arr 500), optional line B O2 -> X (dep 50, arr 200); walks F -> S2 100 s
    /// and X -> F 100 s; the destination door is 50 s from S2. With B, F is first reached on foot
    /// from X (300 s); the itinerary A + walk F -> S2 must still be found and extracted.
    fn walk_after_walk_net(with_b: bool) -> MmNet {
        let ns = 5usize;
        let mk = |id: &str, stops: Vec<u32>, sched: Vec<f64>, runs: Vec<u32>| MmLine {
            id: id.into(), stops, tags: vec![0], leg_m: vec![100.], dep: vec![0., sched[1]], sched, capacity: 2, dwell: 0., board: 0., alight: 0., runs,
        };
        let mut lines = vec![mk("A", vec![0, 1], vec![0., 400.], vec![0])];
        let (mut run_line, mut run_dep) = (vec![0u32], vec![100.]);
        if with_b {
            lines.push(mk("B", vec![3, 4], vec![0., 150.], vec![1]));
            run_line.push(1);
            run_dep.push(50.);
        }
        let mut conns = Vec::new();
        for (r, (&l, &t0)) in run_line.iter().zip(&run_dep).enumerate() {
            let line = &lines[l as usize];
            conns.push(Conn { dep: t0, arr: t0 + line.sched[1], from: line.stops[0], to: line.stops[1], run: r as u32, pos: 0 });
        }
        conns.sort_by(|a, b| a.dep.total_cmp(&b.dep).then(a.run.cmp(&b.run)));
        let mut stop_walk: Vec<Vec<(u32, f32)>> = (0..ns as u32).map(|i| vec![(i, 0f32)]).collect();
        stop_walk[1].push((2, 100.));
        stop_walk[4].push((1, 100.));
        let nr = run_line.len();
        MmNet {
            identity: "test".into(), service: "test".into(), xy: vec![[0., 0.]; ns], door_node: vec![0, 2], door_block: vec!["o".into(), "d".into()],
            block_door: HashMap::new(), walk_door: vec![vec![0.; ns]; 2], bike_from: vec![vec![0.; ns]; 2], bike_to: vec![vec![0.; ns]; 2], lines, run_line, run_dep,
            stop_nodes: (0..ns as u32).collect(), stop_walk, door_stops: vec![vec![(0, 0.), (3, 0.)], vec![(2, 50.)]], conns, walk_max_crow: 1500., access_max: 900.,
            transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns], rbest: vec![0.; ns], rpar: vec![0; ns], rstamp: vec![0; ns],
            egress_w: vec![0.; ns], estamp: vec![0; ns], trip_in: vec![0; nr], tstamp: vec![0; nr], stamp: 0, node_out: vec![Vec::new(); ns], node_in: vec![Vec::new(); ns],
        }
    }

    #[test]
    fn itinerary_with_a_walk_after_a_ride_survives_a_better_walk_label() {
        for with_b in [false, true] {
            let mut n = walk_after_walk_net(with_b);
            let p = n.plan(&[(0, 100.), (3, 50.)], 1, 50.).unwrap_or_else(|| panic!("itinerary lost (line B present: {with_b})"));
            assert_eq!(p.rides, vec![(0, 0, 1, 50.)], "line B present: {with_b}");
            assert_eq!(p.walk_last, 150.);
            assert!((p.arrival - 650.).abs() < 1e-9);
        }
    }
""")

# ledger totals for the engine's top-level report
sub("""impl<'a> QimEngine<'a> {
    /// Persons by state at the current time (restart census)""", """impl<'a> QimEngine<'a> {
    /// Totals of the multimodal person ledger for the engine's top-level report: [requested
    /// (walk, bike, transit), released, completed, unreachable (decided and implied returns),
    /// model-unsupported requested, runs started, runs completed, boardings, alightings].
    pub(crate) fn mm_ledger_totals(&self) -> Option<[u64; 9]> {
        let mm = self.mm.as_ref()?;
        let req = mm.requested[0] + mm.requested[1] + mm.requested[2];
        let rel = mm.trips.iter().filter(|x| x.mode != MODE_UNSUPPORTED && x.status != ST_PENDING).count() as u64;
        let done = mm.trips.iter().filter(|x| x.status == ST_DONE).count() as u64;
        let decided = mm.trips.iter().filter(|x| x.status == ST_UNREACHABLE).count() as u64;
        let implied: u64 = mm
            .trips
            .iter()
            .filter(|x| x.status == ST_UNREACHABLE && self.legs[x.leg as usize].2.is_none())
            .map(|x| self.children[x.leg as usize].iter().filter(|&&c| mm.leg_mm[c as usize].0 < MODE_UNSUPPORTED).count() as u64)
            .sum();
        let runs_done = mm.runs.iter().filter(|r| r.done).count() as u64;
        Some([req, rel, done, decided + implied, mm.requested[3], mm.counters[8], runs_done, mm.counters[0], mm.counters[1]])
    }

    /// Persons by state at the current time (restart census)""")
open(p, "w").write(s)

s = open(e).read()
sub("""        let supported = [self.persons_requested[0], self.persons_requested[1], self.persons_requested[2]];
        serde_json::json!({""", """        let supported = [self.persons_requested[0], self.persons_requested[1], self.persons_requested[2]];
        // With the multimodal layer, mode 3 of the person ledger is carried by it: its released,
        // completed and unreachable persons are reported here (the stored counters are unchanged);
        // bus vehicle runs are runs, their stop-to-stop road legs are reported separately.
        let mmt = self.mm_ledger_totals();
        let (mut p_released, mut p_completed, mut p_unreachable) = (self.persons_released, self.persons_completed, [0u64; 4]);
        if let Some(m) = mmt {
            p_released[3] = m[1];
            p_completed[3] = m[2];
            p_unreachable[3] = m[3];
        }
        let person_legs = match mmt {
            Some(m) => serde_json::json!({"modes": ["car", "internal_no_road", "bus", "multimodal_layer"],
                "requested_supported": supported, "completed": p_completed,
                "multimodal_requested": m[0], "multimodal_released": m[1], "multimodal_completed": m[2], "multimodal_unreachable": m[3],
                "unsupported_requested": m[4], "unsupported_return_legs_seen": self.persons_unsupported[0]}),
            None => serde_json::json!({"modes": ["car", "internal_no_road", "bus", "unsupported"],
                "requested_supported": supported, "completed": self.persons_completed,
                "unsupported_requested": self.persons_requested[3],
                "unsupported_return_legs_seen": self.persons_unsupported[0]}),
        };
        let bus = match mmt {
            Some(m) => serde_json::json!({"vehicle_runs_offered": m[5], "vehicle_runs_completed": m[6],
                "bus_road_legs_offered": self.vehicles_offered[2], "bus_road_legs_completed": self.vehicles_completed[2],
                "passengers_boarded": m[7], "passengers_alighted": m[8], "passenger_groups": 0}),
            None => serde_json::json!({"vehicle_runs_offered": self.vehicles_offered[2], "vehicle_runs_completed": self.vehicles_completed[2],
                "passengers_boarded": bus_boarded, "passengers_alighted": bus_alighted, "passenger_groups": self.bus_groups.len()}),
        };
        serde_json::json!({""")
sub("""                "requested": self.persons_requested,
                "released": self.persons_released,
                "completed": self.persons_completed,
                "unsupported": self.persons_unsupported,
            },""", """                "requested": self.persons_requested,
                "released": p_released,
                "completed": p_completed,
                "unsupported": self.persons_unsupported,
                "unreachable": p_unreachable,
            },""")
sub("""                "vehicle_trips": {"classes": ["car", "freight_leg", "bus_run"], "offered": self.vehicles_offered, "completed": self.vehicles_completed},
                "person_legs": {"modes": ["car", "internal_no_road", "bus", "unsupported"],
                    "requested_supported": supported, "completed": self.persons_completed,
                    "unsupported_requested": self.persons_requested[3],
                    "unsupported_return_legs_seen": self.persons_unsupported[0]},
                "bus": {"vehicle_runs_offered": self.vehicles_offered[2], "vehicle_runs_completed": self.vehicles_completed[2],
                    "passengers_boarded": bus_boarded, "passengers_alighted": bus_alighted, "passenger_groups": self.bus_groups.len()},""",
    """                "vehicle_trips": {"classes": ["car", "freight_leg", if mmt.is_some() { "bus_road_leg" } else { "bus_run" }],
                    "offered": self.vehicles_offered, "completed": self.vehicles_completed},
                "person_legs": person_legs,
                "bus": bus,""")
open(e, "w").write(s)
print("ok")
