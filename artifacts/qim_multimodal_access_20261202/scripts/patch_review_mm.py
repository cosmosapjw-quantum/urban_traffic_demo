"""Review repairs of the multimodal layer (qim-mm-v2): v1_qim_mm.rs."""
import sys

p = sys.argv[1]
s = open(p).read()


def sub(a, b, cnt=1):
    global s
    n = s.count(a)
    assert n == cnt, (n, a[:90])
    s = s.replace(a, b)


# identity and documentation
sub('//! Multimodal person transport of the QIM runtime (research identity `qim-mm-v1`; spec key',
    '//! Multimodal person transport of the QIM runtime (research identity `qim-mm-v2`; spec key')
sub("""//! future bus position, load or delay enters the plan. The person then follows the plan by line: at
//! a stop it queues (FIFO) for its line and boards the first bus of that line that arrives with
//! room. A late or full bus delays it and never reroutes it, unless no remaining run of the line
//! will reach the stop; then it replans from the stop on the timetable at the current time, or is
//! stranded when no itinerary remains.""",
    """//! future bus position, load or delay enters the plan. The person then follows the plan by line: at
//! a stop it queues for its line in order of arrival at the stop and boards the first bus of that
//! line that arrives with room. A late or full bus delays it and never reroutes it, unless no
//! remaining run of the line will reach the stop: when it reaches such a stop, or when the last
//! run of the line leaves a stop where it still waits (denied or arrived too late), it replans from
//! the stop on the timetable at that time, or is stranded when no itinerary remains. A walk to a
//! stop that ends inside the current step enqueues the person at its exact arrival time at once
//! (v2; v1 waited for the next event pass).""")
sub('pub(crate) const MM_ID: &str = "qim-mm-v1";', 'pub(crate) const MM_ID: &str = "qim-mm-v2";')

# CSA: separate ride-arrival labels (a walk is relaxed only from a ride arrival or a source)
sub("""    // connection-scan scratch (stamped)
    best: Vec<f64>,
    bpar: Vec<(u8, u32)>,
    bstamp: Vec<u32>,""", """    // connection-scan scratch (stamped). `best`/`bpar`: earliest arrival at a stop by any means
    // (0 source, 1 ride, 2 walk from the ride arrival at a stop); `rbest`/`rpar`: earliest arrival
    // by a ride (alighting), the label every walk and every extraction step refers to.
    best: Vec<f64>,
    bpar: Vec<(u8, u32)>,
    bstamp: Vec<u32>,
    rbest: Vec<f64>,
    rpar: Vec<u32>,
    rstamp: Vec<u32>,""")
sub("""            bstamp: vec![0; ns],
            egress_w: vec![0.; ns],""", """            bstamp: vec![0; ns],
            rbest: vec![0.; ns],
            rpar: vec![0; ns],
            rstamp: vec![0; ns],
            egress_w: vec![0.; ns],""")
sub("""            self.bstamp.iter_mut().for_each(|x| *x = 0);
            self.estamp.iter_mut().for_each(|x| *x = 0);""", """            self.bstamp.iter_mut().for_each(|x| *x = 0);
            self.rstamp.iter_mut().for_each(|x| *x = 0);
            self.estamp.iter_mut().for_each(|x| *x = 0);""")
sub("""            let to = c.to as usize;
            if self.bstamp[to] != st || c.arr < self.best[to] - 1e-9 {
                self.bstamp[to] = st;
                self.best[to] = c.arr;
                self.bpar[to] = (1, ci as u32);
                if self.estamp[to] == st && c.arr + (self.egress_w[to] as f64) < target {
                    target = c.arr + self.egress_w[to] as f64;
                    tstop = c.to;
                }
                for k in 0..self.stop_walk[to].len() {""", """            let to = c.to as usize;
            if self.rstamp[to] != st || c.arr < self.rbest[to] - 1e-9 {
                self.rstamp[to] = st;
                self.rbest[to] = c.arr;
                self.rpar[to] = ci as u32;
                if self.bstamp[to] != st || c.arr < self.best[to] - 1e-9 {
                    self.bstamp[to] = st;
                    self.best[to] = c.arr;
                    self.bpar[to] = (1, ci as u32);
                    if self.estamp[to] == st && c.arr + (self.egress_w[to] as f64) < target {
                        target = c.arr + self.egress_w[to] as f64;
                        tstop = c.to;
                    }
                }
                for k in 0..self.stop_walk[to].len() {""")
