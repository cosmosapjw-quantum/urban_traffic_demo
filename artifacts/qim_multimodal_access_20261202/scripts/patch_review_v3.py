"""Second review (qim-mm-v3): replans from a stop skip runs that already left it; targets from ride
labels and walks independent of the stop's best label; stranded reasons; tests."""
import sys

p, e = sys.argv[1], sys.argv[2]
s = open(p).read()


def sub(a, b, cnt=1):
    global s
    n = s.count(a)
    assert n == cnt, (n, a[:100])
    s = s.replace(a, b)


sub('//! Multimodal person transport of the QIM runtime (research identity `qim-mm-v2`; spec key',
    '//! Multimodal person transport of the QIM runtime (research identity `qim-mm-v3`; spec key')
sub("""//! the stop on the timetable at that time, or is stranded when no itinerary remains. A walk to a
//! stop that ends inside the current step enqueues the person at its exact arrival time at once
//! (v2; v1 waited for the next event pass).""", """//! the stop on the timetable at that time, or is stranded when no itinerary remains. A walk to a
//! stop that ends inside the current step enqueues the person at its exact arrival time at once
//! (v2; v1 waited for the next event pass). A replan at a stop does not board runs that have already
//! left that stop (seen by the person there; v3), and the timetable search ends itineraries at any
//! stop reached by a ride or by a walk after a ride, whatever the stop's earliest label (v3).""")
sub('pub(crate) const MM_ID: &str = "qim-mm-v2";', 'pub(crate) const MM_ID: &str = "qim-mm-v3";')
sub("""const R_NO_SERVICE: u8 = 5;
const REASONS: [&str; 6] = ["none", "no_door", "no_legal_path", "no_stop_within_access", "no_line_connection", "no_service_after_release"];""",
    """const R_NO_SERVICE: u8 = 5;
/// Reasons of stranded persons (status ST_STRANDED): no itinerary left after the last run of the
/// line left the stop; the replan bound was reached (a defect indicator, expected 0).
const R_NO_ITINERARY_LEFT: u8 = 6;
const R_REPLAN_LIMIT: u8 = 7;
const REASONS: [&str; 8] = ["none", "no_door", "no_legal_path", "no_stop_within_access", "no_line_connection", "no_service_after_release",
    "no_itinerary_left", "replan_limit"];""")

# scan: boarding filter at the replanning stop; targets independent of best labels
sub("""    /// Connection scan from `sources` (stop, time at the stop) at or after t0; with `dest` the scan
    /// stops once no connection can improve the arrival at that door. Returns the scan stamp.
    fn scan(&mut self, sources: &[(u32, f64)], dest: Option<u32>, t0: f64, horizon: f64) -> (u32, f64, u32) {""",
    """    /// Connection scan from `sources` (stop, time at the stop) at or after t0; with `dest` the scan
    /// stops once no connection can improve the arrival at that door. `blocked` = (stop, passed):
    /// runs with passed(run, position) cannot be boarded at that stop (a replan at a stop does not
    /// board a bus that already left it). Returns (stamp, target arrival at the door, target stop,
    /// the stop the final transfer walk came from or u32::MAX after a ride, that walk's time).
    fn scan(
        &mut self,
        sources: &[(u32, f64)],
        dest: Option<u32>,
        t0: f64,
        horizon: f64,
        blocked: Option<(u32, &dyn Fn(u32, u16) -> bool)>,
    ) -> (u32, f64, u32, u32, f32) {""")
sub("""        let (mut target, mut tstop) = (f64::INFINITY, u32::MAX);
        let start = self.conns.partition_point(|c| c.dep < t0 - 1e-9);""",
    """        let (mut target, mut tstop, mut tfrom, mut twalk) = (f64::INFINITY, u32::MAX, u32::MAX, 0f32);
        let start = self.conns.partition_point(|c| c.dep < t0 - 1e-9);""")
sub("""                let f = c.from as usize;
                if self.bstamp[f] == st && self.best[f] <= c.dep + 1e-9 {
                    self.tstamp[r] = st;
                    self.trip_in[r] = ci as u32;
                } else {
                    continue;
                }""", """                let f = c.from as usize;
                let gone = blocked.map_or(false, |(bs, passed)| bs == c.from && passed(c.run, c.pos));
                if self.bstamp[f] == st && self.best[f] <= c.dep + 1e-9 && !gone {
                    self.tstamp[r] = st;
                    self.trip_in[r] = ci as u32;
                } else {
                    continue;
                }""")
