---
id: gnusto-190e
title: 'grue: runtime (state, visibility, do, events, rollback)'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:31Z'
parent: gnusto-f4f4
depends_on:
- gnusto-e662
- gnusto-0183
tags:
- rust
---

Port `runtime.py`: `GameState` on persistent maps, visibility and meta-location, exits and `go`, `do` with redirects and default actions (take/drop/put/go), undeclared-property checks, the CLOCKER-faithful event queue, atomic rollback by snapshot, victory/defeat, and the query API the harness uses (`get_player_room`, `get_visible_objects`, `get_inventory`, descriptions, ...).

#### 2026-12-02T13:06:33Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving
