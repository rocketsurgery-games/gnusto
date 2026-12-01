---
id: gnusto-4ub
title: Refactor REPL to pure Grue syntax
status: shorn
type: task
priority: 1
created: '2026-01-10T16:24:24.974635-05:00'
depends_on:
- gnusto-n0d
---

Replace hacky text parser in REPL with one that accepts only Grue syntax as input. This enables precise behavior validation without worrying about text parser limitations.
