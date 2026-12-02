#!/usr/bin/env python3
"""L3 patch part 2: node loop, post-loop skip, checks, engine spec/identity/state, tests."""
import sys, pathlib
WT = pathlib.Path(sys.argv[1])
S = WT / "crates/metroflow-rust/src"

def sub(path, old, new, count=1):
    p = S / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f"{path}: expected {count} of {old[:70]!r}, found {n}")
    p.write_text(t.replace(old, new))

R = "v1_qim_road.rs"
sub(R, '''            src_debt: 0.,
            share: 0.,
        }
    }
}''', '''            src_debt: 0.,
            share: 0.,
            src_share: 0.,
        }
    }
}''')
# up_node refresh + per-node sources before the node loop
sub(R, '''        // Node service: event-driven within the step, indivisible vehicles.
        let mut position = vec![0usize; n];''', '''        // Weighted sources: the node feeding each cell (from the route registry, refreshed when
        // routes were added) and, per node, the cells whose sources compete in its event loop.
        let weighted = source_event && s.source_weighted;
        let mut node_srcs: Vec<Vec<usize>> = Vec::new();
        if weighted {
            let total = self.routes.len() + ext.len();
            if s.up_node.len() != n {
                s.up_node = vec![usize::MAX; n];
                s.up_routes = 0;
            }
            if s.up_routes < total {
                let mut down = vec![usize::MAX; n];
                for (ni, inc) in self.incoming.iter().enumerate() {
                    for &c in inc {
                        down[c] = ni;
                    }
                }
                for tag in s.up_routes..total {
                    for w in self.qim_path_ext(ext, tag as u32).windows(2) {
                        if s.up_node[w[1]] == usize::MAX {
                            s.up_node[w[1]] = down[w[0]];
                        }
                    }
                }
                s.up_routes = total;
            }
            node_srcs = vec![Vec::new(); self.incoming.len()];
            for i in 0..n {
                let u = s.up_node[i];
                if u != usize::MAX && (!s.cells[i].pending.is_empty() || s.cells[i].src_debt > 0.) {
                    node_srcs[u].push(i);
                }
            }
        }
        // Node service: event-driven within the step, indivisible vehicles.
        let mut position = vec![0usize; n];''')
# iterate with node index
sub(R, '''            for inc in self.incoming.iter() {
                let mut cursor = 0.0f64;
                let mut iterations = 0u64;
                loop {
                    iterations += 1;
                    if iterations > 4_000_000 {
                        return Err(budget("QIM node event bound (4e6) exceeded"));
                    }
                    let mut cands: Vec<(f64, usize)> = Vec::new();
                    for &i in inc {
                        let c = &s.cells[i];
                        let p = position[i];
                        if c.debt > 0. || p >= c.queue.len() || p >= ready[i].len() {
                            continue;
                        }
                        if ready[i][p] <= cursor {
                            cands.push((ready[i][p], i));
                        }
                    }''', '''            for (ni, inc) in self.incoming.iter().enumerate() {
                let srcs: &[usize] = if weighted { &node_srcs[ni] } else { &[] };
                let mut cursor = 0.0f64;
                let mut iterations = 0u64;
                loop {
                    iterations += 1;
                    if iterations > 4_000_000 {
                        return Err(budget("QIM node event bound (4e6) exceeded"));
                    }
                    let mut cands: Vec<(f64, usize)> = Vec::new();
                    for &i in inc {
                        let c = &s.cells[i];
                        let p = position[i];
                        if c.debt > 0. || p >= c.queue.len() || p >= ready[i].len() {
                            continue;
                        }
                        if ready[i][p] <= cursor {
                            cands.push((ready[i][p], i));
                        }
                    }
                    // Weighted sources: the source of cell i is a contender with key n + i, ready
                    // at its offer (birth law: its birth), free when it owes no passage.
                    for &i in srcs {
                        let c = &s.cells[i];
                        if c.src_debt > 0. {
                            continue;
                        }
                        if let Some(a) = c.pending.front() {
                            let r = ((if admit_offer { a.target } else { a.birth }) - t).max(0.);
                            if r <= cursor {
                                cands.push((r, n + i));
                            }
                        }
                    }''')
# holes for source candidates
sub(R, '''                    if holes_event {
                        for &(_, i) in &cands {
                            let a = s.cells[i].queue[position[i]];
                            if let Some(j) = self.qim_dest(ext, &a) {
                                space[j] += qim_mature_until(&s.cells[j].holes, start_holes[j], &mut mat_ptr[j], t + cursor);
                            }
                        }
                    }''', '''                    if holes_event {
                        for &(_, i) in &cands {
                            if i >= n {
                                let j = i - n;
                                space[j] += qim_mature_until(&s.cells[j].holes, start_holes[j], &mut mat_ptr[j], t + cursor);
                                continue;
                            }
                            let a = s.cells[i].queue[position[i]];
                            if let Some(j) = self.qim_dest(ext, &a) {
                                space[j] += qim_mature_until(&s.cells[j].holes, start_holes[j], &mut mat_ptr[j], t + cursor);
                            }
                        }
                    }''')
