//! Gated FIFO boarding after alighting. A visit holds the stopping position
//! until all service work ends, including work added by newly ready riders.
use super::*;

#[derive(Default, serde::Serialize)]
pub(super) struct Stats {
    pub(super) road_exits: u64,
    pub(super) lag_sum: f64,
    pub(super) lag_max: f64,
    door_checks: u64,
    boardings_ready_after_open: u64,
    boarding_extensions: u64,
}

impl Stats {
    pub(super) fn encode(&self, b: &mut Vec<u8>) {
        for x in [
            self.road_exits,
            self.door_checks,
            self.boardings_ready_after_open,
            self.boarding_extensions,
        ] {
            put_u(b, x);
        }
        put_f(b, self.lag_sum);
        put_f(b, self.lag_max);
    }
    pub(super) fn decode(bytes: &[u8], at: &mut usize) -> CoreResult<Self> {
        Ok(Self {
            road_exits: get_u(bytes, at)?,
            door_checks: get_u(bytes, at)?,
            boardings_ready_after_open: get_u(bytes, at)?,
            boarding_extensions: get_u(bytes, at)?,
            lag_sum: get_f(bytes, at)?,
            lag_max: get_f(bytes, at)?,
        })
    }
}

fn board_ready(
    trips: &mut [PTrip],
    q: &mut VecDeque<u32>,
    rs: &mut RunState,
    run: u32,
    cap: usize,
    te: f64,
) -> (usize, u64) {
    let load = rs.onboard.len();
    let mut after_open = 0;
    while rs.onboard.len() < cap {
        let Some(&id) = q.front() else { break };
        let tr = &mut trips[id as usize];
        if tr.stop_t > te {
            break;
        }
        q.pop_front();
        after_open += u64::from(tr.stop_t > rs.open_at);
        tr.status = ST_ONBOARD;
        tr.run = run;
        tr.wait += te - tr.stop_t;
        rs.onboard.push((id, tr.plan[tr.k as usize].2));
    }
    let boarded = rs.onboard.len() - load;
    rs.boarded += boarded as u32;
    rs.max_load = rs.max_load.max(rs.onboard.len() as u32);
    (boarded, after_open)
}

impl<'a> QimEngine<'a> {
    pub(super) fn mm_live_close(
        &mut self,
        run: u32,
        te: f64,
        t: f64,
        offers: &mut Vec<QimAtom>,
        idle: bool,
    ) -> CoreResult<()> {
        let mm = self
            .mm
            .as_mut()
            .ok_or_else(|| bad("live boarding needs multimodal state"))?;
        let li = mm.net.run_line[run as usize];
        let line = &mm.net.lines[li as usize];
        let rs = &mut mm.runs[run as usize];
        let pos = rs.next;
        mm.live_stats.door_checks += 1;
        let (n, late) = match mm.queues.get_mut(&(li, pos)) {
            Some(q) => board_ready(&mut mm.trips, q, rs, run, line.capacity as usize, te),
            None => (0, 0),
        };
        mm.counters[0] += n as u64;
        mm.live_stats.boardings_ready_after_open += late;
        let additional = if n == 0 {
            0.0
        } else {
            n as f64 * line.board + if idle { line.dwell } else { 0.0 }
        };
        if additional > 0.0 {
            mm.live_stats.boarding_extensions += 1;
            self.schedule(te + additional, Ev::MmCheckDoors, run);
            return Ok(());
        }

        // A refusal is counted once at the final closing, including riders
        // who became eligible during the last boarding service interval.
        let stop_node = mm.net.stop_nodes[line.stops[pos as usize] as usize];
        if let Some(q) = mm.queues.get(&(li, pos)) {
            for &id in q {
                let tr = &mut mm.trips[id as usize];
                if tr.stop_t > te {
                    break;
                }
                tr.denied += 1;
                mm.counters[2] += 1;
                if tr.denied == 1 {
                    if let Some(obs) = mm.cause_obs.as_mut().and_then(|v| v.get_mut(id as usize)) {
                        obs.first_denied_t = te;
                        obs.first_denied_line = li;
                        obs.first_denied_pos = pos;
                        obs.first_denied_stop = stop_node;
                        obs.first_denied_run = run;
                    }
                }
            }
        }
        rs.pass_m += rs.onboard.len() as f64 * line.leg_m[pos as usize];
        rs.next = pos + 1;
        rs.open_at = NAN;
        let more = line
            .runs
            .iter()
            .any(|&r| !mm.runs[r as usize].done && mm.runs[r as usize].next <= pos);
        if !more {
            if let Some(queue) = mm.queues.remove(&(li, pos)) {
                for &id in &queue {
                    let tr = &mut mm.trips[id as usize];
                    tr.wait += (te - tr.stop_t).max(0.0);
                    if let Some(obs) = mm.cause_obs.as_mut().and_then(|v| v.get_mut(id as usize)) {
                        if obs.missed_mode == 0 {
                            obs.missed_mode = 1;
                            obs.last_run_t = te;
                            obs.last_run_line = li;
                            obs.last_run_pos = pos;
                            obs.last_run_stop = stop_node;
                            obs.last_run_id = run;
                        }
                    }
                }
                // The live calendar has never queued a future stop arrival.
                // These zero-walk replans re-enter before the next equal-time closing.
                for id in queue {
                    self.schedule(te, Ev::MmAtStop, id);
                }
            }
        }
        self.mm_bus_depart(run, te, t, offers);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting(id: u32, at: f64) -> PTrip {
        PTrip {
            leg: id,
            mode: MODE_TRANSIT,
            status: ST_WAITING,
            reason: R_NONE,
            k: 0,
            origin: 0,
            dest: 1,
            release: 0.0,
            access: 0.0,
            egress: 0.0,
            complete: NAN,
            stop_t: at,
            wait: 0.0,
            sched_arr: NAN,
            denied: 0,
            replans: 0,
            run: u32::MAX,
            walk_last: 0.0,
            plan: vec![(0, 0, 1, 0.0)],
        }
    }
    #[test]
    fn mid_dwell_arrival_can_board_last_run_without_consuming_future_arrivals() {
        let mut run = RunState {
            open_at: 10.0,
            ..Default::default()
        };
        let mut trips = vec![
            waiting(0, 9.0),
            waiting(1, 11.0),
            waiting(2, 12.5),
            waiting(3, 13.0),
        ];
        let mut queue = VecDeque::from([0, 1, 2, 3]);
        assert_eq!(
            board_ready(&mut trips, &mut queue, &mut run, 5, 3, 10.0),
            (1, 0)
        );
        assert_eq!(
            board_ready(&mut trips, &mut queue, &mut run, 5, 3, 12.0),
            (1, 1)
        );
        assert_eq!(trips[1].wait, 1.0);
        assert_eq!(
            board_ready(&mut trips, &mut queue, &mut run, 5, 3, 14.0),
            (1, 1)
        );
        assert_eq!(queue, VecDeque::from([3]));
        assert_eq!(trips[3].status, ST_WAITING);
        assert_eq!(run.max_load, 3);
    }
}
