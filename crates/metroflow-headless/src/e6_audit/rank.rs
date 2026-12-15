#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed {
    pub run: usize,
    pub pos: usize,
    pub ordinal: usize,
    pub lo: u64,
    pub hi: u64,
}
pub(crate) fn reconstruct(
    path: &[usize],
    d: u64,
    w: u64,
    spans: &[Placed],
    a: &mut [u64; 36],
    b: &mut [u64; 36],
) -> Result<(), String> {
    if path.is_empty() || d > w {
        return Err("invalid route or delivered rank".into());
    }
    let mut visited = 0u64;
    for &edge in path {
        if edge >= 36 || visited & (1 << edge) != 0 {
            return Err("invalid or repeated edge occurrence".into());
        }
        visited |= 1 << edge;
    }
    let mut z = d;
    let mut prev = None;
    for s in spans {
        if s.pos > path.len() || s.lo != z || s.hi <= s.lo || s.hi > w {
            return Err("nonpartition span".into());
        }
        if let Some((p, o)) = prev {
            if p < s.pos || (p == s.pos && o >= s.ordinal) {
                return Err("span order".into());
            }
        }
        prev = Some((s.pos, s.ordinal));
        z = s.hi;
    }
    if z != w {
        return Err("rank total".into());
    }
    let mut q = d;
    let mut i = 0;
    for (k, &edge) in path.iter().enumerate().rev() {
        b[edge] = b[edge].checked_add(q).ok_or("egress overflow")?;
        while i < spans.len() && spans[i].pos == k + 1 {
            q = q
                .checked_add(spans[i].hi - spans[i].lo)
                .ok_or("suffix overflow")?;
            i += 1;
        }
        a[edge] = a[edge].checked_add(q).ok_or("ingress overflow")?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_suffix_witness() {
        let s = [
            Placed {
                run: 0,
                pos: 2,
                ordinal: 0,
                lo: 2,
                hi: 5,
            },
            Placed {
                run: 0,
                pos: 1,
                ordinal: 0,
                lo: 5,
                hi: 7,
            },
            Placed {
                run: 0,
                pos: 0,
                ordinal: 0,
                lo: 7,
                hi: 8,
            },
        ];
        let (mut a, mut b) = ([0; 36], [0; 36]);
        reconstruct(&[4, 9], 2, 8, &s, &mut a, &mut b).unwrap();
        assert_eq!((a[4], b[4], a[9], b[9]), (7, 5, 5, 2));
    }
    #[test]
    fn gap_repeated_path_overflow() {
        let s = [Placed {
            run: 0,
            pos: 1,
            ordinal: 0,
            lo: 2,
            hi: 3,
        }];
        let (mut a, mut b) = ([0; 36], [0; 36]);
        assert!(reconstruct(&[0], 1, 3, &s, &mut a, &mut b).is_err());
        assert!(reconstruct(&[0, 0], 3, 3, &[], &mut a, &mut b).is_err());
        a[0] = u64::MAX;
        assert!(reconstruct(&[0], 1, 1, &[], &mut a, &mut b).is_err());
    }
}
