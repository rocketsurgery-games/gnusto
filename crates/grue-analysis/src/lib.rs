//! Static analyses over a loaded Grue world.
//!
//! Ports of `src/grue/reduce.py`, `lint.py`, `mapgraph.py` and `render.py`,
//! built on [`grue`]'s world model. Each module is independent; frotz and
//! filfre pick the ones they need.
//!
//! - [`reduce`]: a partial evaluator that inlines functions and folds known
//!   conditionals.
//! - [`lint`]: static checks for game logic (dropped event chains, undeclared
//!   properties, unknown entities).
//! - [`mapgraph`]: the room graph and its dangling references, as text or DOT.
//! - [`render`]: the render manifest, briefs and style, the selector lint, and
//!   the `frotz render` report with its asset lookup.

mod lint;
mod mapgraph;
mod reduce;
mod render;
mod render_report;

pub use lint::{
    LintFinding, Severity, lint_entity_refs, lint_events, lint_property_reads,
    lint_property_writes, lint_report, lint_world,
};
pub use mapgraph::{DanglingKind, DanglingRef, MapReport, build_map, format_text, to_dot};
pub use reduce::{DEFAULT_MAX_INLINE_DEPTH, Reducer, Reduction, ReductionStats, reduce_expr};
pub use render::{
    EntityKind, ManifestEntry, ReadKind, RenderError, RenderRead, Renderable, assemble_brief,
    assemble_style, asset_base, build_render_manifest, event_render_tags, lint_render,
    render_aspect, render_codomain, render_reads, resolve_asset_key,
};
pub use render_report::{
    RenderOptions, SUPPORTED_IMAGE_EXTS, assets_dir, find_asset, orphan_assets, render_json,
    render_report,
};
