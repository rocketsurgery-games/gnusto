---
id: gnusto-de46
title: Drop Python-isms from the Rust code and its comments
status: hairy
type: task
priority: 4
created: '2026-12-06T18:43:58Z'
parent: gnusto-6d07
tags:
- rust
---

About 280 comments and doc comments in crates/ still describe behavior as Python's (grep -rn Python crates). Also live Python emulation in product output: crates/grue-repl/src/pystr.rs, crates/frotz-analysis/src/pystr.rs, crates/zilch/src/pyfmt.rs, Val::py_eq and Display (True, False, None in frotz requires output), the 'grue> ' prompt from input(), the world dump in crates/grue/src/dump.rs shaped for Python. Decide what stays as the output format and what should become plain Rust conventions, then reword the comments.
