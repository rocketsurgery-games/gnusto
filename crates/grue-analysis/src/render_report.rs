//! The `frotz render` report: the render manifest checked against the assets
//! on disk, plus the explosion-guard lint, as text or JSON.
//!
//! [`render_report`] and [`render_json`] return exactly what `frotz render`
//! prints and whether it exits non-zero, so the CLI only has to print them.
//! [`find_asset`] and [`SUPPORTED_IMAGE_EXTS`] are the asset lookup that
//! `frotz render`, `filfre fill` and the web UI share.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use grue::GrueWorld;

use crate::lint::{LintFinding, Severity};
use crate::render::{ManifestEntry, assemble_style, build_render_manifest, lint_render};

/// Image formats tried, in order, when resolving an extension-less asset key.
pub const SUPPORTED_IMAGE_EXTS: [&str; 4] = [".jpg", ".jpeg", ".png", ".webp"];

/// The assets directory of a game path: `assets` inside a game directory, or
/// beside a single `.grue` file.
#[must_use]
pub fn assets_dir(game_path: &Path) -> PathBuf {
    let base = if game_path.is_dir() {
        game_path
    } else {
        game_path.parent().unwrap_or_else(|| Path::new(""))
    };
    base.join("assets")
}

/// The file for an asset `key` in `assets`: the key itself if it already names
/// a file (it carries an extension), else the first of [`SUPPORTED_IMAGE_EXTS`]
/// that exists. `None` if there is no such file.
#[must_use]
pub fn find_asset(assets: &Path, key: &str) -> Option<PathBuf> {
    let literal = assets.join(key);
    if literal.is_file() {
        return Some(literal);
    }
    SUPPORTED_IMAGE_EXTS
        .iter()
        .map(|ext| assets.join(format!("{key}{ext}")))
        .find(|path| path.is_file())
}

/// Python's `Path.suffix`: from the last `.` of the name, unless that is the
/// first or last character.
fn suffix(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => &name[i..],
        _ => "",
    }
}

/// The image files in `assets` whose stem is not a manifest key: art that
/// nothing asks for. Sorted by name; empty if the directory does not exist.
#[must_use]
pub fn orphan_assets(assets: &Path, manifest: &[ManifestEntry]) -> Vec<String> {
    let keys: BTreeSet<&str> = manifest.iter().map(|e| e.key.as_str()).collect();
    let Ok(dir) = fs::read_dir(assets) else {
        return Vec::new();
    };
    let mut names: Vec<String> = dir
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort_unstable();
    names.retain(|name| {
        let suffix = suffix(name);
        SUPPORTED_IMAGE_EXTS.contains(&suffix.to_lowercase().as_str())
            && !keys.contains(&name[..name.len() - suffix.len()])
    });
    names
}

/// The flags of `frotz render` that shape its text output.
#[derive(Clone, Copy, Debug, Default)]
pub struct RenderOptions {
    /// `--briefs`: also print the style preamble and each key's brief.
    pub briefs: bool,
    /// `--strict`: fail on missing or orphaned assets too, not only lint errors.
    pub strict: bool,
    /// `-q`: omit the header.
    pub quiet: bool,
    /// `-v`: list the missing keys and the orphan files.
    pub verbose: bool,
}

fn has_errors(findings: &[LintFinding]) -> bool {
    findings.iter().any(|f| f.severity == Severity::Error)
}

