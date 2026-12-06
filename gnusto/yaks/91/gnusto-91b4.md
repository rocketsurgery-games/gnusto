---
id: gnusto-91b4
title: grue::turn_map writes :room as a string; use it from gnusto::memory
status: hairy
type: task
priority: 3
created: '2026-12-06T16:56:13Z'
parent: gnusto-6d07
tags:
- rust
- runtime
---

`grue::turn_map` writes the save's `:room` as a string, but Python (and the save format) write it as an entity (`:room @cell`). web-1 worked around this in `gnusto::memory` by building the map itself. Fix `turn_map` to write the entity, use it from `memory.rs`, and drop the duplicate. Optional, same area: restore model memory on transcript `--load` via `memory::load_session` (Python doesn't, so that would be a deliberate divergence).
