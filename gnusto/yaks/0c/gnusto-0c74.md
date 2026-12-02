---
id: gnusto-0c74
title: filfre in Rust
status: hairy
type: task
priority: 3
created: '2026-12-02T03:20:42Z'
parent: gnusto-6d07
depends_on:
- gnusto-a920
tags:
- rust
---

Port `src/filfre/cli.py`: `brief` and `fill --dry-run` first (pure `grue-analysis`), then `generate` and `fill` on `lm` Gemini images, with `image` for EXIF orientation, resize and JPEG q90. There is no compositing to port.
