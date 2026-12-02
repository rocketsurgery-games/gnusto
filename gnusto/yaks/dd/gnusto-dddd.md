---
id: gnusto-dddd
title: 'Delete dead Python before the port: frotz/deferred, unused deps'
status: shaving
type: task
priority: 3
created: '2026-12-02T03:20:28Z'
parent: gnusto-aef4
tags:
- rust
- tooling
---

Hard-cutover cleanup so nobody ports dead code:

- delete `src/frotz/deferred/` (nothing imports it; its README says so) and stale entries in `src/frotz/__init__.py`
- drop unused `anthropic` and `pyyaml` from `pyproject.toml`
- delete the legacy `GAME_TOOLS`/tool-call path in `src/gnusto/llm.py:551-611`

`explorer.py`/`domains.py` stay until `frotz reach`/`analyze` have a replacement (see the frotz CLI yak).

#### 2026-12-02T04:11:10Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving
