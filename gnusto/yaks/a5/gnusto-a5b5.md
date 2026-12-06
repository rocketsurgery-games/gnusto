---
id: gnusto-a5b5
title: Embed or locate the built web UI relative to the gnusto binary
status: hairy
type: task
priority: 4
created: '2026-12-06T17:52:51Z'
parent: gnusto-a0d0
tags:
- rust
- webui
---

default_webui_dir() is CARGO_MANIFEST_DIR/webui/dist, baked in at compile time, so a release binary only finds the UI inside the checkout it was built from. Follow-up from gnusto-a25d: embed the built assets (rust-embed or include_dir) or resolve webui/dist relative to the executable, with the build step ordered before cargo build.