# contested storage: eligibility list
sub(R, '''                        let mut el: Vec<(f64, usize, usize, f64)> = Vec::new();
                        for &(r, i) in &cands {
                            if !(send_of(i) > 0.) {
                                continue;
                            }
                            let a = s.cells[i].queue[position[i]];''', '''                        let mut el: Vec<(f64, usize, usize, f64)> = Vec::new();
                        for &(r, i) in &cands {
                            if i >= n {
                                let j = i - n;
                                let a = *s.cells[j].pending.front().unwrap();
                                if receive[j] > 0. && free[j] > 1e-13 {
                                    el.push((r, i, j, a.mass * self.qim_footprint(ext, a.tag)));
                                }
                                continue;
                            }
                            if !(send_of(i) > 0.) {
                                continue;
                            }
                            let a = s.cells[i].queue[position[i]];''')
# contested storage: ordering of candidates when emitting (destination of a source key)
sub(R, '''                            for &(r, i) in &cands {
                                let a = s.cells[i].queue[position[i]];
                                match self.qim_dest(ext, &a) {
                                    Some(j) if contested.contains(&j) => {''', '''                            for &(r, i) in &cands {
                                let dest = if i >= n { Some(i - n) } else { self.qim_dest(ext, &s.cells[i].queue[position[i]]) };
                                match dest {
                                    Some(j) if contested.contains(&j) => {''')
sub(R, '''                                        let wsum = sum(ks.iter().map(|&k| self.groups[el[k].1][5]));''', '''                                        let wt = |key: usize| if key >= n { self.groups[key - n][5] } else { self.groups[key][5] };
                                        let wsum = sum(ks.iter().map(|&k| wt(el[k].1)));''')
sub(R, '''                                                best = match best {
                                                    Some(b) if s.cells[el[k].1].share <= s.cells[el[ks[b]].1].share + 1e-12 => Some(b),
                                                    _ => Some(m),
                                                };''', '''                                                let sh = |key: usize| if key >= n { s.cells[key - n].src_share } else { s.cells[key].share };
                                                best = match best {
                                                    Some(b) if sh(el[k].1) <= sh(el[ks[b]].1) + 1e-12 => Some(b),
                                                    _ => Some(m),
                                                };''')
sub(R, '''                                            for &k in ks {
                                                let c = el[k].1;
                                                s.cells[c].share += self.groups[c][5] / wsum;
                                            }
                                            s.cells[el[ks[m]].1].share -= 1.;''', '''                                            for &k in ks {
                                                let c = el[k].1;
                                                if c >= n {
                                                    s.cells[c - n].src_share += wt(c) / wsum;
                                                } else {
                                                    s.cells[c].share += wt(c) / wsum;
                                                }
                                            }
                                            let wk = el[ks[m]].1;
                                            if wk >= n {
                                                s.cells[wk - n].src_share -= 1.;
                                            } else {
                                                s.cells[wk].share -= 1.;
                                            }''')
# crossing loop: source admission branch
sub(R, '''                    for (r, i) in cands {
                        if !(send_of(i) > 0.) {
                            continue;
                        }
                        let a = s.cells[i].queue[position[i]];''', '''                    for (r, i) in cands {
                        if i >= n {
                            // Weighted source admission at the loop instant: receiving budget and
                            // whole-footprint residual storage of its cell, then one passage owed.
                            let j = i - n;
                            let Some(a0) = s.cells[j].pending.front().copied() else { continue };
                            let fp = a0.mass * self.qim_footprint(ext, a0.tag);
                            if !(receive[j] > 0.) || !(free[j] > 1e-13) || space[j] + QIM_SPACE_EPS < fp {
                                continue;
                            }
                            space[j] = (space[j] - fp).max(0.);
                            let mut a = s.cells[j].pending.pop_front().unwrap();
                            let kc = self.qim_class(ext, &a);
                            s.ledger[kc][2] += a.mass * (cursor - r);
                            source_wait += a.mass * (cursor - r);
                            a.enter = t + cursor;
                            incoming[j].push((a, (self.classes[kc][11], self.classes[kc][7])));
                            stats.admissions += 1;
                            s.cells[j].src_debt = a.mass;
                            continue;
                        }
                        if !(send_of(i) > 0.) {
                            continue;
                        }
                        let a = s.cells[i].queue[position[i]];''')
