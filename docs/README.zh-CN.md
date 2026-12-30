# evenbench

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · **简体中文**

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![crates.io downloads](https://img.shields.io/crates/d/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![docs.rs](https://img.shields.io/docsrs/evenbench?style=social&logo=docsdotrs)](https://docs.rs/evenbench)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/evenbench/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/evenbench/actions/workflows/ci.yml)
[![Paper](https://img.shields.io/badge/paper-10.5281%2Fzenodo.25807522-blue?style=social&logo=doi)](https://doi.org/10.5281/zenodo.25807522)

对函数、数据类型、数据库和服务进行公平的性能比较，只有数据支持时才给出结论。

```text
search among 4096: time per operation
ARM          MEDIAN  CHANGE        INTERVAL  VERDICT
HashSet     18.3 ns                          baseline
BTreeSet    65.3 ns   3.50x  3.48x to 3.57x  slower
sorted Vec  18.5 ns   +0.2%  -0.5% to +1.6%  inconclusive
noise ±0.4%, 100 rounds of 16384 operations, seed 0, linux x86_64, 4 threads
```

## 用法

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

测量时务必使用 `--release`。

## 它能比较什么

| 比较对象 | 使用 |
|---|---|
| 函数、算法、数据类型 | `Comparison` |
| 数据库查询，支持任意异步运行时 | `AsyncComparison` |
| 以恒定速率接收请求的服务 | `LoadTest` |
| 用其他手段测得的耗时，即使来自另一种语言 | `Report::from_samples` |

```rust,ignore
let report = AsyncComparison::new("session", |rng| format!("session:{}", rng.below(1000)))
    .arm("PostgreSQL", async |key: &String| postgres.get(key).await)
    .arm("Valkey", async |key: &String| valkey.get(key).await)
    .run()
    .await;
```

在测试中，如果数据表明某个候选项的耗时超过第一个候选项的 1.1 倍，`report.assert_at_most("Valkey", 1.1)` 就会失败。

## 它为什么公平

- **相同的工作量**。每个候选项接收相同的输入，这些输入由种子生成，生成过程不计入测量时间。
- **相同的条件**。每一轮都以随机顺序测量所有候选项，并在该轮内部进行比较。任何拖慢整轮的因素都会影响所有候选项。
- **相同的起点**。每个候选项在测量前先预热，`reset` 可以撤销前一个候选项所做的工作。
- **对照组**。基准项还会被当作另一个候选项再测一次。它与自身看起来相差多少，就是噪声的大小。
- **诚实的统计**。95% 区间不对分布做任何假设，并且候选项越多，区间越宽。轮数事先确定。
- **没有隐藏的等待**。`LoadTest` 在每个请求到期时就发送它，即使之前的请求还没有完成，延迟也从那一刻开始计算。
- **发出警告**：当机器繁忙（仅限 Linux）、代码未经优化，或结果随轮次发生变化时。

这种方法称为[随机化多重交错试验（randomised multiple interleaved trials）](https://doi.org/10.1145/3030207.3030229)。

## 它是如何测试的

测试套件模拟带有尖峰、常见干扰以及机器逐渐变慢的测量数据。在超过 2,000 次对四个完全相同的候选项的比较中，报出虚假差异的不到 5%。在超过 500 次差异为 5% 的比较中，超过 95% 找出了全部差异。

## 论文

只要噪声不依赖于测量顺序，区间就成立，其证明以及其他顺序给出虚假差异的频率，见 [Fernando Dilland](https://orcid.org/0009-0009-4639-2082) 的预印本 ["False Differences in Performance Comparisons: Run Order, Paired Intervals and a Control Arm"](https://doi.org/10.5281/zenodo.25807522)（2026 年，英文）。

引用论文或这个 crate 时，请使用 [CITATION.cff](../CITATION.cff)。

## 使用结果之前

- **结果只针对这些输入和这台机器**。请使用与你的实际数据相似的数据。
- **各候选项必须做同样的事**。返回行数更少的查询并不算更快。
- **`Slower` 并不表示慢的幅度超过了 `margin`**。与 `margin` 比较的只是估计值。当真实差异为 1%（即 `margin` 的默认值）时，约有一半的比较会给出 `Slower`。要断言超过了 `margin`，整个区间都必须在它之外。
- **在内存中的位置也有影响**，而对照组显示不出来。在同一函数的副本之间进行的 875 次比较中，有 227 次报出差异，某个副本的耗时最多达到第一个副本的 2.07 倍。
- **种子相同，顺序就会重复**，而默认种子始终是 0。重复比较时，请用 `seed` 更换它。
- **`Inconclusive`（无法定论）也是一种结果**。可以测量更长时间或换一台更空闲的机器，也可以接受这个差异小到无法察觉。
- **它不测量内存**。

## Features

| Feature | 添加的内容 |
|---|---|
| `load` | `LoadTest`，它需要 [Tokio](https://tokio.rs) 运行时 |
| `serde` | 为 `Report` 实现 `Serialize` |

不启用它们时，本 crate 没有任何依赖。

## 最低支持的 Rust 版本

Rust 1.88。

## 参与贡献

欢迎提交 bug 报告、想法和 pull request。请先阅读 [CONTRIBUTING.md](../CONTRIBUTING.md)，有问题请到 [Discussions](https://github.com/fernandodilland/evenbench/discussions) 提问。

## 许可证

[evenbench](https://github.com/fernandodilland/evenbench) 基于 [MIT 许可证](../LICENSE)发布。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland)。