sub("""        let mut s = tstop as usize;
        let mut walk_last = self.egress_w[s];
        if let (2, from) = self.bpar[s] {
            walk_last += (self.best[s] - self.best[from as usize]) as f32;
            s = from as usize;
        }
        let mut rides = Vec::new();
        for _ in 0..32 {
            let (kind, ci) = self.bpar[s];
            if kind != 1 {
                return None;
            }
            let c = self.conns[ci as usize];
            let cb = self.conns[self.trip_in[c.run as usize] as usize];
            let b = cb.from as usize;
            let (wb, next) = match self.bpar[b] {
                (0, _) => ((self.best[b] - t0) as f32, None),
                (1, _) => (0f32, Some(b)),
                (2, from) => ((self.best[b] - self.best[from as usize]) as f32, Some(from as usize)),
                _ => return None,
            };""", """        let st = self.stamp;
        let mut s = tstop as usize;
        let mut walk_last = self.egress_w[s];
        match self.bpar[s] {
            (2, from) => {
                walk_last += (self.best[s] - self.rbest[from as usize]) as f32;
                s = from as usize;
            }
            (1, _) => {}
            _ => return None,
        }
        let mut rides = Vec::new();
        for _ in 0..32 {
            // the ride that reached s (its ride label, never a walk label)
            if self.rstamp[s] != st {
                return None;
            }
            let c = self.conns[self.rpar[s] as usize];
            let cb = self.conns[self.trip_in[c.run as usize] as usize];
            let b = cb.from as usize;
            let (wb, next) = match self.bpar[b] {
                (0, _) => ((self.best[b] - t0) as f32, None),
                (1, _) => (0f32, Some(b)),
                (2, from) => ((self.best[b] - self.rbest[from as usize]) as f32, Some(from as usize)),
                _ => return None,
            };""")
sub("""        ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt()""",
    """        let (dx, dy) = (p[0] - q[0], p[1] - q[1]);
        (dx * dx + dy * dy).sqrt()""")

# build: legal turns along legs and at stops; schedule increments not shorter than the dwell
sub("""        link_ids: &[String],
        arcs: &[(String, String, String)],
    ) -> CoreResult<Self> {""", """        link_ids: &[String],
        arcs: &[(String, String, String)],
        turns: &HashSet<(usize, usize)>,
    ) -> CoreResult<Self> {""")
sub("""                tags.push(tag);
                leg_m.push(leg.iter().map(|&c| road.qim_cell_length(c)).sum());
            }
            let dep: Vec<f64> = (0..n).map(|k| l.sched_s[k] + if k > 0 && k + 1 < n { l.dwell_base_s } else { 0. }).collect();""",
    """                tags.push(tag);
                leg_m.push(leg.iter().map(|&c| road.qim_cell_length(c)).sum());
                if leg.windows(2).any(|w| !turns.contains(&(w[0], w[1]))) {
                    return Err(bad(format!("multimodal input: leg {k} of line {} uses a turn the manifest does not allow", l.id)));
                }
                if k > 0 && !turns.contains(&(*l.legs[k - 1].last().unwrap(), leg[0])) {
                    return Err(bad(format!("multimodal input: line {} turns illegally at stop {k}", l.id)));
                }
            }
            let dep: Vec<f64> = (0..n).map(|k| l.sched_s[k] + if k > 0 && k + 1 < n { l.dwell_base_s } else { 0. }).collect();
            if (0..n - 1).any(|k| l.sched_s[k + 1] < dep[k] - 1e-9) {
                return Err(bad(format!("multimodal input: line {} arrives at a stop before it leaves the previous one", l.id)));
            }""")

# attach: admission rule, legal turns
sub("""        let (uns_out, uns) = self.mm_seed.take().ok_or_else(|| bad("multimodal census missing (spec mm= not set)"))?;""",
    """        if !(self.road_state.source_event && self.road_state.admission == QimAdmission::WholeFootprint) {
            return Err(bad("the multimodal layer needs event-time sources and whole-footprint admission (qim-road-v4)"));
        }
        let (uns_out, uns) = self.mm_seed.take().ok_or_else(|| bad("multimodal census missing (spec mm= not set)"))?;""")
