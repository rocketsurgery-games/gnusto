---
id: gnusto-544d.3
title: New grue-testing skill (grue-test/pytest/repl workflow + patterns)
status: shorn
type: task
priority: 2
created: '2026-07-11T22:53:45Z'
updated: '2026-07-11T23:01:34Z'
tags:
- tooling
- testing
- docs
---

Author .agents/skills/grue-testing/SKILL.md: when to use grue-test (game .test.grue) vs pytest vs grue-repl; the (until PRED (wait)) multi-turn idiom; event-lifecycle assertions (not-queued? after one-shot); the DSL predicate catalog (outcome?/output?/loc?/prop?/queued?/not-queued?/has-flag?/no-flag?); how to reproduce state deterministically; and the manual TUI/REPL probing loop. Cross-link the testing-tooling herd ([gnusto-3306](/gnusto/yaks/33/gnusto-3306.md)).

#### 2026-07-11T23:01:34Z

Done in 2803f4a: .agents/skills/grue-testing/SKILL.md -- harness selection table, (until PRED (wait)) multi-turn idiom, event-lifecycle assertions (not-queued? after one-shot), DSL predicate catalog, until-vs-assert-predicate gotcha, deterministic repl/TUI probing.