//! Offline decomposition for live, fully drained, paired transit experiments.
//! Fails closed for changing traveler cohorts, terminal states or replanning.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value as V};
use std::collections::{BTreeMap as M, BTreeSet as Set};
use std::{
    env, fs,
    io::{BufWriter, Write},
};
type Key = (u32, u16);
#[derive(Deserialize)]
struct Request {
    request_id: String,
    trip_id: Option<u32>,
    terminal_status: String,
    release_s: Option<f64>,
    complete_s: Option<f64>,
    origin_door: Option<u32>,
    dest_door: Option<u32>,
    return_slot: Option<u32>,
    wait_s: f64,
    denied_total: i64,
    replans: u32,
    rides_planned: usize,
}
#[derive(Deserialize)]
struct Requests {
    binding: V,
    requests: Vec<Request>,
}
#[derive(Deserialize)]
struct Traces {
    rides: Vec<(u32, u8, u32, u16, u16, f64, f64, i64)>,
    arrivals: Vec<(u32, u16, u32, u32, f64, f64, usize, usize)>,
    departures: Vec<(u32, u16, f64, usize)>,
    refusals: Vec<(u32, u8, u32, u16, f64)>,
}
#[derive(Deserialize)]
struct Observation {
    binding: V,
    lines: Vec<(String, usize)>,
    trace: Traces,
}
#[derive(Deserialize)]
struct Mark {
    time_s: f64,
    sha256: String,
}
#[derive(Deserialize)]
struct Output {
    manifest_sha256: String,
    run_spec: String,
    state_digests: Vec<Mark>,
    multimodal: V,
}
#[derive(Default, Debug)]
struct Stop {
    line: u32,
    node: u32,
    sched: f64,
    open: f64,
    close: Option<f64>,
    alight: usize,
    continuing: usize,
    load: usize,
    board: usize,
    refusals: usize,
}
#[derive(Default, Debug)]
struct Ride {
    run: u32,
    from: u16,
    to: u16,
    ready: f64,
    on: f64,
    off: f64,
    den: i64,
    k: u8,
}
#[derive(Default, Debug, Clone, Copy, Serialize)]
struct Part {
    total: f64,
    access: f64,
    first: f64,
    transfer: f64,
    road: f64,
    dwell: f64,
    release: f64,
    denied: i64,
}
impl Part {
    fn add(&mut self, x: Self) {
        self.total += x.total;
        self.first += x.first;
        self.transfer += x.transfer;
        self.road += x.road;
        self.dwell += x.dwell;
        self.access += x.access;
        self.release += x.release;
        self.denied += x.denied;
    }
    fn diff(&self, x: Self) -> Self {
        let mut d = *self;
        d.total -= x.total;
        d.first -= x.first;
        d.transfer -= x.transfer;
        d.access -= x.access;
        d.road -= x.road;
        d.dwell -= x.dwell;
        d.release -= x.release;
        d.denied -= x.denied;
        d
    }
    fn check(&self) {
        near(
            self.total,
            self.access + self.first + self.transfer + self.road + self.dwell,
        )
    }
}
struct Trip {
    r: Request,
    legs: Vec<Ride>,
    x: Part,
}
struct Day {
    stops: M<Key, Stop>,
    lines: Vec<(String, usize)>,
    trips: M<String, Trip>,
    all: Part,
    denials: Set<(u32, u8, u32)>,
    states: usize,
    nreq: usize,
    nboard: usize,
}
fn get<T: serde::de::DeserializeOwned>(p: String) -> T {
    serde_json::from_slice(&fs::read(&p).unwrap_or_else(|_| panic!("Missing {p}"))).unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6 + 2e-12 * b.abs(), "{a} vs {b}")
}
fn load(dir: &str, arm: &str, refdir: &str) -> Day {
    let o: Observation = get(format!("{dir}/{arm}.rides.json"));
    let rr: Requests = get(format!("{dir}/{arm}.requests.json"));
    assert_eq!(rr.binding, o.binding);
    let q: Output = get(format!("{dir}/{arm}.json"));
    let reference: Output = get(format!("{refdir}/{arm}.json"));
    assert_eq!(q.manifest_sha256, reference.manifest_sha256);
    assert_eq!(q.run_spec, reference.run_spec);
    assert_eq!(q.run_spec, o.binding["run_spec"]);
    assert_eq!(q.multimodal, reference.multimodal);
    assert_eq!(q.state_digests.len(), reference.state_digests.len());
    for (z, y) in q.state_digests.iter().zip(&reference.state_digests) {
        assert_eq!((z.time_s, &z.sha256), (y.time_s, &y.sha256));
    }
    let marks = q.state_digests.len();
    assert!(marks > 0);
    let mut stops = M::new();
    for (run, pos, line, node, sched, open, alight, continuing) in o.trace.arrivals {
        assert!(stops
            .insert(
                (run, pos),
                Stop {
                    line,
                    node,
                    sched,
                    open,
                    alight,
                    continuing,
                    ..Stop::default()
                }
            )
            .is_none());
    }
    for (run, pos, close, load) in o.trace.departures {
        let st = stops.get_mut(&(run, pos)).unwrap();
        assert!(st.close.is_none() && close >= st.open && load >= st.continuing);
        st.close = Some(close);
        st.load = load;
    }
    let mut denials = Set::new();
    for (trip, k, run, from, t) in o.trace.refusals {
        let st = stops.get_mut(&(run, from)).unwrap();
        near(st.close.unwrap(), t);
        assert_eq!(st.load, o.lines[st.line as usize].1);
        st.refusals += 1;
        assert!(denials.insert((trip, k, run)));
    }
    let nboard = o.trace.rides.len();
    let mut leg_lists: M<u32, Vec<Ride>> = M::new();
    for (id, k, run, from, to, ready, on, cum) in o.trace.rides {
        let st = stops.get_mut(&(run, from)).unwrap();
        assert!(on >= st.open && on <= st.close.unwrap() && on >= ready && from < to);
        st.board += 1;
        let off = stops[&(run, to)].open;
        assert!(off >= on);
        let ls = leg_lists.entry(id).or_default();
        assert_eq!(ls.len(), k as usize);
        let previous = ls.iter().map(|l| l.den).sum::<i64>();
        assert!(cum >= previous);
        ls.push(Ride {
            run,
            from,
            to,
            ready,
            on,
            off,
            den: cum - previous,
            k,
        });
    }
    for st in stops.values() {
        assert_eq!(st.load, st.board + st.continuing);
    }
    let nreq = rr.requests.len();
    let mut trips = M::new();
    let mut all = Part::default();
    for r in rr.requests {
        if r.terminal_status != "completed" {
            assert!(
                r.terminal_status.contains("unreachable"),
                "{}",
                r.terminal_status
            );
            continue;
        }
        assert_eq!(r.replans, 0);
        let legs = leg_lists.remove(&r.trip_id.unwrap()).unwrap();
        assert_eq!(r.rides_planned, legs.len());
        let from = r.release_s.unwrap();
        let to = r.complete_s.unwrap();
        let mut x = Part {
            total: to - from,
            release: from,
            ..Part::default()
        };
        let mut previous = from;
        for l in &legs {
            assert!(l.ready >= previous - 1e-7);
            x.access += l.ready - previous;
            let w = l.on - l.ready;
            if l.k == 0 {
                x.first += w
            } else {
                x.transfer += w
            }
            let mut road = 0.;
            for pos in l.from..l.to {
                let dur = stops[&(l.run, pos + 1)].open - stops[&(l.run, pos)].close.unwrap();
                assert!(dur >= -1e-7);
                road += dur;
            }
            let ride = l.off - l.on;
            assert!(ride >= road - 1e-7);
            x.road += road;
            x.dwell += ride - road;
            x.denied += l.den;
            previous = l.off;
        }
        assert!(to >= previous - 1e-7);
        x.access += to - previous;
        near(x.first + x.transfer, r.wait_s);
        assert_eq!(x.denied, r.denied_total);
        x.check();
        all.add(x);
        assert!(trips
            .insert(r.request_id.clone(), Trip { r, legs, x })
            .is_none());
    }
    assert!(leg_lists.is_empty());
    all.check();
    let t = &q.multimodal["by_mode"]["transit"];
    assert_eq!(nreq as u64, t["requested"].as_u64().unwrap());
    assert_eq!(trips.len() as u64, t["completed"].as_u64().unwrap());
    near(
        all.total / trips.len() as f64,
        t["door_to_door_s"]["mean"].as_f64().unwrap(),
    );
    near(
        (all.first + all.transfer) / trips.len() as f64,
        t["wait_s"]["mean"].as_f64().unwrap(),
    );
    assert_eq!(all.denied as usize, denials.len());
    assert_eq!(
        nboard as u64,
        q.multimodal["counters"]["boardings"].as_u64().unwrap()
    );
    Day {
        stops,
        lines: o.lines,
        trips,
        all,
        denials,
        states: marks,
        nreq,
        nboard,
    }
}
#[derive(Default, Serialize)]
struct Sum {
    n: usize,
    longer: usize,
    shorter: usize,
    increase_s: f64,
    decrease_s: f64,
    delta: Part,
    denied_a: usize,
    denied_b: usize,
}
impl Sum {
    fn add(&mut self, a: &Trip, b: &Trip) {
        let x = b.x.diff(a.x);
        self.n += 1;
        self.longer += (x.total > 1e-6) as usize;
        self.shorter += (x.total < -1e-6) as usize;
        self.increase_s += x.total.max(0.);
        self.decrease_s += (-x.total).max(0.);
        self.delta.add(x);
        self.denied_a += (a.x.denied > 0) as usize;
        self.denied_b += (b.x.denied > 0) as usize;
    }
}
fn which(a: &Day, b: &Day, x: &Trip, y: &Trip) -> (String, usize) {
    let chain = |d: &Day, l: &Ride| (d.stops[&(l.run, l.from)].line, l.from, l.to);
    if x.legs.len() != y.legs.len()
        || x.legs
            .iter()
            .zip(&y.legs)
            .any(|(l, r)| chain(a, l) != chain(b, r))
    {
        return ("itinerary_changed".into(), 0);
    }
    let Some(k) = x.legs.iter().zip(&y.legs).position(|(l, r)| l.run != r.run) else {
        return ("same_runs".into(), 0);
    };
    let l = &x.legs[k];
    let r = &y.legs[k];
    let close_b = b.stops[&(l.run, l.from)].close.unwrap();
    let close_a = a.stops[&(r.run, r.from)].close.unwrap();
    let shift = if b.denials.contains(&(y.r.trip_id.unwrap(), r.k, l.run)) {
        "lost_capacity"
    } else if a.denials.contains(&(x.r.trip_id.unwrap(), l.k, r.run)) {
        "won_capacity"
    } else if close_b < r.ready - 1e-7 {
        "lost_connection"
    } else if close_a < l.ready - 1e-7 {
        "won_connection"
    } else {
        "other_change"
    };
    (
        format!("{}_{shift}", if k == 0 { "first" } else { "transfer" }),
        k,
    )
}
fn csv(p: String, s: &str) -> BufWriter<fs::File> {
    let mut f = BufWriter::new(fs::File::create(p).unwrap());
    writeln!(f, "{s}").unwrap();
    f
}

