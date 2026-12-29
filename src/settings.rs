use crate::{
    Report, Rng,
    environment::Watch,
    report::{LEAST_ROUNDS, Samples},
};
use std::time::Duration;

/// The shortest batch worth measuring, whatever the time limit.
const LEAST_SAMPLE: f64 = 20_000.0;
const MOST_OPERATIONS: usize = 1 << 20;

#[derive(Debug, Clone)]
pub struct Settings {
    pub name: String,
    pub rounds: usize,
    pub seed: u64,
    pub margin: f64,
    pub sample: Duration,
    pub time: Duration,
}

impl Settings {
    pub fn new(name: String) -> Self {
        Self {
            name,
            rounds: 100,
            seed: 0,
            margin: 0.01,
            sample: Duration::from_micros(200),
            time: Duration::from_secs(10),
        }
    }
}

/// How much to measure. Decided before starting: stopping when the result looks
/// good would bias it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub operations: usize,
    pub rounds: usize,
}

impl Plan {
    /// Whether the batches are long enough for the clock, or cannot grow more.
    pub fn is_enough(settings: &Settings, operations: usize, nanoseconds: &[f64]) -> bool {
        let fastest = nanoseconds.iter().copied().fold(f64::INFINITY, f64::min);
        let total: f64 = nanoseconds.iter().sum();
        fastest >= nanos(settings.sample)
            || operations >= MOST_OPERATIONS
            // Making it longer would not fit in the time.
            || total * 1e1 >= nanos(settings.time)
    }

    /// From the time that a batch took in each arm, the control included.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    pub fn new(settings: &Settings, mut operations: usize, nanoseconds: &[f64]) -> Self {
        let mut fastest = nanoseconds.iter().copied().fold(f64::INFINITY, f64::min);
        // A tenth more, for the warm-up.
        let mut round = nanoseconds.iter().sum::<f64>() * 1.1;
        let time = nanos(settings.time);
        while operations > 1
            && fastest / 2.0 >= LEAST_SAMPLE
            && round * settings.rounds as f64 > time
        {
            operations /= 2;
            fastest /= 2.0;
            round /= 2.0;
        }
        let fit = (time / round) as usize;
        Self {
            operations,
            rounds: settings.rounds.min(fit).max(LEAST_ROUNDS),
        }
    }

    /// How many operations each arm does before being measured, to have its own data
    /// in the caches instead of that of the previous arm.
    pub fn warm_up(self) -> usize {
        self.operations.div_ceil(10)
    }
}

/// The order of a round, where the last one is the control.
pub fn order(rng: &mut Rng, arms: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..=arms).collect();
    rng.shuffle(&mut order);
    order
}

pub fn nanos(duration: Duration) -> f64 {
    // Never zero: a clock may not notice something very short.
    (duration.as_secs_f64() * 1e9).max(1.0)
}

pub fn finish(
    settings: Settings,
    names: Vec<String>,
    samples: &Samples,
    plan: Plan,
    watch: &Watch,
) -> Report {
    let metric = "time per operation";
    let mut report = Report::new(settings.name, metric, names, samples, settings.margin);
    report.operations = plan.operations;
    report.seed = settings.seed;
    report.warnings.extend(watch.finish());
    report
}

macro_rules! setters {
    ($rounds:literal, $margin:literal) => {
        #[doc = concat!("How many times to measure each arm. ", $rounds)]
        ///
        /// # Panics
        ///
        /// Panics if there are fewer than 20.
        pub fn rounds(mut self, rounds: usize) -> Self {
            assert!(rounds >= 20, "at least 20 rounds are needed");
            self.settings.rounds = rounds;
            self
        }

        /// What the inputs and the order of the arms depend on. The default is 0.
        pub fn seed(mut self, seed: u64) -> Self {
            self.settings.seed = seed;
            self
        }

        #[doc = concat!("The smallest difference that matters to you, as a proportion. ", $margin)]
        ///
        /// # Panics
        ///
        /// Panics if it is negative or not a number.
        pub fn margin(mut self, margin: f64) -> Self {
            assert!(margin >= 0.0, "the margin cannot be negative");
            self.settings.margin = margin;
            self
        }
    };
}
pub(crate) use setters;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plan_fits_in_the_time() {
        let settings = Settings::new(String::new());
        // Two arms and a control of 200 µs: 66 ms in total.
        let plan = Plan::new(&settings, 1000, &[2e5; 3]);
        assert_eq!((plan.operations, plan.rounds), (1000, 100));
        // One of them is a thousand times slower, so batches get smaller first.
        let plan = Plan::new(&settings, 1000, &[2e5, 2e8, 2e5]);
        assert_eq!((plan.operations, plan.rounds), (250, 100));
        let plan = Plan::new(&settings, 1, &[1e9; 3]);
        assert_eq!((plan.operations, plan.rounds), (1, 20));
        assert_eq!(plan.warm_up(), 1);
    }
}
