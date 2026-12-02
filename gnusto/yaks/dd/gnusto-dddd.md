---
id: gnusto-dddd
title: 'Delete dead Python before the port: frotz/deferred, unused deps'
status: shorn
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

#### 2026-12-02T04:33:13Z

*rust-port-planner*

Done in commit:d6e32c2 on `main`.

- Deleted `src/frotz/deferred/` (nothing imported it) and the explorer's unused `ConstraintHierarchy` hook. That hook only ever ran as depth-order BFS, so behaviour is unchanged.
- Removed the unused `anthropic` and `pyyaml` dependencies (`uv lock` dropped `anthropic` and `docstring-parser`).
- Removed the legacy `GAME_TOOLS` / tool-call path from `gnusto.llm`. `LLMClient.chat` is now plain text only, which is all `/hint` and summarization use.
- Updated the `frotz/__init__.py` docstring, `docs/frotz.md` (removed the Deferred Modules section) and `docs/design/state-graph-kernel.md`.

Evidence:

```text
uv run pytest -q         -> 889 passed, 6 skipped
uv run grue-test . -q    -> All 693 tests passed
```

#### 2026-12-02T04:33:14Z

*rust-port-planner · kind: move · from: shaving · to: shorn · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: shaving -> shorn

#### 2026-12-02T04:33:14Z

*rust-port-planner · kind: change · section: none*

No user-facing change.
