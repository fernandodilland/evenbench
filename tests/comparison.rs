//! Comparisons of functions and of asynchronous operations.
use evenbench::{AsyncComparison, Comparison, Rng, Verdict};
use std::{
    cell::{Cell, RefCell},
    convert::Infallible,
    time::{Duration, Instant},
};

fn work(rounds: u64) -> u64 {
    (0..rounds).fold(1, |n, i| std::hint::black_box(n ^ i).wrapping_mul(31))
}

const TIME: Duration = Duration::from_secs(2);

#[test]
fn it_tells_twice_the_work() {
    let report = Comparison::new("work", |rng| 200 + rng.below(10))
        .arm("one", |n| work(*n))
        .arm("two", |n| work(2 * n))
        .arm("half", |n| work(n / 2))
        .time_limit(TIME)
        .run();
    println!("{report}");
    assert_eq!(report.arms[0].verdict, Verdict::Baseline);
    assert_eq!(report.arm("two").unwrap().verdict, Verdict::Slower);
    assert_eq!(report.arm("half").unwrap().verdict, Verdict::Faster);
    assert!((1.6..2.4).contains(&report.arm("two").unwrap().ratio));
    report.assert_at_most("two", 2.5);
}

#[test]
#[should_panic(expected = "`slow` takes more than 1.2 times as long")]
fn a_test_can_require_a_limit() {
    let report = Comparison::new("work", |_| 300)
        .arm("fast", |n| work(*n))
        .arm("slow", |n| work(3 * n))
        .time_limit(TIME)
        .rounds(20)
        .run();
    report.assert_at_most("slow", 1.2);
}

#[test]
fn every_arm_gets_the_same_inputs_after_a_reset() {
    let (first, second) = (RefCell::new(Vec::new()), RefCell::new(Vec::new()));
    let resets = Cell::new(0);
    let report = Comparison::new("inputs", Rng::u64)
        .arm("first", |n| first.borrow_mut().push(*n))
        .arm("second", |n| second.borrow_mut().push(*n))
        .reset(|| resets.set(resets.get() + 1))
        .time_limit(Duration::from_millis(200))
        .sample_time(Duration::from_micros(20))
        .rounds(20)
        .seed(5)
        .run();
    // The baseline is also the control, so it is measured twice.
    let mut first = first.into_inner();
    let mut second = second.into_inner();
    let measured = 20 * (report.operations + report.operations.div_ceil(10));
    assert_eq!(first.len(), second.len() + measured);
    first.sort_unstable();
    first.dedup();
    second.sort_unstable();
    assert_eq!(first, second);
    assert!(resets.get() >= 60);
    assert_eq!(report.seed, 5);
}

#[test]
fn a_slow_arm_does_not_take_forever() {
    let start = Instant::now();
    let report = Comparison::new("sleep", |_| ())
        .arm("short", |()| std::thread::sleep(Duration::from_micros(100)))
        .arm("long", |()| std::thread::sleep(Duration::from_millis(10)))
        .time_limit(Duration::from_millis(500))
        .run();
    assert_eq!(report.operations, 1);
    assert!((20..=50).contains(&report.rounds), "{}", report.rounds);
    assert_eq!(report.arm("long").unwrap().verdict, Verdict::Slower);
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[tokio::test]
async fn asynchronous_operations() {
    let resets = Cell::new(0);
    let wait = async |ms: u64| {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        Ok::<_, Infallible>(ms)
    };
    // Windows can wait up to 16 ms more. With shorter waits, that would be more noise than
    // difference.
    let report = AsyncComparison::new("wait", |rng| rng.below(2))
        .arm("short", async |extra: &u64| wait(20 + extra).await)
        .arm("long", async |extra: &u64| wait(120 + extra).await)
        .reset(|| async { resets.set(resets.get() + 1) })
        .time_limit(Duration::from_millis(500))
        .rounds(20)
        .run()
        .await;
    println!("{report}");
    assert_eq!(report.arm("long").unwrap().verdict, Verdict::Slower);
    assert!(resets.get() >= 60);
}

#[tokio::test]
async fn an_arm_that_fails_gets_no_verdict() {
    let calls = Cell::new(0);
    let report = AsyncComparison::new("query", Rng::u64)
        .arm("works", async |n: &u64| Ok::<_, String>(work(500) ^ n))
        .arm("fails", async |_: &u64| {
            calls.set(calls.get() + 1);
            if calls.get() % 100 == 99 {
                Err("refused".to_owned())
            } else {
                Ok(0)
            }
        })
        .time_limit(Duration::from_millis(300))
        .run()
        .await;
    let fails = report.arm("fails").unwrap();
    assert_eq!(fails.verdict, Verdict::Failed);
    assert!(fails.errors > 0);
    assert!(report.to_string().contains("errors)"));
}
