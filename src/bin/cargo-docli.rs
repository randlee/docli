//! `cargo docli` entry point — same argv surface as the `docli` binary.

use docli::cli;

fn main() {
    let mut args = std::env::args_os();
    let program = args.next().unwrap_or_default();
    let mut remaining = args.peekable();
    if remaining.peek().is_some_and(|arg| arg == "docli") {
        remaining.next();
    }
    cli::run_with_args("cargo docli", std::iter::once(program).chain(remaining));
}
