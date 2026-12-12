//! [`CasUpdate::cas_update`]: an atomic read-modify-write by a closure, for
//! every toolchain the workspace builds with.
//!
//! The standard `fetch_update` is deprecated from Rust 1.100 in favour of
//! `try_update`, which is stable only from 1.95, and the workspace's
//! `rust-version` is 1.88. This is the loop both of them run: load, then
//! `compare_exchange_weak` until the closure's value is stored or the closure
//! says `None`. Same orderings (`set` on success, `fetch` for the loads and on
//! failure), same `Ok(previous)` / `Err(current)`.
//!
//! Not named `update`: from 1.95 the atomics have an inherent `update` of
//! their own (no `Option`, no `Result`), which a method of that name here
//! would be shadowed by.

use std::sync::atomic::{
    AtomicI8, AtomicI16, AtomicI32, AtomicI64, AtomicIsize, AtomicU8, AtomicU16, AtomicU32,
    AtomicU64, AtomicUsize, Ordering,
};

/// See the [module](self).
pub trait CasUpdate {
    type Value: Copy;

    /// Stores `f(current)` unless `f` gives `None`, retrying while another
    /// thread changes the value in between: `Ok` with the value replaced,
    /// or `Err` with the value `f` declined.
    fn cas_update(
        &self,
        set: Ordering,
        fetch: Ordering,
        f: impl FnMut(Self::Value) -> Option<Self::Value>,
    ) -> Result<Self::Value, Self::Value>;
}

macro_rules! cas_update {
    ($($atomic:ty => $value:ty),* $(,)?) => {$(
        impl CasUpdate for $atomic {
            type Value = $value;

            fn cas_update(
                &self,
                set: Ordering,
                fetch: Ordering,
                mut f: impl FnMut($value) -> Option<$value>,
            ) -> Result<$value, $value> {
                let mut prev = self.load(fetch);
                while let Some(next) = f(prev) {
                    match self.compare_exchange_weak(prev, next, set, fetch) {
                        Ok(was) => return Ok(was),
                        Err(now) => prev = now,
                    }
                }
                Err(prev)
            }
        }
    )*};
}

cas_update!(
    AtomicU8 => u8, AtomicU16 => u16, AtomicU32 => u32, AtomicU64 => u64, AtomicUsize => usize,
    AtomicI8 => i8, AtomicI16 => i16, AtomicI32 => i32, AtomicI64 => i64, AtomicIsize => isize,
);

#[cfg(test)]
mod tests {
    use super::CasUpdate;
    use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};

    #[test]
    fn stores_the_closures_value_and_answers_the_one_replaced() {
        let a = AtomicU32::new(2);
        assert_eq!(a.cas_update(Relaxed, Relaxed, |n| n.checked_sub(1)), Ok(2));
        assert_eq!(a.load(Relaxed), 1);
        assert_eq!(a.cas_update(Relaxed, Relaxed, |n| n.checked_sub(1)), Ok(1));
        // Declined: nothing is stored, and the value declined is answered.
        assert_eq!(a.cas_update(Relaxed, Relaxed, |n| n.checked_sub(1)), Err(0));
        assert_eq!(a.load(Relaxed), 0);
        let b = AtomicI32::new(-7);
        assert_eq!(
            b.cas_update(Relaxed, Relaxed, |n| Some(n.clamp(-3, 3))),
            Ok(-7)
        );
        assert_eq!(b.load(Relaxed), -3);
    }

    #[test]
    fn no_update_is_lost_between_threads() {
        // Each thread's every increment lands once: the total is exact
        // whatever the interleaving (no timing in the assertion).
        let a = AtomicU64::new(0);
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    for _ in 0..10_000 {
                        assert!(a.cas_update(Relaxed, Relaxed, |n| Some(n + 1)).is_ok());
                    }
                });
            }
        });
        assert_eq!(a.load(Relaxed), 80_000);
    }
}
