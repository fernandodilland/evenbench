# evenbench

[English](../README.md) · [Español](README.es.md) · [Português](README.pt-BR.md) · **Français** · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![crates.io downloads](https://img.shields.io/crates/d/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![docs.rs](https://img.shields.io/docsrs/evenbench?style=social&logo=docsdotrs)](https://docs.rs/evenbench)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/evenbench/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/evenbench/actions/workflows/ci.yml)
[![Paper](https://img.shields.io/badge/paper-10.5281%2Fzenodo.25807522-blue?style=social&logo=doi)](https://doi.org/10.5281/zenodo.25807522)

Des comparaisons de performances équitables entre fonctions, types de données,
bases de données et services, avec un verdict uniquement lorsque les données le
permettent.

```text
search among 4096: time per operation
ARM          MEDIAN  CHANGE        INTERVAL  VERDICT
HashSet     18.3 ns                          baseline
BTreeSet    65.3 ns   3.50x  3.48x to 3.57x  slower
sorted Vec  18.5 ns   +0.2%  -0.5% to +1.6%  inconclusive
noise ±0.4%, 100 rounds of 16384 operations, seed 0, linux x86_64, 4 threads
```

## Utilisation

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

Mesurez toujours avec `--release`.

## Ce qu'il peut comparer

| Pour comparer | Utilisez |
|---|---|
| Des fonctions, des algorithmes, des types de données | `Comparison` |
| Des requêtes vers des bases de données, avec n'importe quel runtime asynchrone | `AsyncComparison` |
| Des services qui reçoivent des requêtes à un débit constant | `LoadTest` |
| Des temps mesurés par d'autres moyens, même dans un autre langage | `Report::from_samples` |

```rust,ignore
let report = AsyncComparison::new("session", |rng| format!("session:{}", rng.below(1000)))
    .arm("PostgreSQL", async |key: &String| postgres.get(key).await)
    .arm("Valkey", async |key: &String| valkey.get(key).await)
    .run()
    .await;
```

Dans un test, `report.assert_at_most("Valkey", 1.1)` échoue si les données
montrent qu'une variante prend plus de 1.1 fois le temps de la première.

## Ce qui rend la comparaison équitable

- **Le même travail.** Chaque variante reçoit les mêmes entrées, créées à partir
  d'une graine en dehors du temps mesuré.
- **Les mêmes conditions.** Toutes les variantes sont mesurées à chaque tour,
  dans un ordre aléatoire, et comparées au sein de ce tour. Ce qui ralentit un
  tour entier les affecte toutes.
- **Le même point de départ.** Chaque variante est chauffée avant d'être mesurée,
  et `reset` peut annuler le travail de la précédente.
- **Un témoin.** La référence est aussi mesurée comme s'il s'agissait d'une autre
  variante. L'écart qu'elle présente avec elle-même correspond au bruit.
- **Des statistiques honnêtes.** Les intervalles à 95% ne font aucune hypothèse
  sur la distribution, et s'élargissent à mesure que le nombre de variantes
  augmente. Le nombre de tours est décidé à l'avance.
- **Aucune attente cachée.** `LoadTest` envoie chaque requête à l'heure prévue,
  même si les précédentes ne sont pas terminées, et compte la latence à partir de
  cet instant.
- **Des avertissements** lorsque la machine est occupée (seulement sous Linux),
  que le code n'est pas optimisé ou que le résultat évolue au fil des tours.

La méthode est connue sous le nom de
[randomised multiple interleaved trials](https://doi.org/10.1145/3030207.3030229).

## Comment il est testé

La suite de tests simule des mesures comportant des pics, des perturbations
courantes et une machine qui ralentit. Sur 2 000 comparaisons de quatre variantes
identiques, moins de 5% donnent une fausse différence. Sur 500 comparaisons
comportant des différences de 5%, plus de 95% les trouvent toutes.

## Article

La démonstration que les intervalles restent valables avec tout bruit qui ne
dépend pas de l'ordre, et la fréquence à laquelle d'autres ordres donnent de
fausses différences, se trouvent dans une prépublication de
[Fernando Dilland](https://orcid.org/0009-0009-4639-2082) : ["False Differences in Performance Comparisons: Run Order, Paired Intervals and a Control Arm"](https://doi.org/10.5281/zenodo.25807522), 2026 (en anglais).

Pour citer l'article ou ce crate, utilisez [CITATION.cff](../CITATION.cff).

## Avant d'utiliser le résultat

- **Il porte sur ces entrées et sur cette machine.** Utilisez des données qui
  ressemblent aux vôtres.
- **Les variantes doivent faire la même chose.** Une requête qui renvoie moins de
  lignes n'est pas plus rapide.
- **`Slower` ne veut pas dire plus lent que la marge.** Seule l'estimation lui
  est comparée. Avec une différence réelle de 1%, égale à la marge par défaut,
  environ la moitié des comparaisons disent `Slower`. Pour affirmer qu'elle
  dépasse la marge, l'intervalle entier doit se trouver au-delà.
- **La place en mémoire compte aussi**, et le témoin ne le montre pas. Sur 875
  comparaisons entre des copies de la même fonction, 227 ont donné une
  différence, et une copie a pris jusqu'à 2,07 fois le temps de la première.
- **L'ordre se répète** si la graine est la même, et par défaut elle vaut
  toujours 0. Quand vous répétez une comparaison, changez-la avec `seed`.
- **`Inconclusive` est un résultat.** Mesurez plus longtemps ou sur une machine
  plus calme, ou acceptez que la différence soit trop faible pour être perçue.
- **Il ne mesure pas la mémoire.**

## Fonctionnalités

| Fonctionnalité | Ajoute |
|---|---|
| `load` | `LoadTest`, qui nécessite un runtime [Tokio](https://tokio.rs) |
| `serde` | `Serialize` pour `Report` |

Sans elles, la crate n'a aucune dépendance.

## Version minimale de Rust prise en charge

Rust 1.88.

## Contribuer

Les signalements de bugs, les idées et les pull requests sont les bienvenus.
Lisez d'abord [CONTRIBUTING.md](../CONTRIBUTING.md), et utilisez les
[Discussions](https://github.com/fernandodilland/evenbench/discussions) pour vos
questions.

## Licence

[evenbench](https://github.com/fernandodilland/evenbench) est distribué sous la
[licence MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
