# evenbench

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · [Français](README.fr.md) · **Deutsch** · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![crates.io downloads](https://img.shields.io/crates/d/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![docs.rs](https://img.shields.io/docsrs/evenbench?style=social&logo=docsdotrs)](https://docs.rs/evenbench)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/evenbench/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/evenbench/actions/workflows/ci.yml)
[![Paper](https://img.shields.io/badge/paper-10.5281%2Fzenodo.25807522-blue?style=social&logo=doi)](https://doi.org/10.5281/zenodo.25807522)

Faire Performancevergleiche von Funktionen, Datentypen, Datenbanken und Diensten,
mit einem Urteil nur dann, wenn die Daten es stützen.

```text
search among 4096: time per operation
ARM          MEDIAN  CHANGE        INTERVAL  VERDICT
HashSet     18.3 ns                          baseline
BTreeSet    65.3 ns   3.50x  3.48x to 3.57x  slower
sorted Vec  18.5 ns   +0.2%  -0.5% to +1.6%  inconclusive
noise ±0.4%, 100 rounds of 16384 operations, seed 0, linux x86_64, 4 threads
```

## Verwendung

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

Miss immer mit `--release`.

## Was es vergleichen kann

| Zum Vergleichen von | Verwende |
|---|---|
| Funktionen, Algorithmen, Datentypen | `Comparison` |
| Datenbankabfragen, mit beliebiger asynchroner Runtime | `AsyncComparison` |
| Diensten, die Requests mit konstanter Rate erhalten | `LoadTest` |
| Anders gemessenen Zeiten, auch aus einer anderen Sprache | `Report::from_samples` |

```rust,ignore
let report = AsyncComparison::new("session", |rng| format!("session:{}", rng.below(1000)))
    .arm("PostgreSQL", async |key: &String| postgres.get(key).await)
    .arm("Valkey", async |key: &String| valkey.get(key).await)
    .run()
    .await;
```

In einem Test schlägt `report.assert_at_most("Valkey", 1.1)` fehl, wenn die Daten
zeigen, dass ein Arm mehr als 1.1-mal so lange braucht wie der erste.

## Was es fair macht

- **Dieselbe Arbeit.** Jeder Arm erhält dieselben Eingaben, außerhalb der
  gemessenen Zeit aus einem Seed erzeugt.
- **Dieselben Bedingungen.** Alle Arme werden in jeder Runde gemessen, in
  zufälliger Reihenfolge, und innerhalb der Runde verglichen. Was eine ganze
  Runde bremst, trifft sie alle.
- **Derselbe Ausgangspunkt.** Jeder Arm wärmt sich vor der Messung auf, und
  `reset` kann die Arbeit des vorherigen rückgängig machen.
- **Eine Kontrolle.** Die Baseline wird zusätzlich so gemessen, als wäre sie ein
  weiterer Arm. Wie sehr sie sich von sich selbst zu unterscheiden scheint, ist
  das Rauschen.
- **Ehrliche Statistik.** Die 95%-Intervalle machen keine Annahme über die
  Verteilung und werden mit mehr Armen breiter. Die Zahl der Runden wird vorab
  festgelegt.
- **Kein verstecktes Warten.** `LoadTest` sendet jeden Request, wenn er fällig
  ist, auch wenn die vorherigen noch nicht fertig sind, und zählt die Latenz ab
  diesem Moment.
- **Warnungen**, wenn die Maschine ausgelastet ist (nur unter Linux), der Code
  nicht optimiert ist oder sich das Ergebnis über die Runden hinweg verändert.

Die Methode ist als
[randomised multiple interleaved trials](https://doi.org/10.1145/3030207.3030229)
bekannt.

## Wie es getestet wird

Die Testsuite simuliert Messungen mit Ausreißern, gemeinsamen Störungen und einer
Maschine, die langsamer wird. Bei über 2.000 Vergleichen von vier identischen
Armen liefern weniger als 5% einen falschen Unterschied. Bei über 500 Vergleichen
mit Unterschieden von 5% finden mehr als 95% alle.

## Artikel

Der Beweis, dass die Intervalle bei jedem Rauschen gelten, das nicht von der
Reihenfolge abhängt, und wie oft andere Reihenfolgen falsche Unterschiede
liefern, stehen in einem Preprint von
[Fernando Dilland](https://orcid.org/0009-0009-4639-2082): ["False Differences in Performance Comparisons: Run Order, Paired Intervals and a Control Arm"](https://doi.org/10.5281/zenodo.25807522), 2026 (auf Englisch).

Um den Artikel oder dieses Crate zu zitieren, verwende [CITATION.cff](../CITATION.cff).

## Bevor du das Ergebnis verwendest

- **Es gilt für diese Eingaben und diese Maschine.** Verwende Daten, die deinen
  ähneln.
- **Die Arme müssen dasselbe tun.** Eine Abfrage, die weniger Zeilen liefert, ist
  nicht schneller.
- **`Slower` heißt nicht, dass der Unterschied größer als `margin` ist.** Nur
  der Schätzwert wird damit verglichen. Bei einem wahren Unterschied von 1%, dem
  voreingestellten Wert von `margin`, sagt etwa die Hälfte der Vergleiche
  `Slower`. Damit der Unterschied sicher größer ist, muss das ganze Intervall
  jenseits von `margin` liegen.
- **Auch der Platz im Speicher zählt**, und die Kontrolle zeigt das nicht. Bei
  875 Vergleichen zwischen Kopien derselben Funktion ergaben 227 einen
  Unterschied, und eine Kopie brauchte bis zu 2,07-mal so lange wie die erste.
- **Die Reihenfolge wiederholt sich**, wenn der Seed derselbe ist, und
  voreingestellt ist er immer 0. Wenn du einen Vergleich wiederholst, ändere ihn
  mit `seed`.
- **`Inconclusive` ist ein Ergebnis.** Miss länger oder auf einer ruhigeren
  Maschine, oder akzeptiere, dass der Unterschied zu klein ist, um ihn zu
  bemerken.
- **Es misst keinen Speicher.**

## Features

| Feature | Ergänzt |
|---|---|
| `load` | `LoadTest`, das eine [Tokio](https://tokio.rs)-Runtime benötigt |
| `serde` | `Serialize` für `Report` |

Ohne sie hat das Crate keine Abhängigkeiten.

## Minimal unterstützte Rust-Version

Rust 1.88.

## Mitwirken

Fehlerberichte, Ideen und Pull Requests sind willkommen. Lies zuerst
[CONTRIBUTING.md](../CONTRIBUTING.md) und nutze die
[Discussions](https://github.com/fernandodilland/evenbench/discussions) für
Fragen.

## Lizenz

[evenbench](https://github.com/fernandodilland/evenbench) wird unter der
[MIT-Lizenz](../LICENSE) veröffentlicht.
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
