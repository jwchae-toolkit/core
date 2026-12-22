//! One-line purpose of the tool.

use std::process::exit;

const USAGE: &str = "usage: tk NAME <args>";

fn fail(msg: &str) -> ! {
    eprintln!("tk NAME: {msg}");
    exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("{USAGE}");
        exit(2);
    }
    fail("not implemented");
}