sub("""                self.rpar[to] = ci as u32;
                if self.bstamp[to] != st || c.arr < self.best[to] - 1e-9 {
                    self.bstamp[to] = st;
                    self.best[to] = c.arr;
                    self.bpar[to] = (1, ci as u32);
                    if self.estamp[to] == st && c.arr + (self.egress_w[to] as f64) < target {
                        target = c.arr + self.egress_w[to] as f64;
                        tstop = c.to;
                    }
                }""", """                self.rpar[to] = ci as u32;
                if self.bstamp[to] != st || c.arr < self.best[to] - 1e-9 {
                    self.bstamp[to] = st;
                    self.best[to] = c.arr;
                    self.bpar[to] = (1, ci as u32);
                }
                // v3: a ride may end the itinerary at any egress stop, also one first reached on
                // foot from the origin (its earliest label is then the access walk).
                if self.estamp[to] == st && c.arr + (self.egress_w[to] as f64) < target {
                    target = c.arr + self.egress_w[to] as f64;
                    (tstop, tfrom, twalk) = (c.to, u32::MAX, 0.);
                }""")
sub("""                    let a = c.arr + w as f64;
                    if self.bstamp[s2u] != st || a < self.best[s2u] - 1e-9 {
                        self.bstamp[s2u] = st;
                        self.best[s2u] = a;
                        self.bpar[s2u] = (2, c.to);
                        if self.estamp[s2u] == st && a + (self.egress_w[s2u] as f64) < target {
                            target = a + self.egress_w[s2u] as f64;
                            tstop = s2;
                        }
                    }""", """                    let a = c.arr + w as f64;
                    if self.bstamp[s2u] != st || a < self.best[s2u] - 1e-9 {
                        self.bstamp[s2u] = st;
                        self.best[s2u] = a;
                        self.bpar[s2u] = (2, c.to);
                    }
                    if self.estamp[s2u] == st && a + (self.egress_w[s2u] as f64) < target {
                        target = a + self.egress_w[s2u] as f64;
                        (tstop, tfrom, twalk) = (s2, c.to, w);
                    }""")
sub("""        (st, target, tstop)
    }

    /// Earliest-arrival timetable itinerary (at least one ride) from `sources` to door `d`.
    fn plan(&mut self, sources: &[(u32, f64)], d: u32, t0: f64) -> Option<Plan> {
        let (_, target, tstop) = self.scan(sources, Some(d), t0, f64::INFINITY);
        if tstop == u32::MAX {
            return None;
        }
        let st = self.stamp;
        let mut s = tstop as usize;
        let mut walk_last = self.egress_w[s];
        match self.bpar[s] {
            (2, from) => {
                walk_last += (self.best[s] - self.rbest[from as usize]) as f32;
                s = from as usize;
            }
            (1, _) => {}
            _ => return None,
        }""", """        (st, target, tstop, tfrom, twalk)
    }

    /// Earliest-arrival timetable itinerary (at least one ride) from `sources` to door `d`; see
    /// `scan` for `blocked`.
    fn plan(&mut self, sources: &[(u32, f64)], d: u32, t0: f64, blocked: Option<(u32, &dyn Fn(u32, u16) -> bool)>) -> Option<Plan> {
        let (st, target, tstop, tfrom, twalk) = self.scan(sources, Some(d), t0, f64::INFINITY, blocked);
        if tstop == u32::MAX {
            return None;
        }
        let walk_last = self.egress_w[tstop as usize] + twalk;
        let mut s = if tfrom == u32::MAX { tstop as usize } else { tfrom as usize };""")
sub("""        let (st, _, _) = self.scan(&src, None, t0, horizon);""", """        let (st, _, _, _, _) = self.scan(&src, None, t0, horizon, None);""")
# callers
sub("""                    match net.plan(&src, d, t_door) {""", """                    match net.plan(&src, d, t_door, None) {""")
sub("""                                if net.plan(&src0, d, 0.).is_some() { R_NO_SERVICE } else { R_NO_LINE }""",
    """                                if net.plan(&src0, d, 0., None).is_some() { R_NO_SERVICE } else { R_NO_LINE }""")
