//! Entry point for toolkit tools: list, create, and run them.
//! Tools are binaries at ~/toolkit/<name>, built from ~/toolkit/src/<name>.
//! A tool's description is the first `//!` line of its src/main.rs.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const USAGE: &str = "usage: tk <command>
  tk list [term]        list tools, optionally only those whose name or description contains term
  tk new <name>         create ~/toolkit/src/<name> from the template, with git and origin set
  tk <tool> [args...]   run a tool; run it without args for its usage";
const RESERVED: [&str; 4] = ["list", "new", "tk", "template"];
const ORG: &str = "https://github.com/jwchae-toolkit";

fn fail(msg: &str) -> ! {
    eprintln!("tk: {msg}");
    exit(2);
}

fn root() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| fail("HOME is not set"));
    Path::new(&home).join("toolkit")
}

fn description(name: &str) -> String {
    let main = root().join("src").join(name).join("src/main.rs");
    fs::read_to_string(main)
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("//!").map(|d| d.trim().to_string())))
        .unwrap_or_default()
}

/// Installed tools: executable files directly under ~/toolkit, except tk itself.
/// `tk <tool>` runs only names listed here.
fn tools() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root())
        .unwrap_or_else(|e| fail(&format!("cannot read {}: {e}", root().display())))
        .filter_map(|e| e.ok())
        .filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n != "tk")
        .collect();
    names.sort();
    names
}

fn list(term: Option<&str>) {
    let term = term.map(|t| t.to_lowercase());
    for name in tools() {
        let desc = description(&name);
        let hay = format!("{name} {desc}").to_lowercase();
        if term.as_ref().map_or(true, |t| hay.contains(t.as_str())) {
            println!("{name:<12} {desc}");
        }
    }
}

fn run(cmd: &str, args: &[&str], dir: &Path) {
    let ok = Command::new(cmd)
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap_or_else(|e| fail(&format!("cannot run {cmd}: {e}")))
        .success();
    if !ok {
        fail(&format!("{cmd} {} failed", args.join(" ")));
    }
}

fn new(name: &str) {
    let valid = !name.is_empty()
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid || RESERVED.contains(&name) {
        fail(&format!("invalid name: {name}"));
    }
    let src = root().join("src");
    let dir = src.join(name);
    if dir.exists() {
        fail(&format!("{} already exists", dir.display()));
    }
    run("cp", &["-r", "template", name], &src);
    for f in ["Cargo.toml", "Makefile", "src/main.rs"] {
        let p = dir.join(f);
        let text = fs::read_to_string(&p).unwrap_or_else(|e| fail(&format!("cannot read {}: {e}", p.display())));
        fs::write(&p, text.replace("NAME", name)).unwrap_or_else(|e| fail(&format!("cannot write {}: {e}", p.display())));
    }
    run("git", &["init", "-q", "-b", "main"], &dir);
    run("git", &["remote", "add", "origin", &format!("{ORG}/{name}.git")], &dir);
    println!("{}", dir.display());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] => {
            eprintln!("{USAGE}");
            exit(2);
        }
        ["list"] => list(None),
        ["list", term] => list(Some(term)),
        ["new", name] => new(name),
        [cmd, rest @ ..] if !RESERVED.contains(cmd) => {
            if !tools().iter().any(|t| t == cmd) {
                fail(&format!("no such tool: {cmd} (see tk list)"));
            }
            let bin = root().join(cmd);
            let err = Command::new(&bin).args(rest).exec();
            fail(&format!("cannot run {}: {err}", bin.display()));
        }
        _ => {
            eprintln!("{USAGE}");
            exit(2);
        }
    }
}
