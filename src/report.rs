use crate::{
    Environment,
    statistics::{drift, median, median_interval},
};
use std::fmt;

/// The fewest rounds that give a useful interval.
pub const LEAST_ROUNDS: usize = 20;

/// The result of a comparison. Printing it gives a table.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Report {
    /// What was compared.
    pub name: String,
    /// What the numbers are, such as `time per operation`.
    pub metric: String,
    /// The arms, in the order in which they were added. The first one is the
    /// baseline.
    pub arms: Vec<Arm>,
    /// How different the baseline looked from itself, as a proportion: 0.02 is 2%.
    /// Smaller differences between arms mean nothing.
    pub noise: f64,
    /// How many times each arm was measured.
    pub rounds: usize,
    /// How many operations each measurement had.
    pub operations: usize,
    /// What the inputs and the order of the arms came from.
    pub seed: u64,
    /// Reasons to distrust the result.
    pub warnings: Vec<String>,
    /// Where it was measured.
    pub environment: Environment,
}

/// One of the alternatives that were compared.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Arm {
    /// The name it was given.
    pub name: String,
    /// The median over the rounds, in nanoseconds.
    pub nanoseconds: f64,
    /// Its time divided by that of the baseline: 2 is twice as slow.
    pub ratio: f64,
    /// The lowest ratio compatible with the data.
    pub ratio_low: f64,
    /// The highest ratio compatible with the data.
    pub ratio_high: f64,
    /// What can be concluded.
    pub verdict: Verdict,
    /// How many operations failed.
    pub errors: u64,
    /// The latency of all its requests, in a load test.
    pub latency: Option<Latency>,
}

/// Latencies in nanoseconds, from the moment that each request was due.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
#[allow(missing_docs)]
pub struct Latency {
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub p999: f64,
    pub max: f64,
}

/// What can be said about an arm, against the baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub enum Verdict {
    /// It is what the others are compared with.
    Baseline,
    /// It is faster: the whole interval is below 1, and the ratio is beyond the noise and
    /// the margin. The real difference can be smaller than the margin, unless the whole
    /// interval is beyond it.
    Faster,
    /// It is slower: the whole interval is above 1, and the ratio is beyond the noise and
    /// the margin. The real difference can be smaller than the margin, unless the whole
    /// interval is beyond it.
    Slower,
    /// If there is a difference, it is smaller than the margin.
    Equivalent,
    /// The data does not support any of the above.
    Inconclusive,
    /// Some of its operations failed, so its times are not comparable.
    Failed,
}

/// What was measured.
pub struct Samples {
    /// Nanoseconds, by arm and round.
    pub arms: Vec<Vec<f64>>,
    /// The baseline, measured again as if it were another arm.
    pub control: Vec<f64>,
    pub errors: Vec<u64>,
    pub latencies: Vec<Option<Latency>>,
}

impl Report {
    /// Analyses times measured by other means, such as those of another language or
    /// of a server in production.
    ///
    /// The first arm is the baseline. `control` is the baseline measured once more in
    /// every round. The measurements of a round must have been taken one after the
    /// other, in random order.
    ///
    /// ```
    /// use evenbench::{Report, Verdict};
    ///
    /// let old: Vec<f64> = (0..40).map(|i| 100.0 + f64::from(i % 5)).collect();
    /// let again: Vec<f64> = (0..40).map(|i| 100.0 + f64::from(i % 3)).collect();
    /// let new = old.iter().map(|t| t * 0.8).collect();
    ///
    /// let arms = vec![("old".into(), old), ("new".into(), new)];
    /// let report = Report::from_samples("checkout", arms, again);
    /// assert_eq!(report.arm("new").unwrap().verdict, Verdict::Faster);
    /// ```
    ///
    /// # Panics
    ///
    /// Panics if there are no arms, if they do not all have the same number of
    /// rounds, if there are fewer than 20, or if a time is not a positive number.
    #[must_use]
    pub fn from_samples(
        name: impl Into<String>,
        arms: Vec<(String, Vec<f64>)>,
        control: Vec<f64>,
    ) -> Self {
        let (names, arms): (Vec<_>, Vec<_>) = arms.into_iter().unzip();
        let samples = Samples {
            errors: vec![0; arms.len()],
            latencies: vec![None; arms.len()],
            arms,
            control,
        };
        let mut report = Self::new(name.into(), "time", names, &samples, 0.01);
        // They may come from another machine.
        report
            .warnings
            .retain(|w| w.starts_with("the baseline") || w.contains("rounds"));
        report
    }

