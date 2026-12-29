use crate::{
    Latency, Report, Rng,
    environment::Watch,
    report::Samples,
    settings::{Settings, nanos, order, setters},
    statistics::{median, quantile, sorted},
};
use std::{
    fmt,
    future::Future,
    pin::Pin,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};
use tokio::{runtime::Handle, task::JoinHandle, time::timeout};

/// The share of each round that is not measured, while the arm warms up.
const WARM_UP: f64 = 0.1;
/// The system wakes a thread up late, so the rest is waited for actively.
const PRECISION: Duration = Duration::from_millis(1);

/// Compares the latency of services that receive requests at a constant average
/// rate, as they do in production.
///
/// Requests are sent when they are due, whether or not the previous ones have
/// finished, and each latency counts from that moment. If the service stops for a
/// second, the requests of that second are counted too. All the arms receive the same
/// requests at the same intervals.
///
/// ```
/// use evenbench::LoadTest;
/// # use std::{io::Error, time::Duration};
/// # #[derive(Clone)] struct Client;
/// # impl Client { async fn get(&self, _: &str) -> Result<String, Error> { Ok("x".repeat(9)) } }
/// # #[tokio::main] async fn main() {
/// # let (old, new) = (Client, Client);
/// let report = LoadTest::new("search", 2000.0, |rng| rng.text(8))
///     .arm("old", move |text| { let old = old.clone(); async move { old.get(&text).await } })
///     .arm("new", move |text| { let new = new.clone(); async move { new.get(&text).await } })
/// #   .round_time(Duration::from_millis(20)).rounds(20)
///     .run()
///     .await;
/// println!("{report}");
/// # }
/// ```
#[cfg_attr(docsrs, doc(cfg(feature = "load")))]
#[must_use]
pub struct LoadTest<'a, I> {
    settings: Settings,
    rate: f64,
    input: Box<dyn FnMut(&mut Rng) -> I + 'a>,
    names: Vec<String>,
    arms: Vec<Service<I>>,
    round: Duration,
    limit: Duration,
    judged: f64,
}

type Service<I> = Arc<dyn Fn(I) -> Request + Send + Sync>;
/// Whether it worked.
type Request = Pin<Box<dyn Future<Output = bool> + Send>>;

/// The latencies of one round, in nanoseconds.
struct Round {
    latencies: Vec<f64>,
    /// How late the requests were sent.
    lags: Vec<f64>,
    errors: u64,
}

