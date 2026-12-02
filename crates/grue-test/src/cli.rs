//! The `grue-test` command: a port of `src/grue/test/cli.py`.
//!
//! ```text
//! grue-test PATH... [-q] [-v] [--no-color] [--trace DIR] [--trace-full-state]
//! ```
//!
//! `PATH` is a directory (every `*.test.grue` under it), a test file, or a
//! world file. A test file next to `world.grue` or `<dirname>.grue` runs
//! against the directory as one multi-file world; otherwise against the
//! sibling `<name>.grue`.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io::IsTerminal;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;

use clap::Parser;
use grue::{Game, load_dir};

use crate::dsl::{TestResult, TestSuiteResult, run_tests};
use crate::trace::TraceWriter;

/// Command line of `grue-test`.
#[derive(Parser, Debug)]
#[command(name = "grue-test", about = "Run Grue-native tests")]
pub struct Args {
    /// World files, test files, or directories to test.
    #[arg(required = true)]
    pub paths: Vec<PathBuf>,
    /// Show all test names, not just failures.
    #[arg(short, long)]
    pub verbose: bool,
    /// Only show summary.
    #[arg(short, long)]
    pub quiet: bool,
    /// Disable colored output.
    #[arg(long)]
    pub no_color: bool,
    /// Write a deterministic per-step JSONL trace (one file per test file,
    /// path mirrored under DIR). See docs/conformance.md.
    #[arg(long, value_name = "DIR")]
    pub trace: Option<PathBuf>,
    /// With --trace, inline the full canonical state dump in every step.
    #[arg(long, requires = "trace")]
    pub trace_full_state: bool,
}

const GREEN: &str = "\x1b[92m";
const RED: &str = "\x1b[91m";
const YELLOW: &str = "\x1b[93m";
const CYAN: &str = "\x1b[96m";
const BOLD: &str = "\x1b[1m";
const RESET: &str = "\x1b[0m";

fn colorize(text: &str, color: &str, use_color: bool) -> String {
    if use_color {
        format!("{color}{text}{RESET}")
    } else {
        text.to_owned()
    }
}

/// The directory of `test_file` if it holds a main world file (`world.grue`
/// or `<dirname>.grue`), to be loaded as a multi-file world.
fn directory_world(test_file: &Path) -> Option<PathBuf> {
    let dir = test_file.parent()?;
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let dirname = fs::canonicalize(dir)
        .ok()
        .and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    if dir.join("world.grue").exists() || dir.join(format!("{dirname}.grue")).exists() {
        Some(dir.to_path_buf())
    } else {
        None
    }
}

/// A test file's single-file world: `x.test.grue` -> `x.grue`.
fn sibling_world(test_file: &Path) -> PathBuf {
    let name = test_file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned());
    let name = name.unwrap_or_default().replace(".test.grue", ".grue");
    test_file.with_file_name(name)
}

/// Directories never searched for tests: build output, tooling, and
/// `fixtures` (copies of games and deliberately failing worlds used to test
/// the tools; name one on the command line to run it).
const SKIPPED_DIRS: [&str; 6] = [
    "target",
    ".git",
    ".venv",
    "node_modules",
    "__pycache__",
    "fixtures",
];

fn collect_tests(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            let skip = path
                .file_name()
                .is_some_and(|n| SKIPPED_DIRS.contains(&n.to_string_lossy().as_ref()));
            if !skip {
                collect_tests(&path, out);
            }
        } else if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().ends_with(".test.grue"))
        {
            out.push(path);
        }
    }
}

/// The `(world, test file)` pairs to run for `paths`. The world may be a
/// directory.
#[must_use]
pub fn find_test_files(paths: &[PathBuf]) -> Vec<(PathBuf, PathBuf)> {
    let mut pairs = Vec::new();
    for path in paths {
        if path.is_file() {
            if path.extension().is_none_or(|e| e != "grue") {
                continue;
            }
            let is_test = path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with(".test.grue"));
            if is_test {
                if let Some(dir) = directory_world(path) {
                    pairs.push((dir, path.clone()));
                } else {
                    let world = sibling_world(path);
                    if world.exists() {
                        pairs.push((world, path.clone()));
                    } else {
                        eprintln!("Warning: No world file for {}", path.display());
                    }
                }
            } else {
                let test = path.with_extension("test.grue");
                if test.exists() {
                    pairs.push((path.clone(), test));
                } else {
                    eprintln!("Warning: No test file for {}", path.display());
                }
            }
        } else if path.is_dir() {
            let mut tests = Vec::new();
            collect_tests(path, &mut tests);
            for test in tests {
                if let Some(dir) = directory_world(&test) {
                    pairs.push((dir, test));
                } else {
                    let world = sibling_world(&test);
                    if world.exists() {
                        pairs.push((world, test));
                    }
                }
            }
        }
    }
    pairs
}

/// The test file's path relative to the cwd, with no `..` or root parts: the
/// `test_file` field of a trace and the path mirrored under the trace
/// directory.
fn trace_relpath(test: &Path) -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    let abs = if test.is_absolute() {
        test.to_path_buf()
    } else {
        cwd.join(test)
    };
    let rel = relative_to(&abs, &cwd);
    rel.components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .collect()
}

