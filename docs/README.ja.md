# evenbench

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · **日本語** · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![crates.io downloads](https://img.shields.io/crates/d/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![docs.rs](https://img.shields.io/docsrs/evenbench?style=social&logo=docsdotrs)](https://docs.rs/evenbench)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/evenbench/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/evenbench/actions/workflows/ci.yml)
[![Paper](https://img.shields.io/badge/paper-10.5281%2Fzenodo.25807522-blue?style=social&logo=doi)](https://doi.org/10.5281/zenodo.25807522)

関数、データ型、データベース、サービスのパフォーマンスを公平に比較します。判定を下すのは、データがそれを裏付ける場合だけです。

```text
search among 4096: time per operation
ARM          MEDIAN  CHANGE        INTERVAL  VERDICT
HashSet     18.3 ns                          baseline
BTreeSet    65.3 ns   3.50x  3.48x to 3.57x  slower
sorted Vec  18.5 ns   +0.2%  -0.5% to +1.6%  inconclusive
noise ±0.4%, 100 rounds of 16384 operations, seed 0, linux x86_64, 4 threads
```

## 使い方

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

計測は必ず `--release` を付けて行ってください。

## 比較できるもの

| 比較対象 | 使うもの |
|---|---|
| 関数、アルゴリズム、データ型 | `Comparison` |
| データベースへのクエリ (非同期ランタイムは任意) | `AsyncComparison` |
| 一定のレートでリクエストを受けるサービス | `LoadTest` |
| 別の手段で計測した時間 (別の言語でも可) | `Report::from_samples` |

```rust,ignore
let report = AsyncComparison::new("session", |rng| format!("session:{}", rng.below(1000)))
    .arm("PostgreSQL", async |key: &String| postgres.get(key).await)
    .arm("Valkey", async |key: &String| valkey.get(key).await)
    .run()
    .await;
```

テストでは、`report.assert_at_most("Valkey", 1.1)` は、あるアームの所要時間が最初のアームの 1.1 倍を超えることをデータが示した場合に失敗します。

## 公平性を保つ仕組み

- **同じ作業。** すべてのアームは同じ入力を受け取ります。入力はシードから生成し、その時間は計測に含めません。
- **同じ条件。** すべてのアームを毎ラウンド、ランダムな順序で計測し、そのラウンド内で比較します。ラウンド全体を遅くする要因は、すべてのアームに影響します。
- **同じ開始点。** 各アームは計測前にウォームアップし、`reset` で前のアームが行った処理を元に戻せます。
- **対照。** ベースラインは、別のアームであるかのようにも計測します。自分自身との差がどれだけ出るかが、ノイズです。
- **誠実な統計。** 95% 区間は分布について何も仮定せず、アームが多いほど広くなります。ラウンド数は事前に決定します。
- **隠れた待ち時間がない。** `LoadTest` は、前のリクエストが完了していなくても各リクエストを予定の時刻に送信し、その時刻からレイテンシを計測します。
- **警告。** マシンがビジー状態のとき（Linux のみ）、コードが最適化されていないとき、ラウンドが進むにつれて結果が変化するときに警告します。

この手法は [randomised multiple interleaved trials](https://doi.org/10.1145/3030207.3030229) として知られています。

## テスト方法

テストスイートでは、スパイク、よくある外乱、次第に遅くなるマシンを含む計測をシミュレーションします。同一の 4 つのアームを 2,000 回を超えて比較したところ、誤って差があると判定したのは 5% 未満です。5% の差がある比較を 500 回を超えて行ったところ、95% を超える割合ですべての差を検出しました。

## 論文

順序に依存しないどのようなノイズでも区間が成り立つことの証明と、ほかの順序ではどのくらいの頻度で誤った差が出るかは、[Fernando Dilland](https://orcid.org/0009-0009-4639-2082) のプレプリント ["False Differences in Performance Comparisons: Run Order, Paired Intervals and a Control Arm"](https://doi.org/10.5281/zenodo.25807522)（2026 年、英語）にまとめてあります。

論文またはこのクレートを引用するときは、[CITATION.cff](../CITATION.cff) を使ってください。

## 結果を使う前に

- **結果は、その入力とそのマシンに対するものです。** 実際のデータに近いデータを使ってください。
- **各アームは同じ処理をする必要があります。** 返す行が少ないクエリは、速いとはいえません。
- **`Slower` は、`margin` を超えて遅いという意味ではありません。** `margin` と比べるのは推定値だけです。真の差が `margin` の既定値と同じ 1% のとき、比較の約半数が `Slower` になります。`margin` を超えると主張するには、区間全体がその外側にある必要があります。
- **メモリ上の位置も影響します**が、対照には現れません。同じ関数のコピーどうしを 875 回比較したところ、227 回で差があると判定され、あるコピーは最初のコピーの最大 2.07 倍の時間がかかりました。
- **シードが同じなら順序も繰り返されます。** 既定値は常に 0 です。比較をやり直すときは、`seed` で変更してください。
- **`Inconclusive` も結果の 1 つです。** 計測時間を長くするか、より静かなマシンで計測してください。あるいは、差は気付けないほど小さいと受け入れてください。
- **メモリは計測しません。**

## フィーチャー

| フィーチャー | 追加されるもの |
|---|---|
| `load` | `LoadTest` ([Tokio](https://tokio.rs) ランタイムが必要) |
| `serde` | `Report` の `Serialize` |

これらを有効にしなければ、このクレートに依存クレートはありません。

## サポートする最小の Rust バージョン

Rust 1.88 です。

## コントリビューション

バグ報告、アイデア、プルリクエストを歓迎します。まず [CONTRIBUTING.md](../CONTRIBUTING.md) をお読みください。質問には [Discussions](https://github.com/fernandodilland/evenbench/discussions) をご利用ください。

## ライセンス

[evenbench](https://github.com/fernandodilland/evenbench) は [MIT ライセンス](../LICENSE)の下で公開されています。Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