// Symmetric arithmetic decomposition of the arrival time at the final alighting stop.
// This is an exact change of observables, never a new simulated world with frozen queues.
#[derive(Default, Serialize)]
struct Clock {
    n: usize,
    changed_last_run: usize,
    total_s: f64,
    assignment_s: f64,
    assignment_at_a_s: f64,
    assignment_at_b_s: f64,
    same_run_clock_s: f64,
    interstop_s: f64,
    dwell_s: f64,
    egress_s: f64,
    release_s: f64,
}
impl Clock {
    fn add(&mut self, a: &Day, b: &Day, x: &Trip, y: &Trip) {
        let l = x.legs.last().unwrap();
        let r = y.legs.last().unwrap();
        let lx = (l.run, l.to);
        let ry = (r.run, r.to);
        let ar = a.stops[&ry].open;
        let bl = b.stops[&lx].open;
        let saa = ar - l.off;
        let sbb = r.off - bl;
        let shift = (saa + sbb) / 2.;
        let clock = ((bl - l.off) + (r.off - ar)) / 2.;
        let mut road = 0.;
        let mut dwell = 0.;
        for (run, pos) in [lx, ry] {
            near(a.stops[&(run, 0)].open, b.stops[&(run, 0)].open);
            for i in 0..pos {
                let va = &a.stops[&(run, i)];
                let vb = &b.stops[&(run, i)];
                let close = vb.close.unwrap() - va.close.unwrap();
                road += (b.stops[&(run, i + 1)].open - a.stops[&(run, i + 1)].open - close) / 2.;
                dwell += (close - (vb.open - va.open)) / 2.;
            }
        }
        near(clock, road + dwell);
        let egr = (y.r.complete_s.unwrap() - r.off) - (x.r.complete_s.unwrap() - l.off);
        let rel = y.x.release - x.x.release;
        let total = y.x.total - x.x.total;
        near(total, clock + shift + egr - rel);
        self.n += 1;
        self.changed_last_run += (l.run != r.run) as usize;
        self.assignment_s += shift;
        self.same_run_clock_s += clock;
        self.interstop_s += road;
        self.dwell_s += dwell;
        self.assignment_at_a_s += saa;
        self.assignment_at_b_s += sbb;
        self.total_s += total;
        self.egress_s += egr;
        self.release_s += rel;
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    assert_eq!(
        args.len(),
        4,
        "usage: river-attribution OBSERVED_PAIR_DIR REFERENCE_PAIR_DIR RESULTS_DIR"
    );
    let a = load(&args[1], "base", &args[2]);
    let b = load(&args[1], "alt", &args[2]);
    let out = &args[3];
    fs::create_dir_all(out).unwrap();
    assert_eq!(a.trips.len(), b.trips.len());
    assert_eq!(a.nreq, b.nreq);
    assert_eq!(a.lines, b.lines);
    assert_eq!(a.stops.len(), b.stops.len());
    let mut table=csv(format!("{out}/trips.csv"),"request_id,group,ride_index,duration_A_s,duration_B_s,delta_total_s,delta_first_wait_s,delta_transfer_wait_s,delta_bus_interstop_s,delta_bus_onboard_dwell_s,delta_walk_access_egress_s,delta_release_s,denials_A,denials_B");
    let mut details=csv(format!("{out}/rides_changed.csv"),"request_id,arm,k,line,run,pos0,pos1,ready_s,board_s,alight_s,denials,other_run_close_s_in_this_arm,old_run_refusal_in_this_arm");
    let mut groups: M<String, Sum> = M::new();
    let mut bydir: M<String, Sum> = M::new();
    let mut byden: M<String, Sum> = M::new();
    let mut byline: M<String, Sum> = M::new();
    let mut clocks: M<String, Clock> = M::new();
    let mut al = Sum::default();
    let mut jumps = Vec::new();
    let mut swapped_slots = 0;
    let mut shifted_release = 0;
    for (id, x) in &a.trips {
        let y = &b.trips[id];
        assert_eq!(
            (x.r.origin_door, x.r.dest_door),
            (y.r.origin_door, y.r.dest_door)
        );
        let d = y.x.diff(x.x);
        d.check();
        swapped_slots += (x.r.return_slot != y.r.return_slot) as usize;
        shifted_release += (d.release.abs() > 1e-6) as usize;
        let (group, k) = which(&a, &b, x, y);
        al.add(x, y);
        let endpoint = x.legs.last().unwrap();
        let last = &a.stops[&(endpoint.run, endpoint.to)];
        let endpoint_b = y.legs.last().unwrap();
        let dest = &b.stops[&(endpoint_b.run, endpoint_b.to)];
        if (last.line, last.node) == (dest.line, dest.node) {
            let line = &a.lines[last.line as usize].0;
            for key in [
                "paired".to_string(),
                format!("last_{line}"),
                format!("group_{group}"),
            ] {
                clocks.entry(key).or_default().add(&a, &b, x, y);
            }
        }
        groups.entry(group.clone()).or_default().add(x, y);
        bydir
            .entry(id.split(':').next().unwrap().to_owned())
            .or_default()
            .add(x, y);
        byden
            .entry(format!(
                "{}->{}",
                (x.x.denied > 0) as u8,
                (y.x.denied > 0) as u8
            ))
            .or_default()
            .add(x, y);
        let leg = &x.legs[k];
        let li = a.stops[&(leg.run, leg.from)].line as usize;
        byline
            .entry(format!("{}@{}", group, a.lines[li].0))
            .or_default()
            .add(x, y);
        writeln!(
            table,
            "{id},{group},{k},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{:.9},{},{}",
            x.x.total,
            y.x.total,
            d.total,
            d.first,
            d.transfer,
            d.road,
            d.dwell,
            d.access,
            d.release,
            x.x.denied,
            y.x.denied
        )
        .unwrap();
        jumps.push((d.total, id.clone(), group.clone()));
        if group != "same_runs" || d.total.abs() > 60. {
            for (tag, t, m, z) in [("A", x, &a, y), ("B", y, &b, x)] {
                for l in &t.legs {
                    let line = &m.lines[m.stops[&(l.run, l.from)].line as usize].0;
                    let other = z.legs.get(l.k as usize);
                    let close = other
                        .and_then(|oth| m.stops[&(oth.run, oth.from)].close)
                        .unwrap_or(-1.);
                    let denied = other.is_some_and(|oth| {
                        m.denials.contains(&(t.r.trip_id.unwrap(), l.k, oth.run))
                    });
                    writeln!(
                        details,
                        "{id},{tag},{},{line},{},{},{},{:.9},{:.9},{:.9},{},{:.9},{denied}",
                        l.k, l.run, l.from, l.to, l.ready, l.on, l.off, l.den, close
                    )
                    .unwrap();
                }
            }
        }
    }
    fs::write(
        format!("{out}/clock.json"),
        serde_json::to_vec_pretty(&clocks).unwrap(),
    )
    .unwrap();
    let mut visits=csv(format!("{out}/visits.csv"),"line,run,pos,node,scheduled_s,arrival_A_s,arrival_B_s,delta_interstop_s,delta_open_s,board_A,board_B,alight_A,alight_B,delta_dwell_s,load_A,load_B,refused_A,refused_B");
    let mut changed_arrivals = 0;
    let mut changed_loads = 0;
    let mut changed_board = 0;
    let mut changed_dwell = 0;
    let mut max = 0f64;
    let mut firsts = Vec::new();
    for (&(run, pos), va) in &a.stops {
        let vb = &b.stops[&(run, pos)];
        assert_eq!((va.node, va.line), (vb.node, vb.line));
        near(va.sched, vb.sched);
        let d = vb.open - va.open;
        let road = if pos == 0 {
            near(d, 0.);
            0.
        } else {
            let k = (run, pos - 1);
            d + a.stops[&k].close.unwrap() - b.stops[&k].close.unwrap()
        };
        let dwell = vb.close.unwrap_or(vb.open) - va.close.unwrap_or(va.open) - d;
        if d.abs() > 1e-6 {
            changed_arrivals += 1;
            firsts.push((va.open.min(vb.open), run, pos));
        }
        changed_loads += (va.load != vb.load) as usize;
        changed_board += (va.board != vb.board) as usize;
        changed_dwell += (dwell.abs() > 1e-6) as usize;
        max = max.max(d.abs());
        let line = &a.lines[va.line as usize].0;
        writeln!(visits,"{line},{run},{pos},{},{:.9},{:.9},{:.9},{road:.9},{d:.9},{},{},{},{},{dwell:.9},{},{},{},{}",va.node,va.sched,va.open,vb.open,va.board,vb.board,va.alight,vb.alight,va.load,vb.load,va.refusals,vb.refusals).unwrap();
    }
    firsts.sort_by(|u, v| u.0.total_cmp(&v.0));
    jumps.sort_by(|u, v| u.0.total_cmp(&v.0));
    near(al.delta.total, b.all.total - a.all.total);
    assert_eq!(al.n, groups.values().map(|x| x.n).sum::<usize>());
    let mut summary = json!({"reference_marks":[a.states,b.states],"requested":a.nreq,"paired":al,"totals_A":a.all,"totals_B":b.all,"categories":groups,"direction":bydir,"denial":byden,"board":[a.nboard,b.nboard],"max_increase":jumps.last(),"max_decrease":jumps.first(),"return_slot_changes":swapped_slots,"release_time_changes":shifted_release,
 "visits":{"n":a.stops.len(),"shifted_open":changed_arrivals,"changed_load":changed_loads,"changed_board":changed_board,"changed_dwell":changed_dwell,"max_arrival_change":max,"first":firsts.first()}});
    let d = al.delta;
    let n = al.n as f64;
    summary["paired"]["mean_delta_s"] = json!(d.total / n);
    summary["paired"]["mean_components_s"] = json!({"first":d.first/n,"transfer":d.transfer/n,"road":d.road/n,"dwell":d.dwell/n,"access":d.access/n});
    summary["paired"]["component_person_h"] = json!({"first":d.first/3600.,"transfer":d.transfer/3600.,"road":d.road/3600.,"dwell":d.dwell/3600.,"access":d.access/3600.,"total":d.total/3600.});
    for (name, v) in [("summary", summary), ("byline", json!(byline))] {
        fs::write(
            format!("{out}/{name}.json"),
            serde_json::to_vec_pretty(&v).unwrap(),
        )
        .unwrap();
    }
    println!(
        "matched {} requests, {} completed pairs; delta {} person seconds",
        a.nreq, al.n, al.delta.total
    );
}
#[cfg(test)]
mod tests {
    use super::*;
    fn day(delay: f64) -> Day {
        let mut stops = M::new();
        for run in 0..2 {
            let t = run as f64 * 300.;
            stops.insert(
                (run, 0),
                Stop {
                    open: t,
                    close: Some(t + 10. + delay),
                    ..Default::default()
                },
            );
            stops.insert(
                (run, 1),
                Stop {
                    open: t + 80. + delay * 2.,
                    ..Default::default()
                },
            );
        }
        Day {
            stops,
            lines: vec![("A".into(), 60)],
            trips: M::new(),
            all: Part::default(),
            denials: Set::new(),
            states: 0,
            nreq: 1,
            nboard: 1,
        }
    }
    fn trip(day: &Day, run: u32, ready: f64) -> Trip {
        let finish = day.stops[&(run, 1)].open;
        Trip {
            r: Request {
                request_id: "out:1:0".into(),
                trip_id: Some(0),
                terminal_status: "completed".into(),
                release_s: Some(0.),
                complete_s: Some(finish),
                origin_door: Some(7),
                dest_door: Some(8),
                return_slot: None,
                wait_s: 0.,
                denied_total: 0,
                replans: 0,
                rides_planned: 1,
            },
            legs: vec![Ride {
                run,
                to: 1,
                off: finish,
                ready,
                ..Default::default()
            }],
            x: Part {
                total: finish,
                ..Default::default()
            },
        }
    }
    #[test]
    fn clock_reverses_and_adds() {
        let a = day(0.);
        let b = day(5.);
        let x = trip(&a, 0, 0.);
        let y = trip(&b, 1, 0.);
        let mut c = Clock::default();
        c.add(&a, &b, &x, &y);
        near(c.assignment_s, 300.);
        near(c.interstop_s, 5.);
        near(c.dwell_s, 5.);
        near(c.total_s, 310.);
        c.add(&b, &a, &y, &x);
        near(c.assignment_s, 0.);
        near(c.same_run_clock_s, 0.);
        near(c.total_s, 0.);
    }
    #[test]
    fn differentiate_unavailable_full_and_retained() {
        let a = day(5.);
        let mut b = day(0.);
        let x = trip(&a, 0, 12.);
        let y = trip(&b, 1, 12.);
        assert_eq!(which(&a, &b, &x, &y).0, "first_lost_connection");
        assert_eq!(which(&b, &a, &y, &x).0, "first_won_connection");
        let z = trip(&b, 1, 5.);
        b.denials.insert((0, 0, 0));
        assert_eq!(which(&a, &b, &x, &z).0, "first_lost_capacity");
        assert_eq!(which(&b, &a, &z, &x).0, "first_won_capacity");
        assert_eq!(which(&a, &a, &x, &x).0, "same_runs");
    }
    #[test]
    #[should_panic]
    fn unbalanced_time_is_rejected() {
        Part {
            total: 1.,
            ..Default::default()
        }
        .check()
    }
}
