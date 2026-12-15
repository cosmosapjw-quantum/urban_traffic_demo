//! Exact, execution-only memoization of the unchanged Motion::passage call.
//!
//! The caller supplies every physical input read by passage/characteristic:
//! distance, normalized initial speed, target speed, tau, acceleration, braking.
//! Keys and results retain all binary64 bits. A hash collision is a miss unless
//! the complete six-word key agrees. No rounded scalar or road ID is a key.
//!
//! One direct-mapped table per calling thread has exactly 4096 slots. New keys
//! replace a slot; distinct v0 values cannot grow storage. The table is outside
//! every road/engine state, Clone, preview workspace, identity and checkpoint.
//! An unavailable table/TLS borrow or allocation failure uses the original solver.
use std::cell::RefCell;

const SLOTS: usize = 4096;

#[derive(Clone, Copy)]
struct Entry {
    key: [u64; 6],
    result_bits: u64,
    occupied: bool,
}
const EMPTY: Entry = Entry {
    key: [0; 6],
    result_bits: 0,
    occupied: false,
};

struct Cache {
    entries: Vec<Entry>,
    initialized: bool,
}

impl Cache {
    fn new() -> Self {
        Self {
            entries: Vec::new(),
            initialized: false,
        }
    }

    fn initialize(&mut self) -> bool {
        if !self.initialized {
            self.initialized = true;
            if self.entries.try_reserve_exact(SLOTS).is_err() {
                return false;
            }
            // Enforce the advertised retained backing bound even for an
            // allocator/Vec implementation that returns excess logical capacity.
            if self.entries.capacity() != SLOTS {
                self.entries = Vec::new();
                return false;
            }
            self.entries.resize(SLOTS, EMPTY);
        }
        self.entries.len() == SLOTS
    }

    fn get(&mut self, key: [u64; 6]) -> Option<u64> {
        if !self.initialize() {
            return None;
        }
        let entry = self.entries[index(key)];
        (entry.occupied && entry.key == key).then_some(entry.result_bits)
    }

    fn insert(&mut self, key: [u64; 6], result_bits: u64) {
        if self.initialize() {
            self.entries[index(key)] = Entry {
                key,
                result_bits,
                occupied: true,
            };
        }
    }
}

fn index(key: [u64; 6]) -> usize {
    let mut h = 0x9e3779b97f4a7c15_u64;
    for bits in key {
        h ^= bits;
        h = h.wrapping_mul(0xbf58476d1ce4e5b9).rotate_left(27);
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58476d1ce4e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d049bb133111eb);
    h ^= h >> 31;
    (h as usize) & (SLOTS - 1)
}

thread_local! {
    static TABLE: RefCell<Cache> = RefCell::new(Cache::new());
}

/// Preserve the result of the supplied original solver exactly, including
/// signed zero and infinity. Failed solves are never cached. No borrow spans
/// the solver, so reentrant use also degrades safely to ordinary computation.
pub(super) fn exact<E>(
    inputs: [f64; 6],
    original: impl FnOnce() -> Result<f64, E>,
) -> Result<f64, E> {
    #[cfg(test)]
    if DISABLED.with(|x| x.get()) {
        return original();
    }
    let key = inputs.map(f64::to_bits);
    let hit = TABLE
        .try_with(|table| {
            table
                .try_borrow_mut()
                .ok()
                .and_then(|mut cache| cache.get(key))
        })
        .ok()
        .flatten();
    if let Some(bits) = hit {
        return Ok(f64::from_bits(bits));
    }
    let result = original()?;
    let _ = TABLE.try_with(|table| {
        if let Ok(mut cache) = table.try_borrow_mut() {
            cache.insert(key, result.to_bits());
        }
    });
    Ok(result)
}

#[cfg(test)]
thread_local! {
    static DISABLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(super) fn clear_for_test() {
    TABLE.with(|table| *table.borrow_mut() = Cache::new());
}

#[cfg(test)]
pub(super) fn without_cache<T>(run: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            DISABLED.with(|x| x.set(self.0));
        }
    }
    let _restore = Restore(DISABLED.with(|x| x.replace(true)));
    run()
}

#[cfg(test)]
mod tests {
    use super::super::{CoreResult, Motion};
    use super::*;
    use std::collections::BTreeMap;

    fn original(p: [f64; 6]) -> CoreResult<f64> {
        Motion {
            dx: 0.,
            speed: 0.,
            v0: p[1],
            target: p[2],
            tau: p[3],
            accel: p[4],
            brake: p[5],
            latent: BTreeMap::new(),
            initial: BTreeMap::new(),
            hazards: BTreeMap::new(),
        }
        .passage(p[0])
    }