# debts: beta for sources, future events of sources
sub(R, '''                    let mut beta: BTreeMap<usize, BTreeMap<usize, f64>> = BTreeMap::new();
                    let mut future: Vec<f64> = Vec::new();
                    for &i in inc {
                        let c = &s.cells[i];
                        if c.debt > 0. {
                            beta.insert(i, BTreeMap::from([(c.debt_to, 1.0)]));
                        } else {
                            let p = position[i];
                            if p < c.queue.len() && p < ready[i].len() && ready[i][p] > cursor && ready[i][p] < dt {
                                future.push(ready[i][p]);
                            }
                        }
                    }''', '''                    let mut beta: BTreeMap<usize, BTreeMap<usize, f64>> = BTreeMap::new();
                    let mut future: Vec<f64> = Vec::new();
                    for &i in inc {
                        let c = &s.cells[i];
                        if c.debt > 0. {
                            beta.insert(i, BTreeMap::from([(c.debt_to, 1.0)]));
                        } else {
                            let p = position[i];
                            if p < c.queue.len() && p < ready[i].len() && ready[i][p] > cursor && ready[i][p] < dt {
                                future.push(ready[i][p]);
                            }
                        }
                    }
                    for &j in srcs {
                        let c = &s.cells[j];
                        if c.src_debt > 0. {
                            beta.insert(n + j, BTreeMap::from([(j, 1.0)]));
                        } else if let Some(a) = c.pending.front() {
                            let r = ((if admit_offer { a.target } else { a.birth }) - t).max(0.);
                            if r > cursor && r < dt {
                                future.push(r);
                            } else if r <= cursor && holes_event && mat_ptr[j] < start_holes[j] && space[j] + QIM_SPACE_EPS < a.mass * self.qim_footprint(ext, a.tag) {
                                let m = s.cells[j].holes[mat_ptr[j]].0 - t;
                                if m > cursor && m < dt {
                                    future.push(m);
                                }
                            }
                        }
                    }''')
sub(R, '''                    let send: BTreeMap<usize, f64> = beta.keys().map(|&i| (i, send_of(i))).collect();''',
    '''                    let send: BTreeMap<usize, f64> = beta.keys().map(|&i| (i, if i >= n { receive[i - n] } else { send_of(i) })).collect();''')
sub(R, '''                        self.rates(&beta, &send, &rec)?.into_iter().filter(|(_, r)| *r > 0.).collect()''',
    '''                        self.rates_w(&beta, &send, &rec, &|k| if k >= n { self.groups[k - n][5] } else { self.groups[k][5] })?.into_iter().filter(|(_, r)| *r > 0.).collect()''')
sub(R, '''                    for (&i, &r) in &rates {
                        let limit = s.cells[i].debt / r;
                        if limit < h {
                            h = limit;
                            binding = Some(i);
                        }
                    }''', '''                    for (&i, &r) in &rates {
                        let limit = if i >= n { s.cells[i - n].src_debt } else { s.cells[i].debt } / r;
                        if limit < h {
                            h = limit;
                            binding = Some(i);
                        }
                    }''')
sub(R, '''                    for (&i, &r) in &rates {
                        let c = &mut s.cells[i];
                        let left = c.debt - r * h;
                        if binding == Some(i) || left <= 1e-14 * c.debt.max(1.) {
                            c.debt = 0.;
                            c.debt_to = usize::MAX;
                        } else {
                            c.debt = left;
                        }
                    }''', '''                    for (&i, &r) in &rates {
                        if i >= n {
                            let c = &mut s.cells[i - n];
                            let left = c.src_debt - r * h;
                            c.src_debt = if binding == Some(i) || left <= 1e-14 * c.src_debt.max(1.) { 0. } else { left };
                            continue;
                        }
                        let c = &mut s.cells[i];
                        let left = c.debt - r * h;
                        if binding == Some(i) || left <= 1e-14 * c.debt.max(1.) {
                            c.debt = 0.;
                            c.debt_to = usize::MAX;
                        } else {
                            c.debt = left;
                        }
                    }''')
# post-loop: cells handled in the loop only accrue the wait of atoms still pending
sub(R, '''            for i in 0..n {
                if s.cells[i].pending.is_empty() && !(s.cells[i].src_debt > 0.) {
                    continue;
                }
                let mut uses = std::mem::take(&mut use_ev[i]);''', '''            for i in 0..n {
                if s.cells[i].pending.is_empty() && !(s.cells[i].src_debt > 0.) {
                    continue;
                }
                if weighted && s.up_node[i] != usize::MAX {
                    for a in &s.cells[i].pending {
                        let b = ((if admit_offer { a.target } else { a.birth }) - t).max(0.);
                        let kc = self.qim_class(ext, a);
                        s.ledger[kc][2] += a.mass * (dt - b);
                        source_wait += a.mass * (dt - b);
                    }
                    continue;
                }
                let mut uses = std::mem::take(&mut use_ev[i]);''')
