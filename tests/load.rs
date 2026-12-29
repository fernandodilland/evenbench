//! Latency at a constant rate of requests.
use evenbench::{LoadTest, Rng, Verdict};
use std::{
    convert::Infallible,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::SeqCst},
    },
    time::Duration,
};
use tokio::{sync::Mutex, time::sleep};

const MS: fn(u64) -> Duration = Duration::from_millis;

#[tokio::test(flavor = "multi_thread")]
async fn it_compares_services() {
    let wait = |ms| {
        move |_: u64| async move {
            sleep(MS(ms)).await;
            Ok::<_, Infallible>(())
        }
    };
    let report = LoadTest::new("service", 300.0, Rng::u64)
        .arm("fast", wait(0))
        .arm("slow", wait(20))
        .round_time(MS(100))
        .run()
        .await;
    println!("{report}");
    let slow = report.arm("slow").unwrap();
    assert_eq!(slow.verdict, Verdict::Slower);
    let latency = slow.latency.unwrap();
    assert!((20e6..80e6).contains(&latency.p50), "{latency:?}");
    assert!(latency.p50 <= latency.p99 && latency.p99 <= latency.max);
}

/// A service that attends one request at a time and stops now and then. With a
/// client that waits for each response, a single request would notice each stop.
#[tokio::test(flavor = "multi_thread")]
async fn a_stop_affects_all_the_requests_that_were_due() {
    let service = |stops: bool| {
        let (turn, served) = (Arc::new(Mutex::new(())), Arc::new(AtomicU64::new(0)));
        move |()| {
            let (turn, served) = (Arc::clone(&turn), Arc::clone(&served));
            async move {
                let _turn = turn.lock().await;
                // One of every 100, which is about once per round.
                if stops && served.fetch_add(1, SeqCst) % 100 == 50 {
                    sleep(MS(60)).await;
                }
                Ok::<_, Infallible>(())
            }
        }
    };
    let report = LoadTest::new("stops", 1000.0, |_| ())
        .arm("steady", service(false))
        .arm("stops", service(true))
        .round_time(MS(100))
        .run()
        .await;
    println!("{report}");
    let latency = report.arm("stops").unwrap().latency.unwrap();
    // Far more than 1% of the requests had to wait.
    assert!(latency.p95 > 25e6, "{latency:?}");
    assert_eq!(report.arm("stops").unwrap().verdict, Verdict::Slower);
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_that_never_finish_count_as_errors() {
    let report = LoadTest::new("silence", 200.0, |rng| rng.below(10))
        .arm("answers", |_| async { Ok::<_, Infallible>(()) })
        .arm("silent", |n| async move {
            if n == 0 {
                std::future::pending::<()>().await;
            }
            Ok::<_, Infallible>(())
        })
        .round_time(MS(100))
        .timeout(MS(50))
        .run()
        .await;
    let silent = report.arm("silent").unwrap();
    assert_eq!(silent.verdict, Verdict::Failed);
    assert!(silent.latency.unwrap().max >= 50e6);
}
