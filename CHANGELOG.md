# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres
to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.0.1] - 2026-12-30

### Added

- The paper with the proofs and the tests, in the README and in `CITATION.cff`.

### Changed

- The README and the documentation of `Verdict` say that the real difference can be smaller than the margin. The README also says that the control does not show the effect of the place in memory, that the default seed is always the same, and that the warning of a busy machine is only for Linux.

## [1.0.0] - 2026-12-29

First release.

### Added

- `Comparison`, for functions, algorithms and data types.
- `AsyncComparison`, for databases and other asynchronous operations.
- `LoadTest`, for services under a constant rate of requests.
- `Report`, with intervals, a noise level, verdicts and warnings.

[Unreleased]: https://github.com/fernandodilland/evenbench/compare/v1.0.1...HEAD
[1.0.1]: https://github.com/fernandodilland/evenbench/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/fernandodilland/evenbench/releases/tag/v1.0.0