# checks
sub(R, '''            if !(c.src_debt >= 0. && c.src_debt < 1. + 1e-9) || (!whole && c.src_debt != 0.) || !c.share.is_finite() || c.share.abs() > 1e6 {''',
    '''            if !(c.src_debt >= 0. && c.src_debt < 1. + 1e-9) || (!whole && c.src_debt != 0.) || !c.share.is_finite() || c.share.abs() > 1e6
                || !c.src_share.is_finite() || c.src_share.abs() > 1e6 || (!s.source_weighted && c.src_share != 0.)
            {''')
print("part 2 road ok")

E = "v1_qim_engine.rs"
sub(E, '''    pub admit_offer: bool,
    /// Dynamic route choice of car trips (None: fixed routes).''', '''    pub admit_offer: bool,
    /// qim-source-weighted-v1 (spec source=weighted).
    pub source_weighted: bool,
    /// Dynamic route choice of car trips (None: fixed routes).''')
sub(E, "holes_event: true, source_event: true, fair_merge: true, admit_offer: false, routing: None, mm: None, mm_id: None };",
    "holes_event: true, source_event: true, fair_merge: true, admit_offer: false, source_weighted: false, routing: None, mm: None, mm_id: None };")
sub(E, '''                "source" => {
                    c.source_event = match v {
                        "event" => true,
                        "step" => false,
                        _ => return Err(bad("QIM spec source must be event or step")),
                    }
                }''', '''                "source" => {
                    (c.source_event, c.source_weighted) = match v {
                        "event" => (true, false),
                        "step" => (false, false),
                        "weighted" => (true, true),
                        _ => return Err(bad("QIM spec source must be event, step or weighted")),
                    }
                }''')
sub(E, '''        if c.admit_offer && !(c.source_event && c.admission == QimAdmission::WholeFootprint) {''', '''        if c.source_weighted && c.admission != QimAdmission::WholeFootprint {
            return Err(bad("QIM spec source=weighted needs whole-footprint admission"));
        }
        if c.admit_offer && !(c.source_event && c.admission == QimAdmission::WholeFootprint) {''')
sub(E, '''            if self.holes_event { "event" } else { "step" },
            if self.source_event { "event" } else { "step" },''', '''            if self.holes_event { "event" } else { "step" },
            if self.source_weighted { "weighted" } else if self.source_event { "event" } else { "step" },''')
sub(E, '''            if self.admit_offer {
                s.push_str("+admit-offer");
            }''', '''            if self.admit_offer {
                s.push_str("+admit-offer");
            }
            if self.source_weighted {
                s.push_str("+source-weighted");
            }''')
sub(E, '''            admit_offer: cfg.admit_offer,
        };
        let mut s = Self {''', '''            admit_offer: cfg.admit_offer,
            source_weighted: cfg.source_weighted,
        };
        let mut s = Self {''')
sub(E, "u(&mut b, (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2) | ((self.road_state.admit_offer as u64) << 3));",
    "u(&mut b, (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2) | ((self.road_state.admit_offer as u64) << 3) | ((self.road_state.source_weighted as u64) << 4));")
sub(E, "        let want = (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2) | ((self.road_state.admit_offer as u64) << 3);",
    "        let want = (self.road_state.holes_event as u64) | ((self.road_state.source_event as u64) << 1) | ((self.road_state.fair_merge as u64) << 2) | ((self.road_state.admit_offer as u64) << 3) | ((self.road_state.source_weighted as u64) << 4);")
sub(E, '''        if self.road_state.admit_offer {
            for row in &self.offer_audit {
                for x in row {
                    f(&mut b, *x);
                }
            }
        }
        b
    }''', '''        if self.road_state.admit_offer {
            for row in &self.offer_audit {
                for x in row {
                    f(&mut b, *x);
                }
            }
        }
        if self.road_state.source_weighted {
            for c in &self.road_state.cells {
                f(&mut b, c.src_share);
            }
        }
        b
    }''')
sub(E, '''        if self.road_state.admit_offer {
            for row in self.offer_audit.iter_mut() {
                for x in row.iter_mut() {
                    *x = r.f()?;
                }
            }
        }
        if r.i != bytes.len() { return Err(bad("QIM state trailing bytes")); }''', '''        if self.road_state.admit_offer {
            for row in self.offer_audit.iter_mut() {
                for x in row.iter_mut() {
                    *x = r.f()?;
                }
            }
        }
        if self.road_state.source_weighted {
            for c in rs.cells.iter_mut() {
                c.src_share = r.f()?;
            }
        }
        if r.i != bytes.len() { return Err(bad("QIM state trailing bytes")); }''')
print("part 2 engine ok")
