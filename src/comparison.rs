use crate::{
    Report, Rng,
    environment::Watch,
    report::Samples,
    settings::{Plan, Settings, finish, nanos, order, setters},
};
use std::{
    fmt,
    hint::black_box,
    time::{Duration, Instant},
};

/// Compares functions that do the same work in different ways.
///
/// ```
/// use evenbench::Comparison;
/// use std::collections::{BTreeSet, HashSet};
///
/// let hash: HashSet<u64> = (0..1000).collect();
/// let tree: BTreeSet<u64> = (0..1000).collect();
///
/// let report = Comparison::new("contains", |rng| rng.below(2000))
///     .arm("HashSet", |n| hash.contains(n))
///     .arm("BTreeSet", |n| tree.contains(n))
/// #   .time_limit(std::time::Duration::from_millis(100)).rounds(20)
///     .run();
/// println!("{report}");
/// ```
#[must_use]
pub struct Comparison<'a, I> {
    settings: Settings,
    input: Box<dyn FnMut(&mut Rng) -> I + 'a>,
    names: Vec<String>,
    arms: Vec<Timed<'a, I>>,
    reset: Box<dyn FnMut() + 'a>,
}

/// Measures a whole batch, so that calling through the box costs next to nothing.
type Timed<'a, I> = Box<dyn FnMut(&[I]) -> Duration + 'a>;

impl<'a, I> Comparison<'a, I> {
    /// Starts a comparison. `input` creates what each operation receives. All the
    /// arms get the same inputs, and creating them is not measured.
    pub fn new(name: impl Into<String>, input: impl FnMut(&mut Rng) -> I + 'a) -> Self {
        Self {
            settings: Settings::new(name.into()),
            input: Box::new(input),
            names: Vec::new(),
            arms: Vec::new(),
            reset: Box::new(|| {}),
        }
    }

    /// Adds an alternative. The first one is the baseline of the others.
    ///
    /// What the function returns is dropped within the measured time.
    pub fn arm<O>(mut self, name: impl Into<String>, mut run: impl FnMut(&I) -> O + 'a) -> Self {
        self.names.push(name.into());
        self.arms.push(Box::new(move |inputs| {
            let start = Instant::now();
            for input in inputs {
                black_box(run(black_box(input)));
            }
            start.elapsed()
        }));
        self
    }

    /// Runs before every measurement, without being measured. Use it to leave
    /// everything as it was, so that no arm benefits from the work of another.
    pub fn reset(mut self, reset: impl FnMut() + 'a) -> Self {
        self.reset = Box::new(reset);
        self
    }

    setters!(
        "If they do not fit in the [time limit](Self::time_limit) there are fewer, but never fewer than 20. The default is 100.",
        "The default is 0.01, which is 1%."
    );

    /// The shortest time that a measurement should take. The default is 200
    /// microseconds, much longer than the clock can miss.
    pub fn sample_time(mut self, time: Duration) -> Self {
        self.settings.sample = time;
        self
    }

    /// Approximately how long to measure for. The default is 10 seconds.
    pub fn time_limit(mut self, time: Duration) -> Self {
        self.settings.time = time;
        self
    }

    /// Measures and compares.
    ///
    /// # Panics
    ///
    /// Panics if there are no arms.
    #[must_use]
    pub fn run(mut self) -> Report {
        assert!(!self.arms.is_empty(), "there is nothing to compare");
        let mut rng = Rng::new(self.settings.seed);
        let watch = Watch::start();
        let count = self.arms.len();

        let mut operations = 1;
        let plan = loop {
            let inputs = self.inputs(&mut rng, operations);
            let mut times: Vec<f64> = (0..count).map(|i| self.measure(i, &inputs, 0)).collect();
            times.push(times[0]);
            if Plan::is_enough(&self.settings, operations, &times) {
                break Plan::new(&self.settings, operations, &times);
            }
            operations *= 2;
        };

        let mut arms = vec![Vec::with_capacity(plan.rounds); count + 1];
        for _ in 0..plan.rounds {
            let inputs = self.inputs(&mut rng, plan.warm_up() + plan.operations);
            for i in order(&mut rng, count) {
                let time = self.measure(i % count, &inputs, plan.warm_up());
                #[allow(clippy::cast_precision_loss)]
                arms[i].push(time / plan.operations as f64);
            }
        }
        let samples = Samples {
            control: arms.pop().unwrap_or_default(),
            arms,
            errors: vec![0; count],
            latencies: vec![None; count],
        };
        finish(self.settings, self.names, &samples, plan, &watch)
    }

    fn inputs(&mut self, rng: &mut Rng, count: usize) -> Vec<I> {
        (0..count).map(|_| (self.input)(rng)).collect()
    }

    fn measure(&mut self, arm: usize, inputs: &[I], warm_up: usize) -> f64 {
        let (first, inputs) = inputs.split_at(warm_up);
        (self.reset)();
        (self.arms[arm])(first);
        nanos((self.arms[arm])(inputs))
    }
}

impl<I> fmt::Debug for Comparison<'_, I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Comparison")
            .field("arms", &self.names)
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}
