use crate::{
    Report, Rng,
    environment::Watch,
    report::Samples,
    settings::{Plan, Settings, finish, nanos, order, setters},
};
use std::{
    fmt,
    future::Future,
    hint::black_box,
    marker::PhantomData,
    pin::Pin,
    time::{Duration, Instant},
};

/// Compares asynchronous operations, such as queries to a database, one at a time.
/// It works with any runtime.
///
/// ```
/// use evenbench::AsyncComparison;
/// # use std::io::Error;
/// # struct Client;
/// # impl Client { async fn get(&self, _: &str) -> Result<String, Error> { Ok("x".repeat(9)) } }
/// # #[tokio::main(flavor = "current_thread")] async fn main() {
/// # let (postgres, valkey) = (Client, Client);
/// let report = AsyncComparison::new("session", |rng| format!("session:{}", rng.below(1000)))
///     .arm("PostgreSQL", async |key: &String| postgres.get(key).await)
///     .arm("Valkey", async |key: &String| valkey.get(key).await)
/// #   .time_limit(std::time::Duration::from_millis(100)).rounds(20)
///     .run()
///     .await;
/// println!("{report}");
/// # }
/// ```
#[must_use]
pub struct AsyncComparison<'a, I> {
    settings: Settings,
    input: Box<dyn FnMut(&mut Rng) -> I + 'a>,
    names: Vec<String>,
    arms: Vec<Timed<'a, I>>,
    reset: Reset<'a>,
}

/// Runs a whole batch, so that calling through the box costs next to nothing.
type Timed<'a, I> = Box<dyn Batch<I> + 'a>;
type Reset<'a> = Box<dyn FnMut() -> Local<'a, ()> + 'a>;
type Local<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

trait Batch<I> {
    /// Returns how long it took and how many operations failed.
    fn run<'b>(&'b self, inputs: &'b [I]) -> Local<'b, (Duration, u64)>;
}

struct Operation<F, O, E>(F, PhantomData<fn() -> (O, E)>);

impl<I, O, E, F: AsyncFn(&I) -> Result<O, E>> Batch<I> for Operation<F, O, E> {
    fn run<'b>(&'b self, inputs: &'b [I]) -> Local<'b, (Duration, u64)> {
        Box::pin(async move {
            let mut errors = 0;
            let start = Instant::now();
            for input in inputs {
                errors += u64::from(black_box((self.0)(black_box(input)).await).is_err());
            }
            (start.elapsed(), errors)
        })
    }
}

impl<'a, I> AsyncComparison<'a, I> {
    /// Starts a comparison. `input` creates what each operation receives. All the
    /// arms get the same inputs, and creating them is not measured.
    pub fn new(name: impl Into<String>, input: impl FnMut(&mut Rng) -> I + 'a) -> Self {
        Self {
            settings: Settings::new(name.into()),
            input: Box::new(input),
            names: Vec::new(),
            arms: Vec::new(),
            reset: Box::new(|| Box::pin(async {})),
        }
    }

    /// Adds an alternative. The first one is the baseline of the others.
    ///
    /// If any of its operations fails, it gets no verdict, because failing is often
    /// faster than working.
    pub fn arm<O: 'a, E: 'a>(
        mut self,
        name: impl Into<String>,
        run: impl AsyncFn(&I) -> Result<O, E> + 'a,
    ) -> Self {
        self.names.push(name.into());
        self.arms.push(Box::new(Operation(run, PhantomData)));
        self
    }

    /// Runs before every measurement, without being measured. Use it to leave
    /// everything as it was, for example by emptying a table, so that no arm benefits
    /// from the work of another.
    pub fn reset<F: Future<Output = ()> + 'a>(mut self, mut reset: impl FnMut() -> F + 'a) -> Self {
        self.reset = Box::new(move || Box::pin(reset()));
        self
    }

    setters!(
        "If they do not fit in the [time limit](Self::time_limit) there are fewer, but never fewer than 20. The default is 100.",
        "The default is 0.01, which is 1%."
    );

    /// The shortest time that a measurement should take. The default is 200
    /// microseconds.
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
    pub async fn run(mut self) -> Report {
        assert!(!self.arms.is_empty(), "there is nothing to compare");
        let mut rng = Rng::new(self.settings.seed);
        let watch = Watch::start();
        let count = self.arms.len();

        let mut operations = 1;
        let plan = loop {
            let inputs = self.inputs(&mut rng, operations);
            let mut times = Vec::new();
            for i in 0..count {
                times.push(self.measure(i, &inputs, 0).await.0);
            }
            times.push(times[0]);
            if Plan::is_enough(&self.settings, operations, &times) {
                break Plan::new(&self.settings, operations, &times);
            }
            operations *= 2;
        };

        let mut errors = vec![0; count];
        let mut arms = vec![Vec::with_capacity(plan.rounds); count + 1];
        for _ in 0..plan.rounds {
            let inputs = self.inputs(&mut rng, plan.warm_up() + plan.operations);
            for i in order(&mut rng, count) {
                let (time, failed) = self.measure(i % count, &inputs, plan.warm_up()).await;
                errors[i % count] += failed;
                #[allow(clippy::cast_precision_loss)]
                arms[i].push(time / plan.operations as f64);
            }
        }
        let samples = Samples {
            control: arms.pop().unwrap_or_default(),
            arms,
            errors,
            latencies: vec![None; count],
        };
        finish(self.settings, self.names, &samples, plan, &watch)
    }

    fn inputs(&mut self, rng: &mut Rng, count: usize) -> Vec<I> {
        (0..count).map(|_| (self.input)(rng)).collect()
    }

    async fn measure(&mut self, arm: usize, inputs: &[I], warm_up: usize) -> (f64, u64) {
        let (first, inputs) = inputs.split_at(warm_up);
        (self.reset)().await;
        let (_, early) = self.arms[arm].run(first).await;
        let (time, errors) = self.arms[arm].run(inputs).await;
        (nanos(time), early + errors)
    }
}

impl<I> fmt::Debug for AsyncComparison<'_, I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AsyncComparison")
            .field("arms", &self.names)
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}
