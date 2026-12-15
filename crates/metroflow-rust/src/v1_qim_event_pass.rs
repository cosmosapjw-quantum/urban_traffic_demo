//! Visible events in a fixed road interval. The closing phase is ordered after all
//! currently visible non-closing events at the same time, then by insertion order.
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub(super) type Heap = BinaryHeap<Reverse<(u64, bool, u64, u8, u32)>>;
type Due = (f64, u8, u32);

fn pop_due(heap: &mut Heap, horizon: f64) -> Option<Due> {
    let Reverse((key, _, _, event, id)) = *heap.peek()?;
    let time = f64::from_bits(key);
    if time > horizon {
        return None;
    }
    heap.pop();
    Some((time, event, id))
}

pub(super) struct EventPass {
    frozen: Option<std::vec::IntoIter<Due>>,
    horizon: f64,
}

impl EventPass {
    pub(super) fn new(heap: &mut Heap, horizon: f64, live: bool) -> Self {
        let frozen = if live {
            None
        } else {
            Some(
                std::iter::from_fn(|| pop_due(heap, horizon))
                    .collect::<Vec<_>>()
                    .into_iter(),
            )
        };
        Self { frozen, horizon }
    }

    pub(super) fn next(&mut self, heap: &mut Heap) -> Option<Due> {
        match &mut self.frozen {
            Some(events) => events.next(),
            None => pop_due(heap, self.horizon),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_rechecks_descendants_before_the_next_closure_and_leaves_future_entries() {
        let t = 1.0_f64.to_bits();
        let mut heap = Heap::from([
            Reverse((t, false, 1, 1, 10)),
            Reverse((t, true, 2, 2, 20)),
            Reverse((t, true, 3, 2, 30)),
            Reverse((2.0_f64.to_bits(), false, 4, 1, 40)),
        ]);
        let mut pass = EventPass::new(&mut heap, 1.5, true);
        assert_eq!(pass.next(&mut heap).unwrap().2, 10);
        heap.push(Reverse((t, false, 5, 1, 50)));
        assert_eq!(pass.next(&mut heap).unwrap().2, 50);
        assert_eq!(pass.next(&mut heap).unwrap().2, 20);
        heap.push(Reverse((t, false, 6, 1, 60)));
        assert_eq!(pass.next(&mut heap).unwrap().2, 60);
        assert_eq!(pass.next(&mut heap).unwrap().2, 30);
        assert!(pass.next(&mut heap).is_none());
        assert_eq!(heap.len(), 1);
    }

    #[test]
    fn frozen_pass_defers_newly_scheduled_work() {
        let t = 1.0_f64.to_bits();
        let mut heap = Heap::from([Reverse((t, false, 1, 1, 10))]);
        let mut pass = EventPass::new(&mut heap, 1.0, false);
        heap.push(Reverse((t, false, 2, 1, 20)));
        assert_eq!(pass.next(&mut heap).unwrap().2, 10);
        assert!(pass.next(&mut heap).is_none());
        assert_eq!(heap.len(), 1);
    }
}
