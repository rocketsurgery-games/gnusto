//! `filfre`: illustrations for Grue games. See `docs/filfre.md`.
use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(filfre::cli::main(std::env::args_os()))
}