sub("""        let mut ext = (*self.road_state.extra_routes).clone();
        let net = MmNet::build(input, self.road, &mut ext, bus_class, &link_ids, &arcs)?;""",
    """        let turn_ids: Vec<(String, String)> = serde_json::from_value(get("allowed_turns")?).map_err(je)?;
        let lix: HashMap<&str, usize> = link_ids.iter().enumerate().map(|(i, x)| (x.as_str(), i)).collect();
        let turns: HashSet<(usize, usize)> = turn_ids.iter().filter_map(|(a, b)| Some((*lix.get(a.as_str())?, *lix.get(b.as_str())?))).collect();
        let mut ext = (*self.road_state.extra_routes).clone();
        let net = MmNet::build(input, self.road, &mut ext, bus_class, &link_ids, &arcs, &turns)?;""")

# events: horizon for immediate enqueueing
sub("""            Ev::MmRelease => self.mm_release(id, te),
            Ev::MmAtStop => {
                self.mm_at_stop(id, te);
                Ok(())
            }""", """            Ev::MmRelease => self.mm_release(id, te, t + self.dt - 1e-10),
            Ev::MmAtStop => {
                self.mm_at_stop(id, te, t + self.dt - 1e-10);
                Ok(())
            }""")
sub("""    fn mm_release(&mut self, p: u32, te: f64) -> CoreResult<()> {""",
    """    fn mm_release(&mut self, p: u32, te: f64, horizon: f64) -> CoreResult<()> {""")
sub("""        if let Some(Next::Event(x, ev)) = next {
            self.schedule(x, ev, p);
        }
        Ok(())
    }

    /// Person p reaches the boarding stop of its current ride at te: queue for the line, or replan
    /// from this stop when no remaining run of the line will reach it.
    fn mm_at_stop(&mut self, p: u32, te: f64) {
        let mut te = te;""", """        match next {
            Some(Next::Event(x, Ev::MmAtStop)) if x <= horizon => self.mm_at_stop(p, x, horizon),
            Some(Next::Event(x, ev)) => self.schedule(x, ev, p),
            _ => {}
        }
        Ok(())
    }

    /// Person p reaches the boarding stop of its current ride at te: queue for the line in order of
    /// arrival, or replan from this stop when no remaining run of the line will reach it. Arrivals
    /// inside the current step (te <= horizon) are handled at once at their exact time.
    fn mm_at_stop(&mut self, p: u32, te: f64, horizon: f64) {
        let mut te = te;""")
sub("""                if served {
                    tr.status = ST_WAITING;
                    tr.stop_t = te;
                    mm.queues.entry((line, pos)).or_default().push_back(p);
                    None
                } else {""", """                if served {
                    tr.status = ST_WAITING;
                    tr.stop_t = te;
                    let trips = &mm.trips;
                    let q = mm.queues.entry((line, pos)).or_default();
                    let at = q.partition_point(|&y| {
                        let ty = trips[y as usize].stop_t;
                        ty < te || (ty == te && y < p)
                    });
                    q.insert(at, p);
                    None
                } else {""")
sub("""                        Some(plan) if guard < 8 => {
                            tr.plan = plan.rides;
                            tr.walk_last = plan.walk_last;
                            tr.k = 0;
                            tr.status = ST_MOVING;
                            Some(te + tr.plan[0].3 as f64)
                        }""", """                        Some(plan) if guard < 8 => {
                            tr.plan = plan.rides;
                            tr.walk_last = plan.walk_last;
                            tr.sched_arr = plan.arrival;
                            tr.k = 0;
                            tr.status = ST_MOVING;
                            Some(te + tr.plan[0].3 as f64)
                        }""")
sub("""            match next {
                None => return,
                Some(x) if x <= te + 1e-9 => te = x,
                Some(x) => {
                    self.schedule(x, Ev::MmAtStop, p);
                    return;
                }
            }""", """            match next {
                None => return,
                Some(x) if x <= horizon => te = x,
                Some(x) => {
                    self.schedule(x, Ev::MmAtStop, p);
                    return;
                }
            }""")