/// `path` relative to `base` (both absolute), using `..` where needed.
fn relative_to(path: &Path, base: &Path) -> PathBuf {
    fn clean(p: &Path) -> Vec<Component<'_>> {
        let mut out: Vec<Component<'_>> = Vec::new();
        for c in p.components() {
            match c {
                Component::CurDir => {}
                Component::ParentDir => {
                    if matches!(out.last(), Some(Component::Normal(_))) {
                        out.pop();
                    } else {
                        out.push(c);
                    }
                }
                other => out.push(other),
            }
        }
        out
    }
    let (p, b) = (clean(path), clean(base));
    let common = p.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out = PathBuf::new();
    for _ in common..b.len() {
        out.push("..");
    }
    for c in &p[common..] {
        out.push(c.as_os_str());
    }
    out
}

fn print_result(result: &TestResult, use_color: bool) {
    let status = if result.passed {
        colorize("PASS", GREEN, use_color)
    } else if result.error.is_some() {
        colorize("ERROR", YELLOW, use_color)
    } else {
        colorize("FAIL", RED, use_color)
    };
    println!("  [{status}] {}", result.name);
    if let Some(error) = &result.error {
        println!("         {} {error}", colorize("Error:", YELLOW, use_color));
    }
    for failure in &result.failures {
        println!("         {} {failure}", colorize("-", RED, use_color));
    }
}

fn print_suite(suite: &TestSuiteResult, args: &Args, use_color: bool) {
    let world_name = Path::new(&suite.world_path)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !args.quiet {
        println!(
            "\n{}",
            colorize(
                &format!("Testing {world_name}"),
                &format!("{BOLD}{CYAN}"),
                use_color
            )
        );
    }
    for result in &suite.results {
        if args.verbose || !result.passed {
            print_result(result, use_color);
        }
    }
    let (passed, total) = (suite.passed(), suite.total());
    let summary = if passed == total {
        colorize(&format!("✓ {passed}/{total} passed"), GREEN, use_color)
    } else {
        let failed = suite.failed() + suite.errored();
        colorize(
            &format!("✗ {passed}/{total} passed, {failed} failed"),
            RED,
            use_color,
        )
    };
    if !args.quiet || passed != total {
        println!("  {summary}");
    }
}

/// Loads a world file or directory.
fn load_world(path: &Path) -> Result<Game, String> {
    let world = if path.is_dir() {
        load_dir(path).map_err(|e| e.to_string())?
    } else {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        // Built-ins are merged as for a directory.
        grue::load_sources(&[(
            &path.to_string_lossy(),
            &text.replace("\r\n", "\n").replace('\r', "\n"),
        )])
        .map_err(|e| e.to_string())?
    };
    Game::new(world).map_err(|e| e.to_string())
}

/// Runs the command; the process's exit code.
#[must_use]
pub fn main(args: impl IntoIterator<Item = OsString>) -> u8 {
    let args = Args::parse_from(args);
    let use_color = !args.no_color && std::io::stdout().is_terminal();
    let pairs = find_test_files(&args.paths);
    if pairs.is_empty() {
        eprintln!("No test files found");
        return 1;
    }

    let (mut passed, mut failed, mut errored) = (0usize, 0usize, 0usize);
    let mut games: HashMap<PathBuf, Result<Rc<Game>, String>> = HashMap::new();
    for (world_path, test_path) in &pairs {
        let game = games
            .entry(world_path.clone())
            .or_insert_with(|| load_world(world_path).map(Rc::new));
        let outcome = game.clone().and_then(|game| {
            let source = fs::read_to_string(test_path)
                .map_err(|e| format!("{}: {e}", test_path.display()))?;
            let rel = trace_relpath(test_path);
            let tracer = args.trace.as_ref().map(|_| {
                TraceWriter::new(
                    &rel.to_string_lossy().replace('\\', "/"),
                    args.trace_full_state,
                )
            });
            let (suite, tracer) = run_tests(
                game,
                &world_path.to_string_lossy(),
                &test_path.to_string_lossy(),
                &source,
                tracer,
            )
            .map_err(|e| e.to_string())?;
            if let (Some(dir), Some(tracer)) = (&args.trace, tracer) {
                let name = rel
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let out = dir
                    .join(rel.parent().unwrap_or(Path::new("")))
                    .join(name.strip_suffix(".grue").unwrap_or(&name).to_owned() + ".jsonl");
                if let Some(parent) = out.parent() {
                    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
                }
                fs::write(&out, tracer.into_text())
                    .map_err(|e| format!("{}: {e}", out.display()))?;
            }
            Ok(suite)
        });
        match outcome {
            Ok(suite) => {
                print_suite(&suite, &args, use_color);
                passed += suite.passed();
                failed += suite.failed();
                errored += suite.errored();
            }
            Err(message) => {
                eprintln!(
                    "\n{} loading {}: {message}",
                    colorize("Error", RED, use_color),
                    world_path.display()
                );
                errored += 1;
            }
        }
    }

    if pairs.len() > 1 {
        let total = passed + failed + errored;
        let summary = if failed + errored == 0 {
            colorize(
                &format!("\n✓ All {passed} tests passed"),
                &format!("{GREEN}{BOLD}"),
                use_color,
            )
        } else {
            colorize(
                &format!("\n✗ {passed}/{total} passed, {} failed", failed + errored),
                &format!("{RED}{BOLD}"),
                use_color,
            )
        };
        println!("{summary}");
    }
    u8::from(failed + errored != 0)
}
