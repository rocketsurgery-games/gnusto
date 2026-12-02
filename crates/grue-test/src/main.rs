//! `grue-test PATH [-q] [-v] [--trace DIR] [--trace-full-state]`
use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(grue_test::cli::main(std::env::args_os()))
}
