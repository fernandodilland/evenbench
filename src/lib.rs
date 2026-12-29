//! Fair performance comparisons, with a verdict only when the data supports it.
//!
//! | To compare | Use |
//! |---|---|
//! | Functions, algorithms, data types | [`Comparison`] |
//! | Queries to databases and other asynchronous operations | [`AsyncComparison`] |
//! | Services under a constant load | [`LoadTest`], with the `load` feature |
//! | Times measured by other means | [`Report::from_samples`] |
//!
//! ```
//! use evenbench::Comparison;
//!
//! let report = Comparison::new("sum", |rng| (0..100).map(|_| rng.below(9)).collect::<Vec<_>>())
//!     .arm("iterator", |numbers| numbers.iter().sum::<u64>())
//!     .arm("loop", |numbers| {
//!         let mut sum = 0;
//!         for n in numbers {
//!             sum += n;
//!         }
//!         sum
//!     })
//! #   .time_limit(std::time::Duration::from_millis(100)).rounds(20)
//!     .run();
//! println!("{report}");
//! ```
//!
//! # What makes it fair
//!
//! - **The same work.** Every arm receives the same inputs, created from a seed
//!   outside the measured time.
//! - **The same conditions.** All the arms are measured in every round, in random
//!   order, and compared within it. Whatever slows a whole round down affects them all.
//! - **The same starting point.** Before being measured, each arm warms up, and
//!   [`Comparison::reset`] can undo the work of the previous one.
//! - **A control.** The baseline is measured twice in every round, as if it were two
//!   arms. How different it looks from itself is the noise, and a smaller difference
//!   between arms is not a result.
//! - **Honest statistics.** The intervals make no assumption about the distribution,
//!   and get wider with more arms. The number of rounds is decided beforehand.
//!
//! The method is known as
//! [randomised multiple interleaved trials](https://doi.org/10.1145/3030207.3030229).
//!
//! # What it cannot do
//!
//! It tells which arm is faster with these inputs and on this machine. Whether they
//! resemble your production is up to you. It does not measure memory.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod asynchronous;
mod comparison;
mod environment;
#[cfg(feature = "load")]
mod load;
mod report;
mod rng;
mod settings;
mod statistics;

pub use asynchronous::AsyncComparison;
pub use comparison::Comparison;
pub use environment::Environment;
#[cfg(feature = "load")]
pub use load::LoadTest;
pub use report::{Arm, Latency, Report, Verdict};
pub use rng::Rng;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
