//! Distribution-free statistics: response times are not normally distributed.
use std::cmp::Ordering;

/// The value below which a share of the sorted values lies (nearest rank).
#[cfg(any(feature = "load", test))]
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
pub fn quantile(sorted: &[f64], q: f64) -> f64 {
    let rank = (q * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

pub fn sorted(values: &[f64]) -> Vec<f64> {
    let mut values = values.to_vec();
    values.sort_by(f64::total_cmp);
    values
}

pub fn median(values: &[f64]) -> f64 {
    let values = sorted(values);
    let middle = values.len() / 2;
    if values.len() % 2 == 1 {
        values[middle]
    } else {
        f64::midpoint(values[middle - 1], values[middle])
    }
}

/// An interval that contains the median of the population with a probability of at
/// least `1 - alpha`, whatever the distribution. It is the sign test inverted: the
/// number of values below the median follows a binomial distribution.
pub fn median_interval(values: &[f64], alpha: f64) -> (f64, f64) {
    let values = sorted(values);
    let n = values.len();
    let outside = |k: usize| 2.0 * binomial_half(n, k);
    // The narrowest pair of values that is still wide enough.
    let pairs = 0..n.div_ceil(2);
    match pairs.take_while(|k| outside(*k) <= alpha).last() {
        Some(k) => (values[k], values[n - 1 - k]),
        None => (f64::NEG_INFINITY, f64::INFINITY),
    }
}

/// The probability of at most `k` heads in `n` tosses of a coin.
#[allow(clippy::cast_precision_loss)]
fn binomial_half(n: usize, k: usize) -> f64 {
    let n = n as f64;
    let mut term = -n * std::f64::consts::LN_2;
    let mut sum = term.exp();
    for i in 1..=k {
        let i = i as f64;
        term += ((n - i + 1.0) / i).ln();
        sum += term.exp();
    }
    sum
}

/// How far apart the first and the second half of the values are: the difference of
/// their medians, or zero if it could be due to chance (Mann-Whitney test, p < 0.001).
#[allow(clippy::cast_precision_loss)]
pub fn drift(values: &[f64]) -> f64 {
    let (first, second) = values.split_at(values.len() / 2);
    let mut wins = 0.0;
    for a in first {
        for b in second {
            wins += match a.total_cmp(b) {
                Ordering::Less => 1.0,
                Ordering::Equal => 0.5,
                Ordering::Greater => 0.0,
            };
        }
    }
    let pairs = (first.len() * second.len()) as f64;
    let deviation = (pairs * (values.len() + 1) as f64 / 12.0).sqrt();
    if (wins - pairs / 2.0).abs() < 3.29 * deviation {
        return 0.0;
    }
    median(second) - median(first)
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::Rng;

    #[test]
    fn known_values() {
        let values: Vec<f64> = (1..=20).map(f64::from).collect();
        // From the published tables for 20 values: ranks 6 and 15 at 95%, 4 and 17
        // at 99%.
        assert_eq!(median_interval(&values, 0.05), (6.0, 15.0));
        assert_eq!(median_interval(&values, 0.01), (4.0, 17.0));
        assert_eq!(median_interval(&values[..6], 0.05), (1.0, 6.0));
        assert_eq!(median_interval(&values[..5], 0.05).0, f64::NEG_INFINITY);
        assert_eq!(median(&values), 10.5);
        assert_eq!(quantile(&values, 0.95), 19.0);
        assert_eq!(quantile(&values, 1.0), 20.0);
        assert_eq!(quantile(&values, 0.0), 1.0);
    }

    #[test]
    fn the_interval_covers_the_median() {
        let mut rng = Rng::new(5);
        for n in [20, 41, 100] {
            // Very skewed values, whose median is the logarithm of 2.
            let covered = (0..4_000).filter(|_| {
                let values: Vec<f64> = (0..n).map(|_| -(1.0 - rng.f64()).ln()).collect();
                let (low, high) = median_interval(&values, 0.05);
                (low..=high).contains(&std::f64::consts::LN_2)
            });
            let share = covered.count() as f64 / 4_000.0;
            assert!((0.94..0.985).contains(&share), "{share} with {n}");
        }
    }

    #[test]
    fn drift_tells_a_trend_from_chance() {
        let mut rng = Rng::new(9);
        let trend: Vec<f64> = (0..100).map(f64::from).collect();
        assert_eq!(drift(&trend), 50.0);
        let mut random = || (0..40).map(|_| rng.f64()).collect::<Vec<_>>();
        let false_alarms = (0..10_000).filter(|_| drift(&random()) != 0.0).count();
        assert!(false_alarms < 25, "{false_alarms}");
        assert_eq!(drift(&[1.0; 20]), 0.0);
    }
}
