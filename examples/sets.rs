//! Compares three ways of looking for a number.
//!
//! ```sh
//! cargo run --release --example sets
//! ```
use evenbench::Comparison;
use std::collections::{BTreeSet, HashSet};

fn main() {
    for size in [16, 4096] {
        let sorted: Vec<u64> = (0..size).map(|n| n * 2).collect();
        let hash: HashSet<u64> = sorted.iter().copied().collect();
        let tree: BTreeSet<u64> = sorted.iter().copied().collect();

        let report = Comparison::new(format!("search among {size}"), |rng| rng.below(size * 2))
            .arm("HashSet", |n| hash.contains(n))
            .arm("BTreeSet", |n| tree.contains(n))
            .arm("sorted Vec", |n| sorted.binary_search(n).is_ok())
            .run();
        println!("{report}\n");
    }
}
