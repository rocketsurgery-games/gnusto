---
id: gnusto-x18
title: Unify (move)/(move!) and other mutation implementations
status: shorn
type: task
priority: 1
created: '2026-01-17T12:51:10.246992-05:00'
---

Share core mutation logic between effect list processing and imperative EffectExecutor. The ! suffix becomes syntax-only, both call same underlying function.
