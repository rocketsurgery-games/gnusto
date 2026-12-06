---
id: gnusto-1b92
title: Decide the fate of experiments/ Python scripts
status: hairy
type: task
priority: 5
created: '2026-12-06T18:43:58Z'
parent: gnusto-6d07
tags:
- rust
---

experiments/ holds archived art research with Python scripts (compose.py, overlay.py, probe.py, render_cache.py, scene_renderer.py, test.py). Two import the deleted grue.render / filfre.cli. Added a note in experiments/README.md at the cutover. Options: leave as archive, delete the scripts and keep the READMEs/REPORTs, or port what is still useful to Rust. Also: games/lurkinghorror/README.md, games/zork1/CONVERSION-NOTES.md and games/lurkinghorror/walkthrough-steps.test.grue still mention pytest (history, plus one instruction: 'keep both suites green (grue-test, pytest)'); left alone because games/ is not touched by the cutover.
