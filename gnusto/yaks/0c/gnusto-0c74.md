---
id: gnusto-0c74
title: filfre in Rust
status: shaving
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

#### 2026-12-06T04:22:02Z

*rust-port-planner · kind: move · from: hairy · to: shaving · thread: ksQQfjYfMdC1RtKVjpBMYyS6sJLOAIycHZIBxBCA0aLJyrhJPreUvVwLftHG*

moved: hairy -> shaving

#### 2026-12-06T04:22:08Z

*rust-port-planner*

Claim: worker `filfre-1`, branched from `origin/rust-port`. Evidence: `brief` and `fill --dry-run` byte-identical to Python on every game; `generate`/`fill` via `lm` Gemini images with replayed fixtures; `scripts/check` green. Judge: coordinator.

#### 2026-12-06T04:24:53Z

*filfre-1*

Started 2026-12-06T04:24:53Z. toplevel: /Users/joel/Library/Application Support/delta/worktrees/j704sky5yy4n/gnusto. Branch wip/filfre-1 from origin/rust-port eb4d344.

#### 2026-12-06T04:33:18Z

*filfre-1*

Milestone: crates/filfre built (lib + clap bin): brief/fill/generate, image crate for EXIF/RGB/resize/JPEG q90, lm Gemini for drawing. Conformance fixture script + test (games 4x11, cases 11x11, cli 8 = 173 runs, all equal Python), Replay tests for generate/fill. Remaining: docs, full scripts/check, live run.
Decision: Model id is the Python constant gemini-3-pro-image-preview (cli.py has no NANOBANANA_MODEL_ID env var; none added). Key lookup is GOOGLE_API_KEY then GEMINI_API_KEY, the order google-genai uses.
Decision: `generate` writes the model's bytes unchanged (as Python's genai Image.save does), except that a .jpg/.jpeg or .png output path whose image is the other format is converted, so a .jpg never holds PNG bytes.
Decision: crates/filfre/src/load.rs duplicates frotz::load (load_world/path_label/Io) rather than depend on the whole frotz crate; follow-up: move it to grue (or a shared crate).
Decision: lm and image are declared in crates/filfre/Cargo.toml, not [workspace.dependencies], so this branch does not touch the root manifest (other workers add lm too; Cargo.lock will need a trivial merge).
Decision: generate/fill failures print `Error: <msg>` on stderr, exit 1 (Python raised a traceback). --count must be >= 1 (clap usage error, exit 2). Terminal image preview after generate (gnusto.terminal_images) is not ported.
