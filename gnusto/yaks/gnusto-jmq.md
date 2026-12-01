---
id: gnusto-jmq
title: Split YAML output into multiple files
status: shorn
type: task
priority: 3
created: '2026-01-09T12:27:17.866864-05:00'
---

The current single-file output is 4k+ lines. Split into multiple files mirroring ZIL source structure. Implement a loader that combines files before parsing. Ensure references resolve correctly regardless of file organization.