    #[test]
    fn traversal_cache_native_solver_bits_cold_warm_and_adversarial_inputs() {
        clear_for_test();
        let base: [f64; 6] = [100., 0., 13.9, 1.2, 2., 3.];
        let mut cases = vec![
            base,
            [100., 13.9, 13.9, 1.2, 2., 3.],
            [100., 20., 13.9, 1.2, 2., 3.],
            [1., 10., 0., 1., 2., 2.],
            [100., 10., 0., 1., 2., 2.], // finite stopping distance: +infinity
            [0., 0., 13.9, 1.2, 2., 3.],
            [-0., -0., 13.9, 1.2, 2., 3.],
            [100., 0., 0.1, 1000., 0.01, 0.02],
            [100., 0., 100., 1e-6, 10., 10.],
            [1e12, 0., 1e-6, 1., 1., 1.],
            [f64::MIN_POSITIVE, 0., 13.9, 1.2, 2., 3.],
        ];
        for field in 0..6 {
            let mut p = base;
            p[field] = f64::from_bits(p[field].to_bits() + 1);
            cases.push(p);
        }
        for p in cases {
            let expected = original(p).unwrap().to_bits();
            let mut misses = 0;
            for _ in 0..3 {
                let actual = exact(p, || {
                    misses += 1;
                    original(p)
                })
                .unwrap();
                assert_eq!(actual.to_bits(), expected, "inputs {p:?}");
            }
            assert!(misses <= 1, "a repeated complete key was recomputed");
        }
    }

    #[test]
    fn traversal_cache_full_key_collision_replacement_and_fixed_memory() {
        let mut cache = Cache::new();
        let a = [1u64, 2, 3, 4, 5, 6];
        let mut b = a;
        let mut candidate = 7u64;
        loop {
            b[0] = candidate;
            if b != a && index(b) == index(a) {
                break;
            }
            candidate += 1;
            assert!(candidate < 1_000_000, "deterministic collision fixture");
        }
        cache.insert(a, 101);
        assert_eq!(cache.get(a), Some(101));
        assert_eq!(cache.get(b), None, "bucket match is not key equality");
        cache.insert(b, 202);
        assert_eq!(cache.get(b), Some(202));
        assert_eq!(cache.get(a), None);
        for field in 0..6 {
            let mut changed = b;
            changed[field] ^= 1;
            assert_eq!(cache.get(changed), None, "key field {field} omitted");
        }
        for k in 0..(SLOTS * 8) {
            let mut key = a;
            key[1] = k as u64; // many distinct initial speeds
            cache.insert(key, k as u64);
        }
        assert_eq!(cache.entries.len(), SLOTS);
        assert_eq!(cache.entries.capacity(), SLOTS);
        assert!(std::mem::size_of::<Entry>() <= 64);
        assert!(SLOTS * std::mem::size_of::<Entry>() <= 262_144);
        let mut disabled = Cache {
            entries: Vec::new(),
            initialized: true,
        };
        disabled.insert(a, 1);
        assert_eq!(disabled.get(a), None);
        assert_eq!(disabled.entries.capacity(), 0);
    }

    #[test]
    fn traversal_cache_preserves_result_signs_and_does_not_cache_errors() {
        clear_for_test();
        for (i, bits) in [0u64, (-0f64).to_bits(), f64::INFINITY.to_bits()]
            .into_iter()
            .enumerate()
        {
            let key = [i as f64 + 901., 0., 0., 1., 1., 1.];
            let result = exact::<()>(key, || Ok(f64::from_bits(bits))).unwrap();
            assert_eq!(result.to_bits(), bits);
            assert_eq!(
                exact::<()>(key, || panic!("warm entry re-executed"))
                    .unwrap()
                    .to_bits(),
                bits
            );
        }
        let p = [f64::NAN, 0., 10., 1., 1., 1.];
        let mut calls = 0;
        for _ in 0..2 {
            let e = exact(p, || {
                calls += 1;
                original(p)
            })
            .unwrap_err();
            assert_eq!(e.to_string(), original(p).unwrap_err().to_string());
        }
        assert_eq!(calls, 2, "errors must retain original evaluation");
        clear_for_test();
    }

    #[test]
    fn traversal_cache_busy_table_uses_original_solver_without_publishing() {
        clear_for_test();
        let p = [99., 1., 9., 1.1, 2.2, 3.3];
        let expected = original(p).unwrap().to_bits();
        let mut calls = 0;
        TABLE.with(|table| {
            let cache = table.borrow_mut();
            for _ in 0..2 {
                let result = exact(p, || {
                    calls += 1;
                    original(p)
                })
                .unwrap();
                assert_eq!(result.to_bits(), expected);
            }
            assert!(cache.entries.is_empty());
        });
        assert_eq!(calls, 2);
        let result = exact(p, || {
            calls += 1;
            original(p)
        })
        .unwrap();
        assert_eq!(result.to_bits(), expected);
        assert_eq!(calls, 3);
        assert_eq!(
            exact::<()>(p, || panic!("warm cache missed"))
                .unwrap()
                .to_bits(),
            expected
        );
    }

    #[test]
    fn traversal_cache_native_cold_thread_and_disabled_control_match() {
        let p = [128., 7., 13.9, 1.3, 1.7, 2.1];
        let reference = without_cache(|| exact(p, || original(p)))
            .unwrap()
            .to_bits();
        clear_for_test();
        let cold = exact(p, || original(p)).unwrap().to_bits();
        let warm = exact::<()>(p, || panic!("cache missed repeated native input"))
            .unwrap()
            .to_bits();
        let fresh_thread = std::thread::spawn(move || exact(p, || original(p)).unwrap().to_bits())
            .join()
            .unwrap();
        assert_eq!(
            (cold, warm, fresh_thread),
            (reference, reference, reference)
        );
    }
}
