//! Finite-day obligation partition, independent of the transition law.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LegBin {
    Completed,
    ActiveOnboard,
    ActiveEgress,
    PendingFirst,
    PendingTransfer,
    UnreleasedFuture,
    UnreleasedParent,
    UnreleasedAccess,
}
fn classify(p: &Person, z: &PersonState, j: usize, tick: u64) -> Result<LegBin> {
    let l = p.legs.get(j).ok_or("terminal leg index")?;
    if z.completed.len() != z.leg
        || z.leg > p.legs.len()
        || matches!(z.phase, Phase::Done) != (z.leg == p.legs.len())
    {
        return Err("terminal owner phase".into());
    }
    if j < z.leg {
        return Ok(LegBin::Completed);
    }
    if j > z.leg {
        return Ok(if l.release >= tick {
            LegBin::UnreleasedFuture
        } else {
            LegBin::UnreleasedParent
        });
    }
    Ok(match z.phase {
        Phase::On { .. } => LegBin::ActiveOnboard,
        Phase::Egress { .. } => LegBin::ActiveEgress,
        Phase::Waiting { .. } if z.ride > 0 => LegBin::PendingTransfer,
        Phase::Waiting { .. } if l.release >= tick => LegBin::UnreleasedFuture,
        Phase::Waiting { ready } if ready > tick => LegBin::UnreleasedAccess,
        Phase::Waiting { .. } => LegBin::PendingFirst,
        Phase::Done => return Err("terminal done with remaining leg".into()),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn person() -> Person {
        Person {
            id: "owner".into(),
            class: Class::Car,
            q: 11,
            legs: vec![
                Leg {
                    rides: vec![0, 1],
                    release: 10,
                    access_in: 0,
                    access_out: 0,
                    dwell_before: 0,
                },
                Leg {
                    rides: vec![2],
                    release: 30,
                    access_in: 0,
                    access_out: 0,
                    dwell_before: 5,
                },
            ],
        }
    }
    #[test]
    fn waiting_is_not_completion_and_parent_is_not_released() {
        let p = person();
        let mut z = PersonState {
            leg: 0,
            ride: 0,
            phase: Phase::Waiting { ready: 12 },
            completed: vec![],
        };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::PendingFirst);
        assert_eq!(classify(&p, &z, 1, 100).unwrap(), LegBin::UnreleasedParent);
        assert_eq!(classify(&p, &z, 1, 20).unwrap(), LegBin::UnreleasedFuture);
        assert_eq!(classify(&p, &z, 0, 11).unwrap(), LegBin::UnreleasedAccess);
        assert_eq!(classify(&p, &z, 0, 10).unwrap(), LegBin::UnreleasedFuture);
        z.ride = 1;
        z.phase = Phase::Waiting { ready: 110 };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::PendingTransfer);
        z.phase = Phase::On { run: 1 };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::ActiveOnboard);
        z.phase = Phase::Egress { due: 110 };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::ActiveEgress);
        z.leg = 1;
        z.ride = 0;
        z.completed = vec![50];
        z.phase = Phase::Waiting { ready: 55 };
        assert_eq!(classify(&p, &z, 0, 100).unwrap(), LegBin::Completed);
        assert_eq!(classify(&p, &z, 1, 100).unwrap(), LegBin::PendingFirst);
        assert!(classify(&p, &z, 2, 100).is_err());
        z.phase = Phase::Done;
        assert!(classify(&p, &z, 1, 100).is_err());
    }
}
