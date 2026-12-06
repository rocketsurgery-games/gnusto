---
id: gnusto-693c
title: grue::turn_map writes :room as a string; use it from gnusto::memory
status: shorn
type: task
priority: 3
created: '2026-12-06T16:55:45Z'
parent: gnusto-a0d0
tags:
- rust
- runtime
---

`grue::turn_map` writes the save's `:room` as a string, but Python (and the save format) write it as an entity (`:room @cell`). web-1 worked around this in `gnusto::memory` by building the map itself. Fix `turn_map` to write the entity, use it from `memory.rs`, and drop the duplicate. Optional, same area: restore model memory on transcript `--load` via `memory::load_session` (Python doesn't, so that would be a deliberate divergence).

#### 2026-12-06T16:56:38Z

*rust-port-planner*

Duplicate of gnusto-91b4 (created twice by a retried command).

#### 2026-12-06T16:56:41Z

*rust-port-planner · kind: move · from: hairy · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shorn
