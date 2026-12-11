//! Lateness statistics: percentiles and missed-deadline counts.

/// One cell's lateness summary, nanoseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    pub frames: usize,
    pub p50: i64,
    pub p95: i64,
    pub p99: i64,
    pub p999: i64,
    pub max: i64,
    /// Frames released after the next tick (lateness > interval).
    pub missed: usize,
    pub over_1ms: usize,
    pub over_2ms: usize,
}

/// Nearest-rank percentile of sorted values: the smallest value with at
/// least `q` of the values at or below it. `q` in (0, 1].
pub fn percentile(sorted: &[i64], q: f64) -> i64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (q * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// Summary of per-frame lateness (release minus the tick's due time).
pub fn summarize(lateness: &[i64], interval_ns: i64) -> Summary {
    let mut v = lateness.to_vec();
    v.sort_unstable();
    let over = |t: i64| v.iter().filter(|&&x| x > t).count();
    Summary {
        frames: v.len(),
        p50: percentile(&v, 0.50),
        p95: percentile(&v, 0.95),
        p99: percentile(&v, 0.99),
        p999: percentile(&v, 0.999),
        max: v.last().copied().unwrap_or(0),
        missed: over(interval_ns),
        over_1ms: over(1_000_000),
        over_2ms: over(2_000_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_rank_percentiles() {
        let v: Vec<i64> = (1..=1000).collect();
        assert_eq!(percentile(&v, 0.50), 500);
        assert_eq!(percentile(&v, 0.95), 950);
        assert_eq!(percentile(&v, 0.99), 990);
        assert_eq!(percentile(&v, 0.999), 999);
        assert_eq!(percentile(&v, 1.0), 1000);
        assert_eq!(percentile(&[7], 0.999), 7);
        assert_eq!(percentile(&[], 0.5), 0);
        // Small sets: p99.9 of 10 values is the largest.
        let ten: Vec<i64> = (1..=10).collect();
        assert_eq!(percentile(&ten, 0.999), 10);
        assert_eq!(percentile(&ten, 0.5), 5);
    }

    #[test]
    fn misses_and_thresholds_are_strictly_greater() {
        let interval = 8_333_333;
        let lateness = [
            -500, 0, 1_000_000, 1_000_001, 2_000_000, 2_000_001, 8_333_333, 8_333_334, 50_000_000,
        ];
        let s = summarize(&lateness, interval);
        assert_eq!(s.frames, 9);
        assert_eq!(s.missed, 2, "only lateness past one interval is a miss");
        assert_eq!(s.over_1ms, 6);
        assert_eq!(s.over_2ms, 4);
        assert_eq!(s.max, 50_000_000);
        assert_eq!(s.p50, 2_000_000);
    }

    #[test]
    fn unsorted_input_is_sorted_first() {
        let s = summarize(&[30, 10, 20], 1_000);
        assert_eq!((s.p50, s.max, s.missed), (20, 30, 0));
    }
}
