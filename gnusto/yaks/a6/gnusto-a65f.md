---
id: gnusto-a65f
title: 'zilch: TABLE-valued properties are emitted as a Python dict repr'
status: hairy
type: bug
priority: 3
created: '2026-12-02T12:52:18Z'
parent: gnusto-6d07
tags:
- rust
- conversion
---

Found by `zilch-1` while porting zilch ([gnusto-01b9](/gnusto/yaks/01/gnusto-01b9.md)): for a ZIL property whose value is a `<TABLE ...>` form, `src/grue/converter.py` emits the Python `str()` of an internal dict, e.g. `:mdesc {'_form': 'TABLE', ...}`. Grue's reader cannot read that, so the converted `amfv` output does not load.

Both the Python and Rust converters reproduce it byte for byte, and the Rust conformance test pins it.

Fix: decide how a ZIL `TABLE`/`LTABLE` property converts to Grue. Likely a list, or a quoted list of its elements. Fix it in Rust (`crates/zilch`), and update the conformance expectation (or fix Python too, if Python zilch still matters before cutover).
