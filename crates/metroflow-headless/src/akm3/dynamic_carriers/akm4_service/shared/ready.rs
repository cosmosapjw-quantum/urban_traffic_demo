//! AKM4 cycle07: causal dispatch on frozen cycle06 shared service.
//! Reference timetable is order metadata; road physics and owner identity are unchanged.
use super::*;
const ID7: &str = "akm4-ready-dispatch-v0";
fn earliest_clock(vehicle: u64, riders: &[u64], step: u64) -> Option<u64> {
    if step == 0 {
        return None;
    }
    let t = riders.iter().copied().fold(vehicle, u64::max);
    t.div_ceil(step).checked_mul(step)
}
struct Control {
    from: usize,
    lines: Vec<Vec<usize>>,
    fixed: Vec<usize>,
}
impl Control {
    fn new(x: &Input, from: usize) -> Result<Self> {
        x.check()?;
        need(
            from < x.trips.len() && x.trips.len() - from <= 24,
            "controlled suffix",
        )?;
        let fixed: Vec<_> = order(x).into_iter().filter(|&r| r < from).collect();
        let bg: BTreeSet<_> = x.trips[..from].iter().map(|r| r.vehicle).collect();
        let mut lines = BTreeMap::<usize, Vec<usize>>::new();
        for r in order(x).into_iter().filter(|&r| r >= from) {
            let t = &x.trips[r];
            need(
                t.class == Class::Bus && t.enabled && !bg.contains(&t.vehicle),
                "controlled vehicle isolation",
            )?;
            lines.entry(t.vehicle).or_default().push(r);
        }
        let lines: Vec<_> = lines.into_values().collect();
        need(lines.len() <= 12, "controlled fleet cap")?;
        let mut lookup = BTreeMap::new();
        for (l, rs) in lines.iter().enumerate() {
            for (k, &r) in rs.iter().enumerate() {
                lookup.insert(r, (l, k));
            }
            for ab in rs.windows(2) {
                need(
                    x.trips[ab[0]].to == x.trips[ab[1]].from
                        && x.trips[ab[0]].depart < x.trips[ab[1]].depart,
                    "line order",
                )?;
            }
        }
        let mut seats = vec![0u64; x.trips.len() - from];
        for p in &x.people {
            let mut prev = None;
            let mut controlled = false;
            let mut ordinary = false;
            for l in &p.legs {
                for &r in &l.rides {
                    if r < from {
                        ordinary = true;
                        continue;
                    }
                    controlled = true;
                    let pos = lookup[&r];
                    need(
                        p.class == Class::Bus && prev.is_none_or(|(a, b)| a == pos.0 && b < pos.1),
                        "controlled owner precedence",
                    )?;
                    prev = Some(pos);
                    add(&mut seats[r - from], p.q)?;
                }
            }
            need(!(ordinary && controlled), "cross-calendar owner")?;
        }
        need(
            seats
                .iter()
                .enumerate()
                .all(|(j, &q)| q <= x.trips[from + j].seats_q),
            "reserved seats",
        )?;
        Ok(Self { from, lines, fixed })
    }
    fn gate(
        &self,
        x: &Input,
        s: &State,
        idx: &manifest_index::ManifestIndex,
        rs: &[usize],
    ) -> Result<Option<(usize, u64)>> {
        let Some(&r) = rs.iter().find(|&&r| s.runs[r].status != RunStatus::Done) else {
            return Ok(None);
        };
        if s.runs[r].status == RunStatus::Active {
            return Ok(None);
        }
        need(
            s.runs[r].status == RunStatus::Planned,
            "unexpected controlled status",
        )?;
        let v = s.vehicles[x.trips[r].vehicle];
        if v.active.is_some() || v.at != Some(x.trips[r].from) {
            return Ok(None);
        }
        let mut t = v.ready;
        for &i in &idx.riders[r] {
            let z = &s.people[i];
            if let Phase::Waiting { ready } = z.phase {
                if x.people[i]
                    .legs
                    .get(z.leg)
                    .and_then(|l| l.rides.get(z.ride))
                    .copied()
                    != Some(r)
                {
                    return Ok(None);
                }
                t = t.max(ready);
            } else {
                return Ok(None);
            }
        }
        Ok(Some((
            r,
            earliest_clock(t, &[], x.step).ok_or("grid clock overflow")?,
        )))
    }
    fn validate(&self, x: &Input, s: &State) -> Result<()> {
        s.validate_calendar(x, &sha(x)?, self.from)?;
        for rs in &self.lines {
            let mut incomplete = false;
            let mut arrival = None;
            for &r in rs {
                let z = &s.runs[r];
                need(
                    !incomplete || z.status == RunStatus::Planned,
                    "controlled run prefix",
                )?;
                if let Some(d) = z.actual_depart {
                    need(
                        arrival.is_none_or(|a| d >= a + CHANGE),
                        "controlled vehicle turnaround",
                    )?;
                    let assigned = x
                        .people
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.legs.iter().any(|l| l.rides.contains(&r)))
                        .map(|(i, _)| i);
                    need(
                        z.boarded.iter().copied().eq(assigned),
                        "controlled assigned manifest",
                    )?;
                }
                arrival = z.actual_arrival;
                incomplete |= z.status != RunStatus::Done;
            }
        }
        Ok(())
    }
}
fn advance(x: &Input, c: &Control, s: &mut State, end: u64, skip: bool) -> Result<(u64, u64)> {
    need(
        s.tick <= end && end <= x.horizon && end % x.step == 0,
        "advance target",
    )?;
    let mut sc = Scratch::new(x.edges.len());
    sc.manifest = Some(manifest_index::ManifestIndex::new(x, s)?);
    sc.fused_budgets = true;
    let mut work = Work::default();
    let mut executed = 0;
    let mut skipped = 0;
    let start = s.tick;
    let mut ready = Vec::with_capacity(c.lines.len());
    while s.tick < end {
        s.settle_indexed(x, sc.manifest.as_mut().unwrap())?;
        ready.clear();
        let mut next = end;
        for rs in &c.lines {
            if let Some((r, t)) = c.gate(x, s, sc.manifest.as_ref().unwrap(), rs)? {
                if t <= s.tick {
                    ready.push(r)
                } else {
                    next = next.min(t)
                }
            }
        }
        if let Some(&r) = c.fixed.get(s.cursor) {
            next = next.min(x.trips[r].depart);
        }
        if let Some((&due, _)) = sc.manifest.as_ref().unwrap().due.first_key_value() {
            next = next.min(due);
        }
        if skip
            && ready.is_empty()
            && next > s.tick
            && (next - s.tick) / x.step >= 8
            && s.queues.iter().all(|q| q.is_empty())
            && s.pending.iter().all(|q| q.is_empty())
            && s.runs.iter().all(|r| r.status != RunStatus::Active)
        {
            need(next % x.step == 0, "idle target alignment")?;
            let n = (next - s.tick) / x.step;
            for d in &mut s.ds {
                d.advance_empty(n as usize)?;
            }
            s.tick = next;
            work.steps += n;
            skipped += n;
            continue;
        }
        ready.sort_unstable();
        s.step_inner(
            x,
            &c.fixed,
            CalendarMode::Indexed,
            &mut sc,
            &mut work,
            None,
            &ready,
        )?;
        executed += 1;
    }
    need(
        work.steps == executed + skipped && work.steps == (end - start) / x.step,
        "controlled work partition",
    )?;
    Ok((executed, skipped))
}
fn save7(x: &Input, c: &Control, s: &State, path: &Path) -> Result<u64> {
    c.validate(x, s)?;
    let b = serde_json::to_vec(s).map_err(|e| e.to_string())?;
    let e = Envelope {
        schema: format!("{ID7}:{}", c.from),
        input_sha: sha(x)?,
        payload_sha: hash_bytes(&b),
        payload: String::from_utf8(b).map_err(|e| e.to_string())?,
    };
    let raw = serde_json::to_vec(&e).map_err(|e| e.to_string())?;
    need(raw.len() <= 64 * 1024 * 1024, "controlled checkpoint cap")?;
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(&raw)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    Ok(raw.len() as u64)
}
fn load7(x: &Input, c: &Control, path: &Path) -> Result<State> {
    let mut b = vec![];
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    need(b.len() <= 64 * 1024 * 1024, "controlled checkpoint cap")?;
    let e: Envelope = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
    need(
        e.schema == format!("{ID7}:{}", c.from)
            && e.input_sha == sha(x)?
            && e.payload_sha == hash_bytes(e.payload.as_bytes()),
        "controlled checkpoint identity",
    )?;
    let s: State = serde_json::from_str(&e.payload).map_err(|e| e.to_string())?;
    c.validate(x, &s)?;
    let mut replay = State::new(x)?;
    advance(x, c, &mut replay, s.tick, true)?;
    need(replay == s, "controlled checkpoint prefix replay")?;
    Ok(s)
}
fn execute7(
    x: &Input,
    from: usize,
    cut: Option<(&Path, u64)>,
    resume: Option<&Path>,
    skip: bool,
) -> Result<Outcome5> {
    let c = Control::new(x, from)?;
    let mut s = if let Some(p) = resume {
        load7(x, &c, p)?
    } else {
        State::new(x)?
    };
    let mut exec = 0;
    let mut skipped = 0;
    let mut tick = None;
    let mut bytes = None;
    if let Some((p, t)) = cut {
        need(t > s.tick && t < x.horizon && !p.exists(), "cut clock/path")?;
        let (a, b) = advance(x, &c, &mut s, t, skip)?;
        exec += a;
        skipped += b;
        bytes = Some(save7(x, &c, &s, p)?);
        tick = Some(t);
    }
    let (a, b) = advance(x, &c, &mut s, x.horizon, skip)?;
    exec += a;
    skipped += b;
    let mut index = manifest_index::ManifestIndex::new(x, &s)?;
    s.settle_indexed(x, &mut index)?;
    c.validate(x, &s)?;
    let p = physical_verified(x, &s, sha(&s)?)?;
    Ok(Outcome5 {
        physical: p,
        logical_steps: exec + skipped,
        executed_steps: exec,
        skipped_steps: skipped,
        checkpoint_tick: tick,
        checkpoint_bytes: bytes,
    })
}
fn prep(root: &Path, case: &str, stress: bool) -> Result<(Registry, Input, Input)> {
    let (_, reg, _, mut x) = setup6(root, case)?;
    if stress {
        need(case == CASES[2], "stress only Coastal")?;
        let k = reg
            .lines
            .iter()
            .position(|l| l.route.m() == 2)
            .ok_or("no split line")?;
        let id = format!("shared-{k}-out-0");
        let r = x.trips.iter().find(|r| r.id == id).ok_or("stress seed")?;
        x.incidents.push(Incident {
            edge: r.path[0],
            from: 0,
            until: r.depart + 2400 * HZ,
        });
        x.name.push_str(":closure");
    }
    let mut y = x.clone();
    y.name = format!("{ID7}:{case}{}", if stress { ":closure" } else { "" });
    Ok((reg, x, y))
}
fn metrics(x: &Input, a: &Physical, b: &Physical) -> Result<Value> {
    let mut matched = 0u64;
    let mut only = [0u64; 2];
    let mut elapsed = [0u128; 2];
    let mut truncated = [0u128; 2];
    let mut qtot = 0;
    let mut max_improve = 0i64;
    let mut max_worsen = 0i64;
    for (i, p) in x.people.iter().enumerate() {
        if p.class != Class::Bus {
            continue;
        }
        for (k, l) in p.legs.iter().enumerate() {
            let z = [
                a.people[i].completed.get(k).copied(),
                b.people[i].completed.get(k).copied(),
            ];
            add(&mut qtot, p.q)?;
            for j in 0..2 {
                let t = z[j].unwrap_or(x.horizon);
                need(t >= l.release, "elapsed clock")?;
                truncated[j] += (t - l.release) as u128 * p.q as u128;
            }
            match z {
                [Some(t), Some(u)] => {
                    add(&mut matched, p.q)?;
                    elapsed[0] += (t - l.release) as u128 * p.q as u128;
                    elapsed[1] += (u - l.release) as u128 * p.q as u128;
                    let d = u as i64 - t as i64;
                    max_improve = max_improve.max(-d);
                    max_worsen = max_worsen.max(d);
                }
                [Some(_), None] => add(&mut only[0], p.q)?,
                [None, Some(_)] => add(&mut only[1], p.q)?,
                _ => {}
            }
        }
    }
    Ok(
        json!({"selected_leg_q":qtot,"matched_completed_q":matched,"only_fixed_q":only[0],"only_causal_q":only[1],"matched_elapsed_s":elapsed.map(|t|if matched==0{None}else{Some(t as f64/matched as f64/HZ as f64)}),"selected_truncated_elapsed_s":truncated.map(|t|if qtot==0{None}else{Some(t as f64/qtot as f64/HZ as f64)}),"max_matched_improvement_s":max_improve as f64/HZ as f64,"max_matched_worsening_s":max_worsen as f64/HZ as f64}),
    )
}
fn bus_arm7(
    x: &Input,
    source: u64,
    causal: bool,
    cut: Option<(&Path, u64)>,
    resume: Option<&Path>,
) -> Result<Value> {
    let y = if causal {
        execute7(x, 24, cut, resume, true)?
    } else {
        execute5(x, cut, resume)?
    };
    let z = terminal_summary(x, &y, source, 24)?;
    Ok(json!({"input":x,"outcome":y,"summary":z}))
}
fn matrix7(root: &Path) -> Result<Value> {
    let mut rows = vec![];
    for (case, stress) in CASES
        .into_iter()
        .map(|c| (c, false))
        .chain([(CASES[2], true)])
    {
        let (reg, a, b) = prep(root, case, stress)?;
        eprintln!("{case} stress={stress} selected q {}", reg.selected_q);
        let f = execute5(&a, None, None)?;
        let g = execute7(&b, 24, None, None, true)?;
        let m = metrics(&a, &f.physical, &g.physical)?;
        let z = terminal_summary(&a, &f, reg.source_bus_q, 24)?;
        let y = terminal_summary(&b, &g, reg.source_bus_q, 24)?;
        rows.push(json!({"case":case,"stress":stress,"registry":reg,"comparison":m,"fixed":{"input":a,"outcome":f,"summary":z},"causal":{"input":b,"outcome":g,"summary":y}}));
    }
    Ok(
        json!({"schema":"akm4_ready_dispatch_matrix_v0","rule":ID7,"cases":rows,"release_accepted":false}),
    )
}
fn mixed7(root: &Path, which: &str) -> Result<Value> {
    let (reg, a, b) = prep(root, CASES[2], false)?;
    let (base, census) = mixed_base_case(root, CASES[2])?;
    let bg = sha(&base)?;
    let nr = base.trips.len();
    let np = base.people.len();
    let causal = match which {
        "fixed" => false,
        "causal" => true,
        _ => return Err("unknown mixed arm".into()),
    };
    let x = append_service(base, if causal { &b } else { &a })?;
    eprintln!(
        "Coastal mixed {which} background {nr}, car owners {np}, links {}",
        x.edges.len()
    );
    let y = if causal {
        execute7(&x, nr, None, None, true)?
    } else {
        execute5(&x, None, None)?
    };
    let z = terminal_summary(&x, &y, reg.source_bus_q, nr)?;
    let owners:Vec<_>=x.people.iter().zip(&y.physical.people).filter(|(p,_)|p.class==Class::Bus).map(|(p,s)|json!({"id":p.id,"q":p.q,"releases":p.legs.iter().map(|l|l.release).collect::<Vec<_>>(),"completed":s.completed})).collect();
    Ok(
        json!({"schema":"akm4_ready_dispatch_coastal_mixed_v0","arm":which,"background_sha":bg,"background_runs":nr,"background_car_cohorts":np,"census":census,"summary":z,"bus_owners":owners,"scope":"full supported K13 Coastal car/freight and original empty buses; no noncar or LUTI","release_accepted":false}),
    )
}
pub fn command(a: &[String]) -> Result<Value> {
    match a{
 [c,root] if c=="matrix"=>matrix7(Path::new(root)),
 [c,root,case] if c=="plan"=>{let(r,a,b)=prep(Path::new(root),case,false)?;Ok(json!({"registry":r,"fixed":a,"causal":b}))},
 [c,root,arm] if c=="mixed"=>mixed7(Path::new(root),arm),
 [c,root,case,cut,path] if c=="checkpoint"=>{
  let(r,_,b)=prep(Path::new(root),case,false)?;
  let t=cut.parse::<u64>().map_err(|_|"cut integer")?.checked_mul(HZ).ok_or("cut overflow")?;
  bus_arm7(&b,r.source_bus_q,true,Some((Path::new(path),t)),None)
 },
 [c,root,case,path] if c=="resume"=>{let(r,_,b)=prep(Path::new(root),case,false)?;bus_arm7(&b,r.source_bus_q,true,None,Some(Path::new(path)))},
 _=>Err("usage matrix ROOT | plan ROOT CASE | mixed ROOT fixed|causal | checkpoint ROOT CASE CUT_S FILE | resume ROOT CASE FILE".into())
 }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn earliest_gate_includes_all_assigned_and_grid() {
        assert_eq!(earliest_clock(10, &[7, 13], 4), Some(16));
        assert_eq!(earliest_clock(12, &[], 4), Some(12));
        assert_eq!(earliest_clock(0, &[], 0), None);
    }
    #[test]
    fn initial_actual_source_gate_matches_max() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (_, _, x) = prep(&root, CASES[2], false).unwrap();
        let c = Control::new(&x, 24).unwrap();
        let st = State::new(&x).unwrap();
        let idx = manifest_index::ManifestIndex::new(&x, &st).unwrap();
        for rs in &c.lines {
            let (r, t) = c.gate(&x, &st, &idx, rs).unwrap().unwrap();
            assert_eq!(r, rs[0]);
            let want = idx.riders[r]
                .iter()
                .map(|&i| x.people[i].legs[0].release + x.people[i].legs[0].access_in)
                .max()
                .unwrap_or(0);
            assert_eq!(t, want.div_ceil(x.step) * x.step);
        }
    }
    #[test]
    fn exact_empty_jump_prefix() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (_, _, x) = prep(&root, CASES[2], false).unwrap();
        let c = Control::new(&x, 24).unwrap();
        let mut a = State::new(&x).unwrap();
        let mut b = a.clone();
        advance(&x, &c, &mut a, 320, true).unwrap();
        advance(&x, &c, &mut b, 320, false).unwrap();
        assert_eq!(a, b);
    }
}

pub mod source_e2;
