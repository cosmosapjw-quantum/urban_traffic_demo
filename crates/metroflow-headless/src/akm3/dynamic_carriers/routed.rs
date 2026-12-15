//! K08: conservative, full-span boundary guard for K07 route consumers.
use super::*;
fn full_span(span: Span, rank: u64, delivered: u64) -> bool {
    span.lo == 0 && span.hi == rank && delivered == 0
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_partial_span_cannot_change_the_route() {
        let rank = 7680;
        assert!(full_span(
            Span {
                owner: 0,
                lo: 0,
                hi: rank
            },
            rank,
            0
        ));
        assert!(!full_span(
            Span {
                owner: 0,
                lo: 0,
                hi: rank - 1
            },
            rank,
            0
        ));
        assert!(!full_span(
            Span {
                owner: 0,
                lo: 1,
                hi: rank
            },
            rank,
            0
        ));
        assert!(!full_span(
            Span {
                owner: 0,
                lo: 0,
                hi: rank
            },
            rank,
            1
        ));
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LinkPassage {
    pub run: usize,
    pub edge: usize,
    pub entered: u64,
    pub exited: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RouteChange {
    pub run: usize,
    pub edge: usize,
    pub tick: u64,
    pub old: Vec<usize>,
    pub new: Vec<usize>,
    pub whole_rank: u64,
}
/// A policy receives only committed tail-passage events and certified whole-span boundaries.
pub trait PassagePolicy {
    fn observe(&mut self, input: &Input, passage: &LinkPassage) -> Result<()>;
    fn choose(
        &mut self,
        input: &Input,
        run: usize,
        edge: usize,
        tick: u64,
        current: &[usize],
    ) -> Result<Option<Vec<usize>>>;
}
fn legal(input: &Input, run: usize, path: &[usize], turns: &BTreeSet<(usize, usize)>) -> bool {
    let r = &input.trips[run];
    if path.is_empty() || path.iter().any(|&e| e >= input.edges.len()) {
        return false;
    }
    let mut nodes = BTreeSet::new();
    nodes.insert(r.from);
    if input.edges[path[0]].from != r.from || input.edges[*path.last().unwrap()].to != r.to {
        return false;
    }
    for &e in path {
        if !nodes.insert(input.edges[e].to) {
            return false;
        }
    }
    path.windows(2).all(|ab| {
        input.edges[ab[0]].to == input.edges[ab[1]].from && turns.contains(&(ab[0], ab[1]))
    })
}
#[derive(Debug, Default, Serialize)]
pub struct RoutedAudit {
    pub partial_consider: u64,
    pub whole_consider: u64,
    pub repeat_whole: u64,
    pub policy_calls: u64,
    pub skipped_steps: u64,
}
pub(super) struct Session<'a> {
    audit: RoutedAudit,
    pub(super) paths: Vec<Vec<usize>>,
    turns: &'a BTreeSet<(usize, usize)>,
    policy: &'a mut dyn PassagePolicy,
    seen: BTreeSet<(usize, usize)>,
    entries: BTreeMap<(usize, usize), u64>,
    pub(super) passages: Vec<LinkPassage>,
    pub(super) changes: Vec<RouteChange>,
    published: usize,
}
impl Session<'_> {
    pub(super) fn consider(
        &mut self,
        input: &Input,
        p: Span,
        edge: usize,
        t: u64,
        delivered: u64,
    ) -> Result<()> {
        let rank = input.trips[p.owner].class.rank();
        if !full_span(p, rank, delivered) {
            self.audit.partial_consider += 1;
            return Ok(());
        }
        self.audit.whole_consider += 1;
        if !self.seen.insert((p.owner, edge)) {
            self.audit.repeat_whole += 1;
            return Ok(());
        }
        let old = &self.paths[p.owner];
        let pos = old
            .iter()
            .position(|&i| i == edge)
            .ok_or("unknown boundary")?;
        if pos + 1 == old.len() {
            return Ok(());
        }
        self.audit.policy_calls += 1;
        if let Some(new) = self.policy.choose(input, p.owner, edge, t, old)? {
            if new.len() <= pos
                || new[..=pos] != old[..=pos]
                || !legal(input, p.owner, &new, self.turns)
            {
                return Err("illegal replacement of committed route prefix or suffix".into());
            }
            if new != *old {
                self.changes.push(RouteChange {
                    run: p.owner,
                    edge,
                    tick: t,
                    old: old.clone(),
                    new: new.clone(),
                    whole_rank: rank,
                });
                self.paths[p.owner] = new;
            }
        }
        Ok(())
    }
    pub(super) fn enter(&mut self, input: &Input, p: Span, edge: usize, end: u64) -> Result<()> {
        if p.hi == input.trips[p.owner].class.rank()
            && self.entries.insert((p.owner, edge), end).is_some()
        {
            return Err("tail admitted twice".into());
        }
        Ok(())
    }
    pub(super) fn exit(&mut self, input: &Input, p: Span, edge: usize, end: u64) -> Result<()> {
        if p.hi == input.trips[p.owner].class.rank() {
            let entered = self
                .entries
                .remove(&(p.owner, edge))
                .ok_or("tail exit without tail entry")?;
            if entered >= end {
                return Err("nonpositive actual tail time".into());
            }
            self.passages.push(LinkPassage {
                run: p.owner,
                edge,
                entered,
                exited: end,
            });
        }
        Ok(())
    }
    pub(super) fn publish(&mut self, input: &Input) -> Result<()> {
        for p in &self.passages[self.published..] {
            self.policy.observe(input, p)?;
        }
        self.published = self.passages.len();
        Ok(())
    }
}
#[derive(Debug, Serialize)]
pub struct RoutedRun {
    pub input: Input,
    pub final_input: Input,
    pub physical: Physical,
    pub work: Work,
    pub passages: Vec<LinkPassage>,
    pub changes: Vec<RouteChange>,
    pub unfinished_tail_entries: usize,
    pub quiescent: bool,
    pub wall_s: f64,
}
/// Execute the actual K07 road and manifest transition with an optional boundary consumer.
/// Only routes, never occupant or payload identities, may be modified by this consumer.
pub fn execute_routed(
    input: &Input,
    turns: &BTreeSet<(usize, usize)>,
    policy: &mut dyn PassagePolicy,
) -> Result<RoutedRun> {
    Ok(execute_routed_inner(input, turns, policy, false)?.0)
}
/// Same K07 transition with exact manifest indexing and empty-ring advances.
pub fn execute_routed_indexed(
    input: &Input,
    turns: &BTreeSet<(usize, usize)>,
    policy: &mut dyn PassagePolicy,
) -> Result<(RoutedRun, RoutedAudit)> {
    execute_routed_inner(input, turns, policy, true)
}
fn execute_routed_inner(
    input: &Input,
    turns: &BTreeSet<(usize, usize)>,
    policy: &mut dyn PassagePolicy,
    indexed: bool,
) -> Result<(RoutedRun, RoutedAudit)> {
    let begin = Instant::now();
    input.check()?;
    if input.weighted.is_some() {
        return Err("weighted policy rerouting not registered".into());
    }
    for (i, r) in input.trips.iter().enumerate() {
        if !legal(input, i, &r.path, turns) {
            return Err("illegal initial route".into());
        }
    }
    let mut state = State::new(input)?;
    let calendar = order(input);
    let mut scratch = Scratch::new(input.edges.len());
    let mut work = Work::default();
    if indexed {
        scratch.manifest = Some(manifest_index::ManifestIndex::new(input, &state)?);
        scratch.fused_budgets = true;
    }
    let mut session = Session {
        audit: RoutedAudit::default(),
        paths: input.trips.iter().map(|r| r.path.clone()).collect(),
        turns,
        policy,
        seen: BTreeSet::new(),
        entries: BTreeMap::new(),
        passages: vec![],
        changes: vec![],
        published: 0,
    };
    while state.tick < input.horizon {
        if indexed
            && state.queues.iter().all(|q| q.is_empty())
            && state.pending.iter().all(|q| q.is_empty())
            && state.runs.iter().all(|r| r.status != RunStatus::Active)
        {
            let mut next = input.horizon;
            if let Some(&r) = calendar.get(state.cursor) {
                next = next.min(input.trips[r].depart);
            }
            if let Some((&due, _)) = scratch.manifest.as_ref().unwrap().due.first_key_value() {
                next = next.min(due);
            }
            if next > state.tick && next % input.step == 0 && (next - state.tick) / input.step >= 8
            {
                let n = (next - state.tick) / input.step;
                for d in &mut state.ds {
                    d.advance_empty(n as usize)?;
                }
                state.tick = next;
                work.steps += n;
                session.audit.skipped_steps += n;
                continue;
            }
        }
        state.step_inner(
            input,
            &calendar,
            CalendarMode::Indexed,
            &mut scratch,
            &mut work,
            Some(&mut session),
            &[],
        )?;
    }
    let mut final_input = input.clone();
    for (r, p) in final_input.trips.iter_mut().zip(&session.paths) {
        r.path = p.clone();
    }
    final_input.check()?;
    state.input_sha = sha(&final_input)?;
    if let Some(m) = scratch.manifest.as_mut() {
        state.settle_indexed(&final_input, m)?;
    } else {
        state.settle(&final_input)?;
    }
    let result = physical(&final_input, &state)?;
    if result.active_runs == 0 && !session.entries.is_empty() {
        return Err("drained road retains tail entries".into());
    }
    let quiescent = state
        .ds
        .iter()
        .all(|d| d.occupied() == 0 && d.vacancy().ok() == Some(d.k))
        && state.pending.iter().all(|p| p.is_empty())
        && session.entries.is_empty()
        && result.active_runs == 0;
    let audit = session.audit;
    Ok((
        RoutedRun {
            quiescent,
            input: input.clone(),
            final_input,
            physical: result,
            work,
            passages: session.passages,
            changes: session.changes,
            unfinished_tail_entries: session.entries.len(),
            wall_s: begin.elapsed().as_secs_f64(),
        },
        audit,
    ))
}
#[cfg(test)]
mod routed_tests {
    use super::*;
    struct Fixed;
    impl PassagePolicy for Fixed {
        fn observe(&mut self, _: &Input, _: &LinkPassage) -> Result<()> {
            Ok(())
        }
        fn choose(
            &mut self,
            _: &Input,
            _: usize,
            _: usize,
            _: u64,
            _: &[usize],
        ) -> Result<Option<Vec<usize>>> {
            Ok(None)
        }
    }
    #[test]
    fn observation_only_route_consumer_preserves_physics() {
        let x = small("robust_red", 4).unwrap();
        let turns = x
            .trips
            .iter()
            .flat_map(|r| r.path.windows(2).map(|p| (p[0], p[1])))
            .collect();
        let a = execute(&x, CalendarMode::Indexed, None, None).unwrap();
        let b = execute_routed(&x, &turns, &mut Fixed).unwrap();
        assert_eq!(a.physical, b.physical);
        assert!(b.changes.is_empty() && b.unfinished_tail_entries == 0);
        assert!(b.passages.iter().all(|p| p.entered < p.exited));
        assert_eq!(
            b.passages.len(),
            x.trips.iter().map(|r| r.path.len()).sum::<usize>()
        );
    }
}

#[cfg(test)]
mod adversarial_route_tests {
    use super::*;
    struct Invalid;
    impl PassagePolicy for Invalid {
        fn observe(&mut self, _: &Input, _: &LinkPassage) -> Result<()> {
            Ok(())
        }
        fn choose(
            &mut self,
            _: &Input,
            _: usize,
            _: usize,
            _: u64,
            _: &[usize],
        ) -> Result<Option<Vec<usize>>> {
            Ok(Some(vec![usize::MAX]))
        }
    }
    #[test]
    fn real_routed_kernel_rejects_nonphysical_replacement() {
        let x = small("robust_red", 4).unwrap();
        let turns = x
            .trips
            .iter()
            .flat_map(|r| r.path.windows(2).map(|p| (p[0], p[1])))
            .collect();
        let e = execute_routed(&x, &turns, &mut Invalid).unwrap_err();
        assert!(e.contains("illegal replacement"));
    }
}
