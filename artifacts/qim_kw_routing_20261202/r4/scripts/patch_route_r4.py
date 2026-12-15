#!/usr/bin/env python3
"""R4: repairs from the independent review of the route-choice implementation (f3455510).

1. Blocked approaches looked free: link delay now also covers the head's current wait at the stop
   line and an announced closure of the head's next cell; the queue term uses the discharge rate
   of the head's movement (min of the approach's sending rate and the next cell's receiving rate);
   the observed-delay mean is kept, not decayed, while vehicles wait at the stop line and none left.
2. route_max is enforced for every trip (a trip without a switch record counts 0 switches).
3. OD snapshot progress is not part of the state (exports no longer change state digests).
4. Closures: a path waits at a link's entry and at its exit while the link is closed (the road
   zeroes both rates); during a closure the queue term uses the nominal factor, so no later
   window is read before it is in force.
5. Switches are rejected when a cell of the new path stores less than the vehicle's footprint
   (assumption A5 of the G0 proposition, checked at offers); the refresh loop advances in one step;
   route_decode validates classes; state section QIMROUT2.
"""
import sys

P = '/home/cosmosapjw/metroflow_qim_routing_20261202/crates/metroflow-rust/src/v1_qim_route.rs'
s = open(P, encoding='utf-8').read()
R = []
R.append(("""//! (weight 1/2 per refresh) of the delays observed by vehicles that left l since the previous
//! refresh (exit time - entry time - the vehicle class's free traversal time on l, i.e. length over
//! the class speed capped by the link speed; zero in free flow), r_l the vehicles waiting at l's stop line
//! now and mu_l the discharge rate of l's approach under the capacity window in force, the replica
//! scale and the signal's green share. Costs are refreshed every `update_s` seconds from the
//! current and past road state only; no future simulation state is read. Capacity windows are
//! announced schedule information: a path that reaches a link while a closure (factor 0) is in
//! force waits until the closure ends. With costs frozen between refreshes and closure waits,
//! the arrival time t + c(t) is nondecreasing in t (FIFO), so label setting by arrival time
//! (Dijkstra) gives the time-dependent shortest path exactly.""",
"""//! (weight 1/2 per refresh) of the delays observed by vehicles that left l since the previous
//! refresh (exit time - entry time - the vehicle class's free traversal time on l, i.e. length over
//! the class speed capped by the link speed; zero in free flow; kept while vehicles wait at the
//! stop line and none left), r_l the vehicles waiting at l's stop line now and mu_l the discharge
//! rate of the movement of l's head: the smaller of l's sending rate (capacity factor in force,
//! replica scale, green share) and the receiving rate of the head's next cell. d_l is at least the
//! head's current wait and, when the head's next cell is closed, the time until it reopens. Costs
//! are refreshed every `update_s` seconds from the current and past road state only; no future
//! simulation state is read. Closures (factor 0) are announced schedule information: a path waits
//! at a link's entry and at its exit while the link is closed (the road zeroes both rates);
//! during a closure the queue term uses the nominal factor, so no later window is read before it
//! is in force. With costs frozen between refreshes and closure waits, the arrival time t + c(t) is
//! nondecreasing in t (FIFO), so label setting by arrival time (Dijkstra) gives the
//! time-dependent shortest path exactly."""))
R.append(("""    pub length: Vec<f64>,
    pub vlink: Vec<f64>,
    pub vclass: Vec<f64>,
    dist: Vec<f64>,""", """    pub length: Vec<f64>,
    pub vlink: Vec<f64>,
    pub vclass: Vec<f64>,
    pub recv: Vec<f64>,
    pub storage: Vec<f64>,
    pub footprint: Vec<f64>,
    dist: Vec<f64>,"""))
R.append(("""        let vclass: Vec<f64> = classes.iter().map(|k| k.first().copied().unwrap_or(f64::INFINITY)).collect();""",
"""        let vclass: Vec<f64> = classes.iter().map(|k| k.first().copied().unwrap_or(f64::INFINITY)).collect();
        let footprint: Vec<f64> = classes.iter().map(|k| k.get(12).copied().unwrap_or(0.)).collect();"""))
R.append(("""        let length: Vec<f64> = groups.iter().map(|g| g[0]).collect();
        let vlink: Vec<f64> = groups.iter().map(|g| g[1]).collect();""", """        let length: Vec<f64> = groups.iter().map(|g| g[0]).collect();
        let vlink: Vec<f64> = groups.iter().map(|g| g[1]).collect();
        let recv: Vec<f64> = groups.iter().map(|g| g[2]).collect();
        let storage: Vec<f64> = groups.iter().map(|g| g[4]).collect();"""))
R.append(("""            length,
            vlink,
            vclass,
            dist: vec![0.; n],""", """            length,
            vlink,
            vclass,
            recv,
            storage,
            footprint,
            dist: vec![0.; n],"""))