impl<'a, I: Clone + Send + 'static> LoadTest<'a, I> {
    /// Starts a test with a number of requests per second. `input` creates what each
    /// request receives.
    ///
    /// # Panics
    ///
    /// Panics if the rate is not a positive number.
    pub fn new(name: impl Into<String>, rate: f64, input: impl FnMut(&mut Rng) -> I + 'a) -> Self {
        assert!(rate.is_finite() && rate > 0.0, "the rate must be positive");
        let mut settings = Settings::new(name.into());
        settings.rounds = 20;
        settings.margin = 0.05;
        Self {
            settings,
            rate,
            input: Box::new(input),
            names: Vec::new(),
            arms: Vec::new(),
            round: Duration::from_millis(500),
            limit: Duration::from_secs(10),
            judged: 0.95,
        }
    }

    /// Adds an alternative. The first one is the baseline of the others.
    ///
    /// If any of its requests fails, it gets no verdict.
    pub fn arm<O, E, F>(
        mut self,
        name: impl Into<String>,
        run: impl Fn(I) -> F + Send + Sync + 'static,
    ) -> Self
    where
        F: Future<Output = Result<O, E>> + Send + 'static,
    {
        self.names.push(name.into());
        self.arms.push(Arc::new(move |input| {
            let request = run(input);
            Box::pin(async move { request.await.is_ok() })
        }));
        self
    }

    setters!("The default is 20.", "The default is 0.05, which is 5%.");

    /// How long each measurement of an arm lasts. The default is half a second.
    pub fn round_time(mut self, time: Duration) -> Self {
        self.round = time;
        self
    }

    /// How long to wait for a response. After that, the request counts as failed. The
    /// default is 10 seconds.
    pub fn timeout(mut self, limit: Duration) -> Self {
        self.limit = limit;
        self
    }

    /// Which part of the latencies is compared. The default is 0.95: the latency that
    /// 95% of the requests do not exceed.
    ///
    /// # Panics
    ///
    /// Panics unless it is between 0 and 1.
    pub fn judge_by(mut self, quantile: f64) -> Self {
        assert!((0.0..=1.0).contains(&quantile), "it must be 0 to 1");
        self.judged = quantile;
        self
    }

    /// Sends the requests and compares the latencies.
    ///
    /// It takes about the number of rounds, multiplied by the time of a round and by
    /// the number of arms plus one. Meanwhile, a thread is busy sending the requests
    /// on time.
    ///
    /// # Panics
    ///
    /// Panics if there are no arms, if a round is too short to have 10 requests, or if
    /// a request panics. It must be called from a Tokio runtime with its timer enabled.
    pub async fn run(mut self) -> Report {
        assert!(!self.arms.is_empty(), "there is nothing to compare");
        let count = self.arms.len();
        let mut rng = Rng::new(self.settings.seed);
        let watch = Watch::start();
        let mut judged = vec![Vec::new(); count + 1];
        let mut errors = vec![0; count];
        let mut latencies = vec![Vec::new(); count];
        let mut lags = Vec::new();
        let mut requests = 0;
        for _ in 0..self.settings.rounds {
            let schedule = self.schedule(&mut rng);
            requests += schedule.len();
            for i in order(&mut rng, count) {
                let service = Arc::clone(&self.arms[i % count]);
                let round = play(service, schedule.clone(), self.limit).await;
                judged[i].push(quantile(&sorted(&round.latencies), self.judged));
                errors[i % count] += round.errors;
                latencies[i % count].extend(round.latencies);
                lags.extend(round.lags);
            }
        }
        let latencies: Vec<_> = latencies.iter().map(|all| Some(summary(all))).collect();
        let samples = Samples {
            control: judged.pop().unwrap_or_default(),
            arms: judged,
            errors,
            latencies,
        };
        let metric = format!(
            "p{} latency per round, at {} requests per second",
            self.judged * 100.0,
            self.rate
        );
        let settings = self.settings;
        let mut report = Report::new(
            settings.name,
            &metric,
            self.names,
            &samples,
            settings.margin,
        );
        report.operations = requests / report.rounds;
        report.seed = settings.seed;
        report.warnings.extend(watch.finish());
        let lag = quantile(&sorted(&lags), 0.99);
        let fastest = samples.arms.iter().map(|a| median(a));
        if lag > fastest.fold(f64::INFINITY, f64::min) / 10.0 {
            report.warnings.push(format!(
                "1% of the requests were sent {:.0} µs late or more, which is included in \
                 their latency; use a lower rate or another machine",
                lag / 1e3
            ));
        }
        report
    }

    /// When to send each request, and with what. Independent users arrive at random,
    /// which gives intervals with an exponential distribution.
    fn schedule(&mut self, rng: &mut Rng) -> Vec<(Duration, I)> {
        let mut requests = Vec::new();
        let mut at = 0.0;
        loop {
            at -= (1.0 - rng.f64()).ln() / self.rate;
            if at >= self.round.as_secs_f64() {
                break;
            }
            requests.push((Duration::from_secs_f64(at), (self.input)(rng)));
        }
        assert!(
            requests.len() >= 10,
            "a round has too few requests; make it longer"
        );
        requests
    }
}

/// Sends the requests on time and waits for all of them.
#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
async fn play<I: Send + 'static>(
    service: Service<I>,
    schedule: Vec<(Duration, I)>,
    limit: Duration,
) -> Round {
    let warm_up = (schedule.len() as f64 * WARM_UP) as usize;
    let runtime = Handle::current();
    let (sender, requests) = tokio::sync::oneshot::channel();
    // The timers of the runtime are only precise to the millisecond.
    let clock = thread::spawn(move || {
        let start = Instant::now() + 2 * PRECISION;
        let requests: Vec<(f64, JoinHandle<(f64, bool)>)> = schedule
            .into_iter()
            .map(|(after, input)| {
                let due = start + after;
                let left = due.saturating_duration_since(Instant::now());
                thread::sleep(left.saturating_sub(PRECISION));
                while Instant::now() < due {
                    std::hint::spin_loop();
                }
                let lag = nanos(due.elapsed());
                let service = Arc::clone(&service);
                let request = async move {
                    let worked = timeout(limit, service(input)).await.unwrap_or(false);
                    (nanos(due.elapsed()), worked)
                };
                (lag, runtime.spawn(request))
            })
            .collect();
        let _ = sender.send(requests);
    });
    let requests = requests.await.expect("the sender does not panic");
    let _ = clock.join();
    let mut round = Round {
        latencies: Vec::new(),
        lags: Vec::new(),
        errors: 0,
    };
    for (i, (lag, request)) in requests.into_iter().enumerate() {
        let (latency, worked) = request.await.unwrap_or_else(|error| {
            std::panic::resume_unwind(error.into_panic());
        });
        round.errors += u64::from(!worked);
        if i >= warm_up {
            round.latencies.push(latency);
            round.lags.push(lag);
        }
    }
    round
}

fn summary(latencies: &[f64]) -> Latency {
    let sorted = sorted(latencies);
    Latency {
        p50: quantile(&sorted, 0.5),
        p95: quantile(&sorted, 0.95),
        p99: quantile(&sorted, 0.99),
        p999: quantile(&sorted, 0.999),
        max: quantile(&sorted, 1.0),
    }
}

impl<I> fmt::Debug for LoadTest<'_, I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoadTest")
            .field("arms", &self.names)
            .field("rate", &self.rate)
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}
