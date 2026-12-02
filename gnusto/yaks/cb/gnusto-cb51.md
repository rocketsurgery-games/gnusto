---
id: gnusto-cb51
title: Implement Grue LSP
status: hairy
type: feature
priority: 4
created: '2026-02-20T00:23:23Z'
depends_on:
- gnusto-91f3
---

It would be really helpful to have just enough of a functional Grue LSP, that we could get goto-ref/def and other basic QoL stuff.

We're relying on treesitter for highlighting and aerial, but that doesn't get you the more complex features.

#### 2026-12-02T03:49:52Z

*rust-port-planner*

Port note: natural in Rust. Build it on `grue-syntax` ([gnusto-91f3](/gnusto/yaks/91/gnusto-91f3.md)), whose AST keeps spans for exactly this. `tower-lsp` or `lsp-server`; goto-def and refs over the world model.