sub("""                    let d = tr.dest;
                    tr.replans += 1;
                    mm.counters[3] += 1;
                    match mm.net.plan(&src, d, te) {
                        Some(plan) if guard < 8 => {""", """                    let d = tr.dest;
                    tr.replans += 1;
                    mm.counters[3] += 1;
                    // v3: runs that already left this stop cannot be boarded here
                    let runs = &mm.runs;
                    let passed = |r: u32, k: u16| runs[r as usize].done || runs[r as usize].next > k;
                    match mm.net.plan(&src, d, te, Some((s, &passed))) {
                        Some(plan) if guard < 8 => {""")
sub("""                        _ => {
                            tr.status = ST_STRANDED;
                            tr.stop_t = te;
                            mm.counters[4] += 1;
                            None
                        }""", """                        other => {
                            tr.status = ST_STRANDED;
                            tr.reason = if other.is_some() { R_REPLAN_LIMIT } else { R_NO_ITINERARY_LEFT };
                            tr.stop_t = te;
                            mm.counters[4] += 1;
                            None
                        }""")
# report: stranded by reason; waits incl. persons between rides
sub("""                        .filter(|x| matches!(x.status, ST_DONE | ST_STRANDED | ST_WAITING | ST_ONBOARD))""",
    """                        .filter(|x| matches!(x.status, ST_DONE | ST_STRANDED | ST_WAITING | ST_ONBOARD | ST_MOVING))""")
sub("""                row["persons_replanned"] = serde_json::json!(trips.iter().filter(|x| x.replans > 0).count());""",
    """                row["persons_replanned"] = serde_json::json!(trips.iter().filter(|x| x.replans > 0).count());
                row["stranded_by_reason"] = serde_json::json!({
                    "no_itinerary_left": trips.iter().filter(|x| x.status == ST_STRANDED && x.reason == R_NO_ITINERARY_LEFT).count(),
                    "replan_limit": trips.iter().filter(|x| x.status == ST_STRANDED && x.reason == R_REPLAN_LIMIT).count()});""")
# tests: plan calls, new tests
sub("""        let p = n.plan(&src, 1, 0.).expect("itinerary");""", """        let p = n.plan(&src, 1, 0., None).expect("itinerary");""")
sub("""        assert!(n.plan(&late, 1, 300.).is_none());""", """        assert!(n.plan(&late, 1, 300., None).is_none());""")
sub("""        let q = n.plan(&early, 1, -20.).expect("itinerary");""", """        let q = n.plan(&early, 1, -20., None).expect("itinerary");""")
sub("""            let p = n.plan(&[(0, 100.), (3, 50.)], 1, 50.).unwrap_or_else(|| panic!("itinerary lost (line B present: {with_b})"));""",
    """            let p = n.plan(&[(0, 100.), (3, 50.)], 1, 50., None).unwrap_or_else(|| panic!("itinerary lost (line B present: {with_b})"));""")