    pub(crate) fn new(
        name: String,
        metric: &str,
        names: Vec<String>,
        samples: &Samples,
        margin: f64,
    ) -> Self {
        assert!(!names.is_empty(), "there is nothing to compare");
        let baseline = &samples.arms[0];
        let rounds = baseline.len();
        assert!(
            rounds >= LEAST_ROUNDS,
            "at least {LEAST_ROUNDS} rounds are needed"
        );
        let all = samples.arms.iter().chain([&samples.control]);
        for times in all {
            assert_eq!(times.len(), rounds, "every arm needs the same rounds");
            assert!(
                times.iter().all(|t| t.is_finite() && *t > 0.0),
                "every time must be positive"
            );
        }
        // Rounds are compared one by one, so what slows a whole round down, such as
        // another program or a hot processor, does not count as a difference.
        let ratios = |arm: &[f64]| -> Vec<f64> {
            arm.iter()
                .zip(baseline)
                .map(|(a, b)| (a / b).ln())
                .collect()
        };
        // With many arms, one of them could look different by chance.
        #[allow(clippy::cast_precision_loss)]
        let alpha = 0.05 / (names.len() - 1).max(1) as f64;

        let control = ratios(&samples.control);
        let (low, high) = median_interval(&control, 0.05);
        let noise = low.abs().max(high.abs());
        let environment = Environment::current();
        let mut warnings = environment.warnings();
        let margin = margin.ln_1p();
        if (low > 0.0 || high < 0.0) && noise > margin {
            warnings.push("the baseline looks different from itself; do not trust this".into());
        }

        let arms = names.into_iter().enumerate();
        let arms = arms
            .map(|(i, name)| {
                let ratios = ratios(&samples.arms[i]);
                let ratio = median(&ratios);
                let (low, high) = median_interval(&ratios, alpha);
                let limit = noise.max(margin);
                let verdict = if samples.errors[i] > 0 || samples.errors[0] > 0 {
                    Verdict::Failed
                } else if i == 0 {
                    Verdict::Baseline
                } else if high < 0.0 && ratio < -limit {
                    Verdict::Faster
                } else if low > 0.0 && ratio > limit {
                    Verdict::Slower
                } else if low >= -margin && high <= margin {
                    Verdict::Equivalent
                } else {
                    Verdict::Inconclusive
                };
                if i > 0 && drift(&ratios).abs() > limit {
                    warnings.push(format!(
                        "the result of `{name}` changed over the rounds; repeat the comparison"
                    ));
                }
                Arm {
                    name,
                    nanoseconds: median(&samples.arms[i]),
                    ratio: ratio.exp(),
                    ratio_low: low.exp(),
                    ratio_high: high.exp(),
                    verdict,
                    errors: samples.errors[i],
                    latency: samples.latencies[i],
                }
            })
            .collect();
        Self {
            name,
            metric: metric.into(),
            arms,
            noise: noise.exp_m1(),
            rounds,
            operations: 1,
            seed: 0,
            warnings,
            environment,
        }
    }

    /// Finds an arm by its name.
    #[must_use]
    pub fn arm(&self, name: &str) -> Option<&Arm> {
        self.arms.iter().find(|arm| arm.name == name)
    }