# bus stop: immediate enqueue within the step; drain the queue when the last run left the stop
sub("""                    let arr = te + tr.plan[tr.k as usize].3 as f64;
                    actions.push((x, if arr <= t { Next::Enqueue(arr) } else { Next::Event(arr, Ev::MmAtStop) }));""",
    """                    let arr = te + tr.plan[tr.k as usize].3 as f64;
                    actions.push((x, if arr <= horizon { Next::Enqueue(arr) } else { Next::Event(arr, Ev::MmAtStop) }));""")
sub("""            let a = (boarded.len() + alighted.len()) as f64;
            let dwell = if a > 0. { dwell0 + bs * boarded.len() as f64 + als * alighted.len() as f64 } else { 0. };
            if last {
                rs.done = true;
                rs.end = te;
                None
            } else {
                rs.pass_m += rs.onboard.len() as f64 * mm.net.lines[li as usize].leg_m[pos as usize];
                Some(te + dwell)
            }
        };
        for (x, a) in actions {
            match a {
                Next::Enqueue(arr) => self.mm_at_stop(x, arr),
                Next::Event(at, ev) => self.schedule(at, ev, x),
            }
        }""", """            let a = (boarded.len() + alighted.len()) as f64;
            let dwell = if a > 0. { dwell0 + bs * boarded.len() as f64 + als * alighted.len() as f64 } else { 0. };
            let dep = if last {
                rs.done = true;
                rs.end = te;
                None
            } else {
                rs.pass_m += rs.onboard.len() as f64 * mm.net.lines[li as usize].leg_m[pos as usize];
                Some(te + dwell)
            };
            // v2: when no remaining run of the line will reach this stop, the persons still queued
            // here (denied, or arriving later inside this step) replan or are stranded now.
            if !last {
                let more = mm.net.lines[li as usize].runs.iter().any(|&r2| {
                    let rs2 = &mm.runs[r2 as usize];
                    !rs2.done && rs2.next <= pos
                });
                if !more {
                    if let Some(q) = mm.queues.remove(&(li, pos)) {
                        for x in q {
                            let tr = &mut mm.trips[x as usize];
                            let at = tr.stop_t.max(te);
                            tr.wait += (te - tr.stop_t).max(0.);
                            actions.push((x, Next::Enqueue(at)));
                        }
                    }
                }
            }
            dep
        };
        for (x, a) in actions {
            match a {
                Next::Enqueue(arr) => self.mm_at_stop(x, arr, horizon),
                Next::Event(at, ev) => self.schedule(at, ev, x),
            }
        }""")

# report: waits including persons not completed; check: queue order and service
sub("""                row["wait_s"] = quantiles(trips.iter().filter(|x| x.status == ST_DONE).map(|x| x.wait).collect());""",
    """                row["wait_s"] = quantiles(trips.iter().filter(|x| x.status == ST_DONE).map(|x| x.wait).collect());
                // waits of every released transit person: completed, stranded (until stranding) and
                // still waiting (censored at the report time)
                row["wait_incl_unfinished_s"] = quantiles(
                    trips
                        .iter()
                        .filter(|x| matches!(x.status, ST_DONE | ST_STRANDED | ST_WAITING | ST_ONBOARD))
                        .map(|x| x.wait + if x.status == ST_WAITING { (now - x.stop_t).max(0.) } else { 0. })
                        .collect(),
                );""")
sub("""        let mut place = vec![0u8; mm.trips.len()];
        for q in mm.queues.values() {
            for &p in q {""", """        let mut place = vec![0u8; mm.trips.len()];
        for (&(li, pos), q) in mm.queues.iter() {
            if !q.is_empty() && !mm.net.lines[li as usize].runs.iter().any(|&r| !mm.runs[r as usize].done && mm.runs[r as usize].next <= pos) {
                return Err(bad("QIM multimodal: persons queued where no run will come"));
            }
            if q.iter().zip(q.iter().skip(1)).any(|(&a, &b)| {
                let (ta, tb) = (mm.trips[a as usize].stop_t, mm.trips[b as usize].stop_t);
                ta > tb || (ta == tb && a > b)
            }) {
                return Err(bad("QIM multimodal: queue not in order of arrival"));
            }
            for &p in q {""")
open(p, "w").write(s)
print("ok")
