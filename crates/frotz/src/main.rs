//! `frotz`: design tools for Grue games. See `docs/frotz.md`.
use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(frotz::cli::main(std::env::args_os()))
}
