# evenbench

[English](../README.md) · **Español** · [Português](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![crates.io downloads](https://img.shields.io/crates/d/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![docs.rs](https://img.shields.io/docsrs/evenbench?style=social&logo=docsdotrs)](https://docs.rs/evenbench)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/evenbench/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/evenbench/actions/workflows/ci.yml)
[![Paper](https://img.shields.io/badge/paper-10.5281%2Fzenodo.25807522-blue?style=social&logo=doi)](https://doi.org/10.5281/zenodo.25807522)

Comparaciones de rendimiento justas entre funciones, tipos de datos, bases de
datos y servicios, con un veredicto solo cuando los datos lo respaldan.

```text
search among 4096: time per operation
ARM          MEDIAN  CHANGE        INTERVAL  VERDICT
HashSet     18.3 ns                          baseline
BTreeSet    65.3 ns   3.50x  3.48x to 3.57x  slower
sorted Vec  18.5 ns   +0.2%  -0.5% to +1.6%  inconclusive
noise ±0.4%, 100 rounds of 16384 operations, seed 0, linux x86_64, 4 threads
```

## Uso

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

Mide siempre con `--release`.

## Qué puede comparar

| Para comparar | Usa |
|---|---|
| Funciones, algoritmos, tipos de datos | `Comparison` |
| Consultas a bases de datos, con cualquier runtime asíncrono | `AsyncComparison` |
| Servicios que reciben peticiones a una tasa constante | `LoadTest` |
| Tiempos medidos por otros medios, incluso en otro lenguaje | `Report::from_samples` |

```rust,ignore
let report = AsyncComparison::new("session", |rng| format!("session:{}", rng.below(1000)))
    .arm("PostgreSQL", async |key: &String| postgres.get(key).await)
    .arm("Valkey", async |key: &String| valkey.get(key).await)
    .run()
    .await;
```

En una prueba, `report.assert_at_most("Valkey", 1.1)` falla si los datos muestran
que una alternativa tarda más de 1.1 veces lo que tarda la primera.

## Qué la hace justa

- **El mismo trabajo.** Todas las alternativas reciben las mismas entradas,
  creadas a partir de una semilla fuera del tiempo medido.
- **Las mismas condiciones.** Todas las alternativas se miden en cada ronda, en
  orden aleatorio, y se comparan dentro de ella. Lo que vuelva lenta una ronda
  completa las afecta a todas.
- **El mismo punto de partida.** Cada alternativa hace un calentamiento antes de
  medirse, y `reset` puede deshacer el trabajo de la anterior.
- **Un control.** La línea base también se mide como si fuera otra alternativa. Lo
  distinta que se ve respecto de sí misma es el ruido.
- **Estadística honesta.** Los intervalos del 95% no suponen nada sobre la
  distribución, y se ensanchan con más alternativas. El número de rondas se decide
  de antemano.
- **Sin esperas ocultas.** `LoadTest` envía cada petición cuando le toca, aunque
  las anteriores no hayan terminado, y cuenta la latencia desde ese momento.
- **Advertencias** cuando la máquina está ocupada (solo en Linux), el código no
  está optimizado o el resultado cambia a lo largo de las rondas.

El método se conoce como
[randomised multiple interleaved trials](https://doi.org/10.1145/3030207.3030229).

## Cómo se prueba

La suite de pruebas simula mediciones con picos, perturbaciones comunes y una
máquina que se va volviendo más lenta. A lo largo de 2,000 comparaciones de cuatro
alternativas idénticas, menos del 5% da una diferencia falsa. A lo largo
de 500 comparaciones con diferencias del 5%, más del 95% las encuentra todas.

## Artículo

La demostración de que los intervalos valen con cualquier ruido que no dependa
del orden, y cada cuánto dan diferencias falsas otros órdenes, están en un
preprint de
[Fernando Dilland](https://orcid.org/0009-0009-4639-2082): ["False Differences in Performance Comparisons: Run Order, Paired Intervals and a Control Arm"](https://doi.org/10.5281/zenodo.25807522), 2026 (en inglés).

Para citar el artículo o esta librería, usa [CITATION.cff](../CITATION.cff).

## Antes de usar el resultado

- **Se refiere a estas entradas y a esta máquina.** Usa datos que se parezcan a
  los tuyos.
- **Las alternativas deben hacer lo mismo.** Una consulta que devuelve menos filas
  no es más rápida.
- **`Slower` no quiere decir más lenta que el margen.** Solo se compara con él
  la estimación. Con una diferencia real del 1%, igual al margen por defecto,
  cerca de la mitad de las comparaciones dicen `Slower`. Para afirmar que lo
  supera, todo el intervalo debe quedar más allá del margen.
- **El lugar en la memoria también cuenta**, y el control no lo muestra. En 875
  comparaciones entre copias de la misma función, 227 dieron una diferencia, y
  una copia tardó hasta 2.07 veces lo que la primera.
- **El orden se repite** si la semilla es la misma, y por defecto siempre es 0.
  Cuando repitas una comparación, cámbiala con `seed`.
- **`Inconclusive` es un resultado.** Mide durante más tiempo o en una máquina
  menos ocupada, o acepta que la diferencia es demasiado pequeña para notarse.
- **No mide la memoria.**

## Opciones

| Opción | Agrega |
|---|---|
| `load` | `LoadTest`, que necesita un runtime de [Tokio](https://tokio.rs) |
| `serde` | `Serialize` para `Report` |

Sin ellas, la biblioteca no tiene dependencias.

## Versión mínima de Rust

Rust 1.88.

## Cómo contribuir

Los reportes de errores, las ideas y los pull requests son bienvenidos. Primero
lee [CONTRIBUTING.md](../CONTRIBUTING.md), y usa
[Discussions](https://github.com/fernandodilland/evenbench/discussions) para las preguntas.

## Licencia

[evenbench](https://github.com/fernandodilland/evenbench) se publica bajo la [licencia MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