sub("""            assert!((p.arrival - 650.).abs() < 1e-9);
        }
    }
""", """            assert!((p.arrival - 650.).abs() < 1e-9);
        }
    }

    /// Two stops S = 0 and T = 1, one-stop lines S -> T: `lines` = (ride time, departures); the
    /// destination door (index 1) is `egress` s from T; door 0 is at S.
    fn two_stop_net(lines: &[(f64, Vec<f64>)], egress: f32) -> MmNet {
        let ns = 2usize;
        let (mut ls, mut run_line, mut run_dep) = (Vec::new(), Vec::new(), Vec::new());
        for (i, (ride, deps)) in lines.iter().enumerate() {
            let runs: Vec<u32> = (0..deps.len()).map(|k| (run_line.len() + k) as u32).collect();
            for &t in deps {
                run_line.push(i as u32);
                run_dep.push(t);
            }
            ls.push(MmLine {
                id: format!("L{i}"), stops: vec![0, 1], tags: vec![0], leg_m: vec![100.], dep: vec![0., *ride], sched: vec![0., *ride],
                capacity: 2, dwell: 0., board: 0., alight: 0., runs,
            });
        }
        let mut conns: Vec<Conn> = run_line
            .iter()
            .zip(&run_dep)
            .enumerate()
            .map(|(r, (&l, &t0))| Conn { dep: t0, arr: t0 + ls[l as usize].sched[1], from: 0, to: 1, run: r as u32, pos: 0 })
            .collect();
        conns.sort_by(|a, b| a.dep.total_cmp(&b.dep).then(a.run.cmp(&b.run)));
        let nr = run_line.len();
        MmNet {
            identity: "test".into(), service: "test".into(), xy: vec![[0., 0.]; ns], door_node: vec![0, 1], door_block: vec!["o".into(), "d".into()],
            block_door: HashMap::new(), walk_door: vec![vec![0.; ns]; 2], bike_from: vec![vec![0.; ns]; 2], bike_to: vec![vec![0.; ns]; 2], lines: ls, run_line, run_dep,
            stop_nodes: vec![0, 1], stop_walk: vec![vec![(0, 0.)], vec![(1, 0.)]], door_stops: vec![vec![(0, 0.)], vec![(1, egress)]], conns, walk_max_crow: 1500.,
            access_max: 900., transfer_max: 300., best: vec![0.; ns], bpar: vec![(0, 0); ns], bstamp: vec![0; ns], rbest: vec![0.; ns], rpar: vec![0; ns],
            rstamp: vec![0; ns], egress_w: vec![0.; ns], estamp: vec![0; ns], trip_in: vec![0; nr], tstamp: vec![0; nr], stamp: 0, node_out: vec![Vec::new(); ns],
            node_in: vec![Vec::new(); ns],
        }
    }

    /// Second review (multimodal round): line L0 leaves S at 100 (ride 100 s), line L1 at 150 (ride
    /// 200 s); the door is 50 s from T. A person replanning at S at 100 after L0's run has left must
    /// take L1 (arrival 400), not the departed run (arrival 250).
    #[test]
    fn replan_at_a_stop_skips_runs_that_already_left_it() {
        let mut n = two_stop_net(&[(100., vec![100.]), (200., vec![150.])], 50.);
        let free = n.plan(&[(0, 100.)], 1, 100., None).expect("itinerary");
        assert_eq!((free.rides[0].0, free.arrival), (0, 250.));
        let passed = |r: u32, _k: u16| r == 0;
        let p = n.plan(&[(0, 100.)], 1, 100., Some((0, &passed))).expect("the later line remains");
        assert_eq!((p.rides[0].0, p.arrival), (1, 400.));
        let both = |_r: u32, _k: u16| true;
        assert!(n.plan(&[(0, 100.)], 1, 100., Some((0, &both))).is_none(), "every run has left");
    }

    /// Second review: a ride ending at a stop first reached on foot from the origin (its earliest
    /// label is the access walk) still ends an itinerary there: sources S at 50 and T at 100, line
    /// S -> T at 60 (ride 100 s), the door 60 s from T: arrival 220 after one ride.
    #[test]
    fn egress_at_a_stop_with_an_access_label() {
        let mut n = two_stop_net(&[(100., vec![60.])], 60.);
        let p = n.plan(&[(0, 50.), (1, 100.)], 1, 0., None).expect("itinerary");
        assert_eq!(p.rides, vec![(0, 0, 1, 50.)]);
        assert_eq!(p.walk_last, 60.);
        assert!((p.arrival - 220.).abs() < 1e-9);
    }
""")
open(p, "w").write(s)

s = open(e).read()
sub("""        assert_eq!(full["product"]["person_legs"]["multimodal_requested"].as_u64(), Some(q.persons_requested[3]));""",
    """        let mmr = q.mm.as_ref().unwrap().requested;
        assert_eq!(full["product"]["person_legs"]["multimodal_requested"].as_u64(), Some(mmr[0] + mmr[1] + mmr[2]));
        assert_eq!(full["product"]["person_legs"]["unsupported_requested"].as_u64(), Some(mmr[3]));
        assert_eq!(tr["stranded_by_reason"]["replan_limit"].as_u64(), Some(0), "a replan loop reached its bound");""")
open(e, "w").write(s)
print("ok")
