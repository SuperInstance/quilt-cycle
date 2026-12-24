# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-24

### Added

- Initial crates.io release.
- Gc type: BIND allocates, LINK defines reachability, VIEW is a read
  barrier, TICK triggers collection, EFFECT inverse logged on collect.
- Transitive reachability from multiple roots.
- Viewed cells survive collection (read barrier semantics).
- Explicit drop with dependent inverse notification.
- 13 unit tests + 1 doctest.

[0.1.0]: https://github.com/SuperInstance/quilt-cycle/releases/tag/v0.1.0
