//! The frame limiter's tick arithmetic, copied from
//! `crates/larp-gpu/src/frame.rs` (`next_tick` and the catch-up rule in
//! `wait`) as pure functions of the clock's elapsed time. The real function
//! cannot be called from here: `frame::wait` takes the device's locks and
//! calls into `host`, which starts D3D12.
//!
//! Kept in step by hand: a change to `next_tick` or `wait` there needs the
//! same change here, and the tests below are the cases frame.rs relies on.

/// The next tick after `elapsed_ns` and after `last` (the last tick a wait
/// ended on), and how long until it, as `frame::next_tick` computes them.
/// `first` is the tick number at the clock's start.
pub fn next_tick(first: u64, interval_ns: u128, elapsed_ns: u128, last: u64) -> (u64, u128) {
    let interval_ns = interval_ns.max(1);
    let tick = (first + (elapsed_ns / interval_ns + 1) as u64).max(last + 1);
    let at = u128::from(tick - first) * interval_ns;
    (tick, at.saturating_sub(elapsed_ns))
}

/// A blocking wait for a frame event (time-out longer than the wait, a cap
/// set): `next_tick`, then `frame::wait`'s catch-up: if a tick passed since
/// the last wait ended (the frame took longer than a tick), the wait ends at
/// once, on the tick that passed.
pub fn blocking_wait(first: u64, interval_ns: u128, elapsed_ns: u128, last: u64) -> (u64, u128) {
    let (mut tick, mut wait) = next_tick(first, interval_ns, elapsed_ns, last);
    if tick > last + 1 {
        tick -= 1;
        wait = 0;
    }
    (tick, wait)
}

/// When `tick` is due, in nanoseconds after the clock's start.
pub fn due_ns(first: u64, interval_ns: u128, tick: u64) -> u128 {
    u128::from(tick - first) * interval_ns.max(1)
}

/// The interval of a cap in frames a second, as `frame::paced` makes it.
pub fn interval_ns(fps: u32) -> u128 {
    1_000_000_000 / u128::from(fps.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const I: u128 = 16_666_666;

    #[test]
    fn the_first_wait_is_for_the_first_tick() {
        assert_eq!(blocking_wait(0, I, 0, 0), (1, I));
        assert_eq!(blocking_wait(0, I, 1_000, 0), (1, I - 1_000));
        assert_eq!(due_ns(0, I, 1), I);
    }

    #[test]
    fn a_wait_woken_early_does_not_end_on_the_same_tick_twice() {
        // The wait for tick 1 ended 10 us early; the next is for tick 2.
        let (tick, wait) = blocking_wait(0, I, I - 10_000, 1);
        assert_eq!(tick, 2);
        assert_eq!(wait, I + 10_000);
    }

    #[test]
    fn ticks_are_absolute_so_lateness_does_not_accumulate() {
        // Tick 1 released 3 ms late: tick 2 is still at 2 intervals.
        let (tick, wait) = blocking_wait(0, I, I + 3_000_000, 1);
        assert_eq!(tick, 2);
        assert_eq!(wait, I - 3_000_000);
        assert_eq!(due_ns(0, I, tick), 2 * I);
    }

    #[test]
    fn a_frame_longer_than_a_tick_ends_the_next_wait_at_once_on_the_passed_tick() {
        // Last ended on tick 1; now 2.5 intervals in: tick 2 has passed.
        let (tick, wait) = blocking_wait(0, I, 2 * I + I / 2, 1);
        assert_eq!((tick, wait), (2, 0));
        // next_tick alone would have slept to tick 3.
        assert_eq!(next_tick(0, I, 2 * I + I / 2, 1).0, 3);
        // Many ticks behind: still only one back (frame.rs's rule).
        assert_eq!(blocking_wait(0, I, 10 * I + 1, 1), (10, 0));
    }

    #[test]
    fn ticks_go_on_from_first_after_a_restart() {
        assert_eq!(blocking_wait(40, I, 0, 40), (41, I));
        assert_eq!(due_ns(40, I, 41), I);
    }

    #[test]
    fn the_interval_of_a_cap() {
        assert_eq!(interval_ns(60), 16_666_666);
        assert_eq!(interval_ns(120), 8_333_333);
        assert_eq!(interval_ns(30), 33_333_333);
        assert_eq!(interval_ns(0), 1_000_000_000);
    }
}
