---
id: gnusto-0183
title: 'grue: effect interpreter and the Mutation enum'
status: hairy
type: task
priority: 2
created: '2026-12-02T03:20:31Z'
parent: gnusto-f4f4
depends_on:
- gnusto-f217
- gnusto-70f5
- gnusto-2fe7
tags:
- rust
---

Port `EffectInterpreter` (`expr.py:335-631`): terminator validation (exactly one), ordered application of mutations, output-effect collection, terminator kwargs → `context`. Effect heads parse into `enum Mutation` once; there is no string matching downstream.
