# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0]

### Fixed

- Cells linked from a viewed cell are no longer collected out from under it.
- `bind` on an existing name keeps its links and inverse instead of discarding them.
- `drop_cell` and collection no longer leave links or root marks to cells that are gone.
- Inverses are logged in name order.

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
