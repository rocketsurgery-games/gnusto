---
id: gnusto-975b
title: Port the dropped reduce test cases to Rust-native tests
status: hairy
type: task
priority: 3
created: '2026-12-06T18:43:56Z'
parent: gnusto-6d07
tags:
- rust
---

The cutover (gnusto-cf2b) deleted tests/grue/test_reduce.py (557 lines) and the Python-vs-Rust fixture comparison that carried its cases (cases.json plus every game body reduced). crates/grue-analysis/tests/reduce.rs keeps only 4 native tests. Port the cases that assert behavior (folding, inlining, constant propagation, recursion cutoff, quote opacity, quirks) as inline expectations in reduce.rs. Source: git show dd768d3:tests/grue/test_reduce.py (dd768d3 is the last commit with the Python).
