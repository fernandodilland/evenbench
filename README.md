# evenbench

**English** · [Español](docs/README.es.md) · [Português](docs/README.pt-BR.md) · [Français](docs/README.fr.md) · [Deutsch](docs/README.de.md) · [日本語](docs/README.ja.md) · [简体中文](docs/README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](LICENSE)
[![crates.io version](https://img.shields.io/crates/v/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![crates.io downloads](https://img.shields.io/crates/d/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![docs.rs](https://img.shields.io/docsrs/evenbench?style=social&logo=docsdotrs)](https://docs.rs/evenbench)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/evenbench/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/evenbench/actions/workflows/ci.yml)
[![Paper](https://img.shields.io/badge/paper-10.5281%2Fzenodo.25807522-blue?style=social&logo=doi)](https://doi.org/10.5281/zenodo.25807522)

Fair performance comparisons of functions, data types, databases and services, with
a verdict only when the data supports it.

```text
search among 4096: time per operation
ARM          MEDIAN  CHANGE        INTERVAL  VERDICT
HashSet     18.3 ns                          baseline
BTreeSet    65.3 ns   3.50x  3.48x to 3.57x  slower
sorted Vec  18.5 ns   +0.2%  -0.5% to +1.6%  inconclusive
noise ±0.4%, 100 rounds of 16384 operations, seed 0, linux x86_64, 4 threads
```

## Usage

```sh
cargo add --dev evenbench
```

```rust
use evenbench::Comparison;
use std::collections::{BTreeSet, HashSet};

fn main() {
    let hash: HashSet<u64> = (0..4096).collect();
    let tree: BTreeSet<u64> = (0..4096).collect();

    let report = Comparison::new("search", |rng| rng.below(8192))
        .arm("HashSet", |n| hash.contains(n))
        .arm("BTreeSet", |n| tree.contains(n))
        .run();
    println!("{report}");
}
```

Always measure with `--release`.

## What it can compare

| To compare | Use |
|---|---|
| Functions, algorithms, data types | `Comparison` |
| Queries to databases, with any asynchronous runtime | `AsyncComparison` |
| Services that receive requests at a constant rate | `LoadTest` |
| Times measured by other means, even in another language | `Report::from_samples` |

```rust,ignore
let report = AsyncComparison::new("session", |rng| format!("session:{}", rng.below(1000)))
    .arm("PostgreSQL", async |key: &String| postgres.get(key).await)
    .arm("Valkey", async |key: &String| valkey.get(key).await)
    .run()
    .await;
```

In a test, `report.assert_at_most("Valkey", 1.1)` fails if the data shows that an
arm takes more than 1.1 times as long as the first one.

## What makes it fair

- **The same work.** Every arm receives the same inputs, created from a seed
  outside the measured time.
- **The same conditions.** All the arms are measured in every round, in random
  order, and compared within it. Whatever slows a whole round down affects them all.
- **The same starting point.** Each arm warms up before being measured, and `reset`
  can undo the work of the previous one.
- **A control.** The baseline is also measured as if it were another arm. How
  different it looks from itself is the noise.
- **Honest statistics.** The 95% intervals make no assumption about the
  distribution, and get wider with more arms. The number of rounds is decided
  beforehand.
- **No hidden waiting.** `LoadTest` sends each request when it is due, even if the
  previous ones have not finished, and counts the latency from that moment.
- **Warnings** when the machine is busy (only on Linux), the code is not
  optimised or the result changes over the rounds.

The method is known as
[randomised multiple interleaved trials](https://doi.org/10.1145/3030207.3030229).

## How it is tested

The test suite simulates measurements with spikes, common disturbances and a machine
that gets slower. Over 2,000 comparisons of four identical arms, fewer than 5% give a
false difference. Over 500 comparisons with differences of 5%, more than 95% find
them all.

## Paper

The proof that the intervals hold for any noise that does not depend on the
order, and how often other orders give false differences, are in a preprint by
[Fernando Dilland](https://orcid.org/0009-0009-4639-2082): ["False Differences in Performance Comparisons: Run Order, Paired Intervals and a Control Arm"](https://doi.org/10.5281/zenodo.25807522), 2026.

To cite the paper or this crate, use [CITATION.cff](CITATION.cff).

## Before you use the result

- **It is about these inputs and this machine.** Use data that resembles yours.
- **The arms must do the same.** A query that returns fewer rows is not faster.
- **`Slower` does not mean slower by more than the margin.** Only the estimate
  is compared with it. With a true difference of 1%, the same as the default
  margin, about half of the comparisons say `Slower`. To claim more than the
  margin, the whole interval has to be beyond it.
- **The place in memory also counts**, and the control does not show it. In 875
  comparisons between copies of the same function, 227 gave a difference, and a
  copy took up to 2.07 times as long as the first one.
- **The order is repeated** if the seed is the same, and by default it is always
  0. When you repeat a comparison, change it with `seed`.
- **`Inconclusive` is a result.** Measure for longer or on a quieter machine, or
  accept that the difference is too small to notice.
- **It does not measure memory.**

## Features

| Feature | Adds |
|---|---|
| `load` | `LoadTest`, which needs a [Tokio](https://tokio.rs) runtime |
| `serde` | `Serialize` for `Report` |

Without them the crate has no dependencies.

## Minimum supported Rust version

Rust 1.88.

## Contributing

Bug reports, ideas and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and use
[Discussions](https://github.com/fernandodilland/evenbench/discussions) for questions.

## License

[evenbench](https://github.com/fernandodilland/evenbench) is released under the [MIT license](LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
