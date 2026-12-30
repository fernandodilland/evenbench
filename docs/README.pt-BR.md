# evenbench

[English](../README.md) · [Español](README.es.md) · **Português** · [Français](README.fr.md) · [Deutsch](README.de.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

[![Software License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=social)](../LICENSE)
[![crates.io version](https://img.shields.io/crates/v/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![crates.io downloads](https://img.shields.io/crates/d/evenbench?style=social&logo=rust)](https://crates.io/crates/evenbench)
[![docs.rs](https://img.shields.io/docsrs/evenbench?style=social&logo=docsdotrs)](https://docs.rs/evenbench)
[![CI](https://img.shields.io/github/actions/workflow/status/fernandodilland/evenbench/ci.yml?style=social&logo=githubactions&label=CI)](https://github.com/fernandodilland/evenbench/actions/workflows/ci.yml)
[![Paper](https://img.shields.io/badge/paper-10.5281%2Fzenodo.25807522-blue?style=social&logo=doi)](https://doi.org/10.5281/zenodo.25807522)

Comparações de desempenho justas entre funções, tipos de dados, bancos de dados
e serviços, com um veredito somente quando os dados o sustentam.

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

Sempre meça com `--release`.

## O que ele pode comparar

| Para comparar | Use |
|---|---|
| Funções, algoritmos, tipos de dados | `Comparison` |
| Consultas a bancos de dados, com qualquer runtime assíncrono | `AsyncComparison` |
| Serviços que recebem requisições a uma taxa constante | `LoadTest` |
| Tempos medidos por outros meios, mesmo em outra linguagem | `Report::from_samples` |

```rust,ignore
let report = AsyncComparison::new("session", |rng| format!("session:{}", rng.below(1000)))
    .arm("PostgreSQL", async |key: &String| postgres.get(key).await)
    .arm("Valkey", async |key: &String| valkey.get(key).await)
    .run()
    .await;
```

Em um teste, `report.assert_at_most("Valkey", 1.1)` falha se os dados mostrarem
que um braço leva mais de 1.1 vezes o tempo do primeiro.

## O que o torna justo

- **O mesmo trabalho.** Todos os braços recebem as mesmas entradas, criadas a
  partir de uma seed fora do tempo medido.
- **As mesmas condições.** Todos os braços são medidos em cada rodada, em ordem
  aleatória, e comparados dentro dela. O que deixa uma rodada inteira mais lenta
  afeta todos.
- **O mesmo ponto de partida.** Cada braço faz um aquecimento antes de ser
  medido, e `reset` pode desfazer o trabalho do anterior.
- **Um controle.** A linha de base também é medida como se fosse outro braço. O
  quanto ela parece diferente de si mesma é o ruído.
- **Estatística honesta.** Os intervalos de 95% não fazem nenhuma suposição
  sobre a distribuição e ficam mais largos com mais braços. O número de rodadas
  é decidido de antemão.
- **Sem espera escondida.** O `LoadTest` envia cada requisição no momento em que
  ela deve ser enviada, mesmo que as anteriores não tenham terminado, e conta a
  latência a partir desse momento.
- **Avisos** quando a máquina está ocupada (só no Linux), o código não está
  otimizado ou o resultado muda ao longo das rodadas.

O método é conhecido como
[randomised multiple interleaved trials](https://doi.org/10.1145/3030207.3030229)
(múltiplos ensaios intercalados e aleatorizados).

## Como é testado

A suíte de testes simula medições com picos, perturbações comuns e uma máquina
que vai ficando mais lenta. Em 2.000 comparações de quatro braços idênticos,
menos de 5% apontam uma diferença falsa. Em 500 comparações com diferenças de
5%, mais de 95% encontram todas elas.

## Artigo

A demonstração de que os intervalos valem com qualquer ruído que não dependa da
ordem, e com que frequência outras ordens dão diferenças falsas, estão em um
preprint de
[Fernando Dilland](https://orcid.org/0009-0009-4639-2082): ["False Differences in Performance Comparisons: Run Order, Paired Intervals and a Control Arm"](https://doi.org/10.5281/zenodo.25807522), 2026 (em inglês).

Para citar o artigo ou este crate, use [CITATION.cff](../CITATION.cff).

## Antes de usar o resultado

- **Ele diz respeito a estas entradas e a esta máquina.** Use dados parecidos
  com os seus.
- **Os braços precisam fazer a mesma coisa.** Uma consulta que retorna menos
  linhas não é mais rápida.
- **`Slower` não quer dizer mais lento que a margem.** Só a estimativa é
  comparada com ela. Com uma diferença real de 1%, igual à margem padrão, cerca
  de metade das comparações dizem `Slower`. Para afirmar que passa da margem, o
  intervalo inteiro precisa ficar além dela.
- **O lugar na memória também conta**, e o controle não mostra isso. Em 875
  comparações entre cópias da mesma função, 227 deram uma diferença, e uma cópia
  levou até 2,07 vezes o tempo da primeira.
- **A ordem se repete** se a seed for a mesma, e por padrão ela é sempre 0. Ao
  repetir uma comparação, mude-a com `seed`.
- **`Inconclusive` é um resultado.** Meça por mais tempo ou em uma máquina mais
  silenciosa, ou aceite que a diferença é pequena demais para ser percebida.
- **Ele não mede memória.**

## Features

| Feature | O que adiciona |
|---|---|
| `load` | `LoadTest`, que precisa de um runtime [Tokio](https://tokio.rs) |
| `serde` | `Serialize` para `Report` |

Sem elas, o crate não tem dependências.

## Versão mínima de Rust suportada

Rust 1.88.

## Como contribuir

Relatos de bugs, ideias e pull requests são bem-vindos. Leia primeiro o
[CONTRIBUTING.md](../CONTRIBUTING.md) e use as
[Discussions](https://github.com/fernandodilland/evenbench/discussions) para
perguntas.

## Licença

O [evenbench](https://github.com/fernandodilland/evenbench) é distribuído sob a
[licença MIT](../LICENSE).
Copyright (c) 2026 [Fernando Dilland](https://github.com/fernandodilland).