/// The text `frotz render <game>` prints, and whether the run fails.
///
/// `game_path` is the path the user gave (it names the game when the world has
/// no `:name`, and locates the assets). The run fails on a lint error, or with
/// [`RenderOptions::strict`] on a missing or orphaned asset.
#[must_use]
pub fn render_report(
    world: &GrueWorld,
    game_path: &Path,
    options: RenderOptions,
) -> (String, bool) {
    let manifest = build_render_manifest(world);
    let findings = lint_render(world);
    let style = assemble_style(&world.visual_style, &world.names, None);
    let assets = assets_dir(game_path);
    let mut out = String::new();
    let line = |out: &mut String, text: &str| {
        out.push_str(text);
        out.push('\n');
    };

    if !options.quiet {
        let name = if world.name.is_empty() {
            game_path.display().to_string()
        } else {
            world.name.clone()
        };
        line(&mut out, &format!("Game: {name}"));
        line(&mut out, &format!("Assets: {}", assets.display()));
        line(&mut out, &format!("Render keys: {}", manifest.len()));
        if options.briefs && !style.is_empty() {
            line(
                &mut out,
                &format!("\nStyle (prepended to every brief):\n  {style}"),
            );
        }
        line(&mut out, "");
    }

    let mut missing: Vec<&str> = Vec::new();
    for entry in &manifest {
        let found = find_asset(&assets, &entry.key).is_some();
        if !found {
            missing.push(&entry.key);
        }
        let mark = if found { "ok " } else { "MISS" };
        let variant = entry
            .variant
            .as_deref()
            .filter(|v| !v.is_empty())
            .map(|v| format!(" [{v}]"))
            .unwrap_or_default();
        line(
            &mut out,
            &format!("  [{mark}] {:<28} {}{variant}", entry.key, entry.entity),
        );
        if options.briefs {
            // A key without a brief prints as `None`, as Python does.
            line(
                &mut out,
                &format!("         {}", entry.brief.as_deref().unwrap_or("None")),
            );
        }
    }

    let orphans = orphan_assets(&assets, &manifest);
    line(&mut out, "");
    line(
        &mut out,
        &format!(
            "Resolved: {}/{}  Missing: {}  Orphans: {}",
            manifest.len() - missing.len(),
            manifest.len(),
            missing.len(),
            orphans.len()
        ),
    );
    if !missing.is_empty() && options.verbose {
        line(&mut out, "Missing keys:");
        for key in &missing {
            line(&mut out, &format!("  - {key}"));
        }
    }
    if !orphans.is_empty() && options.verbose {
        line(&mut out, "Orphan files (no manifest key):");
        for orphan in &orphans {
            line(&mut out, &format!("  - {orphan}"));
        }
    }

    if findings.is_empty() {
        line(&mut out, "\nLint: clean");
    } else {
        line(&mut out, "\nLint:");
        for finding in &findings {
            line(&mut out, &format!("  {finding}"));
        }
    }

    let fails =
        (options.strict && (!missing.is_empty() || !orphans.is_empty())) || has_errors(&findings);
    (out, fails)
}

/// A string as Python's `json.dumps` writes it: ASCII only, with non-ASCII
/// characters as `\uXXXX` (surrogate pairs above the BMP).
fn json_string(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if !(' '..='~').contains(&c) => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn json_opt(text: Option<&str>) -> String {
    text.map_or_else(|| "null".to_owned(), json_string)
}

/// The JSON `frotz render --json` prints (for artist and tooling handoff),
/// and whether the run fails (any lint error). Written like Python's
/// `json.dumps(payload, indent=2)`, key order and `\u` escapes included.
///
/// The object has `game`, the shared `style`, one `entries` item per
/// manifest entry (`key`, `entity`, `kind`, `variant`, `brief`) and the `lint`
/// findings (`entity`, `severity`, `message`).
#[must_use]
pub fn render_json(world: &GrueWorld, game_path: &Path) -> (String, bool) {
    let manifest = build_render_manifest(world);
    let findings = lint_render(world);
    let game = if world.name.is_empty() {
        game_path.display().to_string()
    } else {
        world.name.clone()
    };
    let mut out = String::from("{\n");
    let _ = writeln!(out, "  \"game\": {},", json_string(&game));
    let _ = writeln!(
        out,
        "  \"style\": {},",
        json_string(&assemble_style(&world.visual_style, &world.names, None))
    );
    out.push_str("  \"entries\": ");
    out.push_str(&json_items(&manifest, |e| {
        vec![
            ("key", json_string(&e.key)),
            ("entity", json_string(&e.entity)),
            ("kind", json_string(e.kind.as_str())),
            ("variant", json_opt(e.variant.as_deref())),
            ("brief", json_opt(e.brief.as_deref())),
        ]
    }));
    out.push_str(",\n  \"lint\": ");
    out.push_str(&json_items(&findings, |f| {
        vec![
            ("entity", json_string(&f.entity)),
            ("severity", json_string(f.severity.as_str())),
            ("message", json_string(&f.message)),
        ]
    }));
    out.push_str("\n}\n");
    (out, has_errors(&findings))
}

/// An indented JSON array of flat objects, `[]` when empty.
fn json_items<T>(items: &[T], fields: impl Fn(&T) -> Vec<(&'static str, String)>) -> String {
    if items.is_empty() {
        return "[]".to_owned();
    }
    let objects: Vec<String> = items
        .iter()
        .map(|item| {
            let fields: Vec<String> = fields(item)
                .into_iter()
                .map(|(k, v)| format!("      \"{k}\": {v}"))
                .collect();
            format!("    {{\n{}\n    }}", fields.join(",\n"))
        })
        .collect();
    format!("[\n{}\n  ]", objects.join(",\n"))
}