R.append(("""    /// Discharge rate (vehicles of the replica scale per second) of cell c's approach at t;
    /// during a closure, the rate after it ends.
    pub(crate) fn mu(&self, c: usize, t: f64, scale: f64) -> f64 {
        let w = self.closure_wait(c, t);
        self.send[c] * self.factor(c, t + w) * scale * self.share[c]
    }""", """    /// Capacity factor in force at t, or the nominal factor 1 during a closure (no later window is
    /// read before it is in force; the closure itself enters through `closure_wait`).
    fn factor_open(&self, c: usize, t: f64) -> f64 {
        let f = self.factor(c, t);
        if f > 0. { f } else { 1.0 }
    }
    /// Sending rate (vehicles of the replica scale per second) of cell c's approach at t.
    pub(crate) fn mu(&self, c: usize, t: f64, scale: f64) -> f64 {
        self.send[c] * self.factor_open(c, t) * scale * self.share[c]
    }
    /// Receiving rate of cell c at t (replica scale).
    pub(crate) fn receive_rate(&self, c: usize, t: f64, scale: f64) -> f64 {
        self.recv[c] * self.factor_open(c, t) * scale
    }
    /// Entry wait, traversal and exit wait of cell c entered at t: the arrival time at its
    /// downstream end, ready to leave.
    fn through(&self, cost: &[f64], c: usize, t: f64) -> f64 {
        let a = t + self.closure_wait(c, t) + cost[c];
        a + self.closure_wait(c, a)
    }"""))
R.append(("""    pub(crate) fn path_cost(&self, cost: &[f64], delay: &[f64], path: &[usize], t0: f64) -> (f64, f64) {
        let (mut t, mut d) = (t0, 0.);
        for &c in path {
            let w = self.closure_wait(c, t);
            t += w + cost[c];
            d += w + delay[c];
        }
        (t - t0, d)
    }""", """    pub(crate) fn path_cost(&self, cost: &[f64], delay: &[f64], path: &[usize], t0: f64) -> (f64, f64) {
        let (mut t, mut d) = (t0, 0.);
        for &c in path {
            let a = self.through(cost, c, t);
            d += a - t - cost[c] + delay[c];
            t = a;
        }
        (t - t0, d)
    }"""))
R.append(("""        let a0 = t0 + self.closure_wait(start, t0) + cost[start];
        self.dist[start] = a0;""", """        let a0 = self.through(cost, start, t0);
        self.dist[start] = a0;"""))
R.append(("""                let a = du + self.closure_wait(c, du) + cost[c];
                if self.seen[c] != sid || a < self.dist[c] {""", """                let a = self.through(cost, c, du);
                if self.seen[c] != sid || a < self.dist[c] {"""))
R.append(("""pub(crate) const ROUTE_COUNTERS: [&str; 10] = [""", """pub(crate) const ROUTE_COUNTERS: [&str; 11] = ["""))
R.append(("""    "routes_created",
    "car_departures_seen",
];""", """    "routes_created",
    "car_departures_seen",
    "switches_rejected_storage",
];"""))
R.append(("""    pub static_ext: usize,
    pub counters: [u64; 10],""", """    pub static_ext: usize,
    pub counters: [u64; 11],"""))
R.append(("""            static_ext: ext.len(),
            counters: [0; 10],""", """            static_ext: ext.len(),
            counters: [0; 11],"""))
R.append(("""    pub(crate) fn route_refresh(&mut self, t: f64) {
        let scale = self.road_state.scale;
        let (Some(r), Some(router)) = (self.route.as_mut(), self.router.as_mut()) else { return };
        if t + 1e-9 >= r.next_update {
            while r.next_update <= t + 1e-9 {
                r.next_update += r.spec.update_s;
            }
            let elapsed = if r.last_update.is_nan() { f64::INFINITY } else { t - r.last_update };
            for c in 0..router.cells() {
                let m = r.acc_n[c];
                r.obs[c] = if m > 0 { 0.5 * r.obs[c] + 0.5 * r.acc_sum[c] / m as f64 } else { 0.5 * r.obs[c] };
                r.acc_sum[c] = 0.;
                r.acc_n[c] = 0;
                let ready = self.road_state.cells[c].queue.iter().take_while(|a| a.target <= t + 1e-9).count();
                let mu = router.mu(c, t, scale);
                let qd = if mu > 0. { ready as f64 / mu } else { 0. };
                let d = r.obs[c].max(qd);""", """    pub(crate) fn route_refresh(&mut self, t: f64) {
        let scale = self.road_state.scale;
        let ext = self.road_state.extra_routes.clone();
        let road = self.road;
        let (Some(r), Some(router)) = (self.route.as_mut(), self.router.as_mut()) else { return };
        if t + 1e-9 >= r.next_update {
            let k = ((t + 1e-9 - r.next_update) / r.spec.update_s).floor() + 1.;
            r.next_update += k * r.spec.update_s;
            let elapsed = if r.last_update.is_nan() { f64::INFINITY } else { t - r.last_update };
            for c in 0..router.cells() {
                let q = &self.road_state.cells[c].queue;
                let ready = q.iter().take_while(|a| a.target <= t + 1e-9).count();
                let m = r.acc_n[c];
                r.obs[c] = if m > 0 {
                    0.5 * r.obs[c] + 0.5 * r.acc_sum[c] / m as f64
                } else if ready > 0 {
                    r.obs[c]
                } else {
                    0.5 * r.obs[c]
                };
                r.acc_sum[c] = 0.;
                r.acc_n[c] = 0;
                // The head's movement: its current wait, the discharge rate of the movement and an
                // announced closure of its next cell (current state and schedule only).
                let mut mu = router.mu(c, t, scale);
                let (mut head_wait, mut blocked) = (0f64, 0f64);
                if let Some(a) = q.front().filter(|a| a.target <= t + 1e-9) {
                    head_wait = t - a.target;
                    if let Some(&j) = road.qim_path_ext(&ext, a.tag).get(a.offset as usize + 1) {
                        mu = mu.min(router.receive_rate(j, t, scale));
                        blocked = router.closure_wait(j, t);
                    }
                }
                let qd = if mu > 0. { ready as f64 / mu } else { 0. };
                let d = r.obs[c].max(qd).max(head_wait).max(blocked);"""))