    /// Fails if the data shows that an arm takes more than `limit` times as long as
    /// the baseline. Meant for tests: chance alone rarely makes it fail.
    ///
    /// # Panics
    ///
    /// Panics if the arm is slower than that, does not exist or had errors.
    #[track_caller]
    pub fn assert_at_most(&self, name: &str, limit: f64) {
        let arm = self.arm(name);
        let arm = arm.unwrap_or_else(|| panic!("there is no arm called `{name}`"));
        assert!(arm.verdict != Verdict::Failed, "`{name}` failed\n{self}");
        assert!(
            arm.ratio_low <= limit,
            "`{name}` takes more than {limit} times as long as the baseline\n{self}"
        );
    }
}

/// Such as `12.3 ns` or `4.56 ms`.
fn time(nanoseconds: f64) -> String {
    let (value, unit) = match nanoseconds {
        n if n < 1e3 => (n, "ns"),
        n if n < 1e6 => (n / 1e3, "µs"),
        n if n < 1e9 => (n / 1e6, "ms"),
        n => (n / 1e9, "s"),
    };
    let decimals = if value < 10.0 {
        2
    } else {
        usize::from(value < 100.0)
    };
    format!("{value:.decimals$} {unit}")
}

/// Such as `-12.3%` or `3.40x`.
fn change(ratio: f64) -> String {
    if !ratio.is_finite() || ratio == 0.0 {
        "?".into()
    } else if ratio < 2.0 {
        format!("{:+.1}%", (ratio - 1.0) * 100.0)
    } else {
        format!("{ratio:.2}x")
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let load = self.arms.iter().any(|arm| arm.latency.is_some());
        let mut titles = vec!["ARM", "MEDIAN"];
        if load {
            titles.extend(["P50", "P95", "P99", "P99.9"]);
        }
        titles.extend(["CHANGE", "INTERVAL", "VERDICT"]);
        let mut rows = vec![titles.into_iter().map(String::from).collect::<Vec<_>>()];
        for arm in &self.arms {
            let mut row = vec![arm.name.clone(), time(arm.nanoseconds)];
            if let Some(l) = arm.latency {
                row.extend([l.p50, l.p95, l.p99, l.p999].map(time));
            } else if load {
                row.extend(["", "", "", ""].map(String::from));
            }
            if arm.verdict == Verdict::Baseline {
                row.extend(["", ""].map(String::from));
            } else {
                row.push(change(arm.ratio));
                let (low, high) = (change(arm.ratio_low), change(arm.ratio_high));
                row.push(format!("{low} to {high}"));
            }
            let verdict = format!("{:?}", arm.verdict).to_lowercase();
            row.push(match arm.errors {
                0 => verdict,
                errors => format!("{verdict} ({errors} errors)"),
            });
            rows.push(row);
        }
        writeln!(f, "{}: {}", self.name, self.metric)?;
        let widths: Vec<usize> = (0..rows[0].len())
            .map(|i| rows.iter().map(|r| r[i].chars().count()).max().unwrap_or(0))
            .collect();
        for row in &rows {
            let last = row.len() - 1;
            for (i, (cell, width)) in row.iter().zip(&widths).enumerate() {
                match i {
                    0 => write!(f, "{cell:width$}")?,
                    _ if i == last => write!(f, "  {cell}")?,
                    _ => write!(f, "  {cell:>width$}")?,
                }
            }
            writeln!(f)?;
        }
        write!(
            f,
            "noise {}, {} rounds of {} operations, seed {}, {}, {} threads",
            change(1.0 + self.noise).replace('+', "±"),
            self.rounds,
            self.operations,
            self.seed,
            self.environment.system,
            self.environment.threads,
        )?;
        for warning in &self.warnings {
            write!(f, "\nwarning: {warning}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::cast_precision_loss)]
mod tests {
    use super::*;
    use crate::Rng;

    /// Times with a common disturbance in each round, some spikes, and a slowly
    /// overheating machine.
    fn measure(rng: &mut Rng, factors: &[f64], rounds: usize) -> Vec<Vec<f64>> {
        let mut arms = vec![Vec::new(); factors.len()];
        for round in 0..rounds {
            let common = (1.0 + round as f64 / rounds as f64) * (1.0 + 0.3 * rng.f64());
            for (arm, factor) in arms.iter_mut().zip(factors) {
                let spike = if rng.below(20) == 0 { 5.0 } else { 1.0 };
                arm.push(100.0 * factor * common * spike * (1.0 + 0.04 * rng.f64()));
            }
        }
        arms
    }

    fn judge(rng: &mut Rng, factors: &[f64], rounds: usize) -> Report {
        let mut arms = measure(rng, &[factors, &[1.0]].concat(), rounds);
        let control = arms.pop().unwrap();
        let names = (0..).map(|i: usize| i.to_string());
        Report::from_samples("x", names.zip(arms).collect(), control)
    }

    #[test]
    fn equal_arms_are_almost_never_told_apart() {
        let mut rng = Rng::new(11);
        let wrong = (0..2_000).filter(|_| {
            let report = judge(&mut rng, &[1.0; 4], 40);
            let arms = report.arms.iter();
            arms.filter(|a| matches!(a.verdict, Verdict::Faster | Verdict::Slower))
                .count()
                > 0
        });
        let share = wrong.count() as f64 / 2_000.0;
        assert!(share < 0.05, "{share}");
    }

    #[test]
    fn real_differences_are_found_despite_the_disturbances() {
        let mut rng = Rng::new(12);
        let right = (0..500).filter(|_| {
            let report = judge(&mut rng, &[1.0, 1.05, 0.95], 60);
            report.arms[1].verdict == Verdict::Slower && report.arms[2].verdict == Verdict::Faster
        });
        let share = right.count() as f64 / 500.0;
        assert!(share > 0.95, "{share}");
    }

    #[test]
    fn a_small_difference_is_equivalent_and_a_vague_one_is_not() {
        let steady = |t: f64| {
            (0..100)
                .map(|i| t + f64::from(i % 3) / 1e3)
                .collect::<Vec<_>>()
        };
        let arms = vec![("a".into(), steady(100.0)), ("b".into(), steady(100.2))];
        let report = Report::from_samples("x", arms, steady(100.0));
        assert_eq!(report.arms[1].verdict, Verdict::Equivalent);

        let mut rng = Rng::new(3);
        let mut vague = |t: f64| (0..20).map(|_| t * (1.0 + rng.f64())).collect::<Vec<_>>();
        let arms = vec![("a".into(), vague(100.0)), ("b".into(), vague(103.0))];
        let report = Report::from_samples("x", arms, vague(100.0));
        assert_eq!(report.arms[1].verdict, Verdict::Inconclusive);
    }

    #[test]
    fn a_change_half_way_is_noticed() {
        let mut rng = Rng::new(4);
        let mut arms = measure(&mut rng, &[1.0, 1.0, 1.0], 60);
        for time in &mut arms[1][30..] {
            *time *= 1.5;
        }
        let control = arms.pop().unwrap();
        let names = ["a", "b"].map(String::from).into_iter();
        let samples = Samples {
            arms,
            control,
            errors: vec![0; 2],
            latencies: vec![None; 2],
        };
        let report = Report::new("x".into(), "time", names.collect(), &samples, 0.01);
        assert!(report.warnings.iter().any(|w| w.contains("`b` changed")));
    }

    #[test]
    fn numbers_are_easy_to_read() {
        assert_eq!(time(1.234), "1.23 ns");
        assert_eq!(time(45_678.0), "45.7 µs");
        assert_eq!(time(123_456_789.0), "123 ms");
        assert_eq!(change(1.123), "+12.3%");
        assert_eq!(change(0.9), "-10.0%");
        assert_eq!(change(3.4), "3.40x");
        assert_eq!(change(0.01), "-99.0%");
    }
}
