---
id: gnusto-6600
title: 'grue: save and load'
status: shaving
type: task
priority: 2
created: '2026-12-02T03:20:32Z'
parent: gnusto-f4f4
depends_on:
- gnusto-190e
- gnusto-24cf
tags:
- rust
---

Port `save.py` in its fixed, lossless form (the prep yak). Same text format and directory (`~/.gnusto/saves/<game>/<slot>.save.grue`), including the agent-history payload the harness stores.

#### 2026-12-02T13:06:34Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-02T13:06:37Z

*rust-port-planner*

Claim: worker `runtime-1` on `rust-port`, arc 190e → 6600 → ecb4. The gate: the Rust `grue-test` passes all 720 tests, and its `--trace` output is byte-identical to Python's for every test file (`diff -r`), wired into `scripts/check`. Judge: coordinator.

#### 2026-12-02T13:09:07Z

*runtime-1*

Start: 2026-12-02T13:09:07Z; toplevel: /Users/joel/Library/Application Support/delta/worktrees/89qbd6tjsbz2/gnusto; branch rust-port @ 49284fa (fetched from sibling worktree q73zmx8qy6r6).