R.append(("""        let Some((c, p)) = best else { return };
        if !(cur - c >= need - 1e-9) || p == path {
            return;
        }
        let new_tag = self.route_intern(p, class, tag);""", """        let Some((c, p)) = best else { return };
        if !(cur - c >= need - 1e-9) || p == path {
            return;
        }
        if !self.route_fits(&p, class) {
            self.route.as_mut().unwrap().counters[10] += 1;
            return;
        }
        let new_tag = self.route_intern(p, class, tag);"""))
R.append(("""            {
                let r = self.route.as_mut().unwrap();
                if let Some(tr) = r.trips.get(&id) {
                    if tr.enroute as u32 >= r.spec.max_switch || (tau - tr.last_switch) < r.spec.min_gap_s {
                        r.counters[7] += 1;
                        continue;
                    }
                }
            }""", """            {
                let r = self.route.as_mut().unwrap();
                let (n, last) = r.trips.get(&id).map_or((0u32, f64::NAN), |tr| (tr.enroute as u32, tr.last_switch));
                if n >= r.spec.max_switch || (tau - last) < r.spec.min_gap_s {
                    r.counters[7] += 1;
                    continue;
                }
            }"""))
R.append(("""            let mut full = path[..k].to_vec();
            full.extend_from_slice(&p);""", """            if !self.route_fits(&p, class) {
                self.route.as_mut().unwrap().counters[10] += 1;
                continue;
            }
            let mut full = path[..k].to_vec();
            full.extend_from_slice(&p);"""))
R.append(("""    /// Consistency of the route extension with the routing state.""", """    /// Assumption A5 for a new route: every cell stores at least the class footprint.
    fn route_fits(&self, path: &[usize], class: usize) -> bool {
        let Some(router) = self.router.as_ref() else { return true };
        if self.road_state.law == QimLaw::PointQueue {
            return true;
        }
        let fp = router.footprint.get(class).copied().unwrap_or(0.);
        path.iter().all(|&c| router.storage[c] * self.road_state.scale + 1e-9 >= fp)
    }

    /// Consistency of the route extension with the routing state."""))
R.append(("""        b.extend_from_slice(b"QIMROUT1");""", """        b.extend_from_slice(b"QIMROUT2");"""))
R.append(("""        for x in r.counters {
            u(b, x);
        }
        f(b, r.max_fifo_excess);
        u(b, r.od_next as u64);
    }""", """        for x in r.counters {
            u(b, x);
        }
        f(b, r.max_fifo_excess);
    }"""))
R.append(("""        let Some(r) = self.route.as_mut().filter(|r| r.active) else { return Ok(Vec::new()) };""",
"""        let nclass = self.router.as_ref().map_or(0, |x| x.vclass.len());
        let Some(r) = self.route.as_mut().filter(|r| r.active) else { return Ok(Vec::new()) };"""))
R.append(("""        if magic != b"QIMROUT1" {""", """        if magic != b"QIMROUT2" {"""))
R.append(("""        for _ in 0..nd {
            let k = take()? as usize;
            let len = take()? as usize;""", """        for _ in 0..nd {
            let k = take()? as usize;
            if k >= nclass {
                return Err(bad("QIM routing state route class"));
            }
            let len = take()? as usize;"""))
R.append(("""        for k in 0..10 {
            r.counters[k] = take()?;
        }
        r.max_fifo_excess = f64::from_bits(take()?);
        r.od_next = take()? as usize;
        drop(take);""", """        for k in 0..r.counters.len() {
            r.counters[k] = take()?;
        }
        r.max_fifo_excess = f64::from_bits(take()?);
        drop(take);"""))
for old, new in R:
    n = s.count(old)
    if n != 1:
        sys.exit(f'expected one occurrence, found {n}: {old[:100]!r}')
    s = s.replace(old, new)
open(P, 'w', encoding='utf-8').write(s)
print('patched', len(R))
