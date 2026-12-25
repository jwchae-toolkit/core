//! Install and run toolkit tools.
//! Each tool is the repo ORG/<name>. cargo builds it into $TK_HOME/bin, where TK_HOME defaults to
//! ${XDG_DATA_HOME:-~/.local/share}/tk, or %LOCALAPPDATA%\tk on Windows.

use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::io::{stdout, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const ORG: &str = "https://github.com/jwchae-toolkit";
/// Name and description, the same as that of the GitHub repo. Add a line here to publish a tool.
const TOOLS: [(&str, &str); 3] = [
    ("crop", "Precise figure crops from PDF pages for agent workflows"),
    ("lock", "Simple file locks for parallel agent sessions & multiple machines"),
    ("miniskill", "Succinct agent skills for human-interpretability & high reusability"),
];
const USAGE: &str = "usage:
  tk                            show tools, whether they are installed, and available updates
  tk install <tool>... | all    install tools, or update them if installed
  tk update                     update tk and the installed tools
  tk uninstall <tool>... | all  remove tools
  tk <tool> [args...]           run a tool; run it without args for its usage";

/// Where descriptions start in USAGE.
const USAGE_COLUMN: usize = 32;

fn fail(msg: &str) -> ! {
    eprintln!("tk: {msg}");
    exit(2);
}

fn env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn home() -> PathBuf {
    let data = || match cfg!(windows) {
        true => env("LOCALAPPDATA"),
        false => env("XDG_DATA_HOME").or_else(|| Some(env("HOME")?.join(".local/share"))),
    };
    env("TK_HOME")
        .or_else(|| Some(data()?.join("tk")))
        .unwrap_or_else(|| fail("cannot find the data folder; set TK_HOME"))
}

fn binary(tool: &str) -> PathBuf {
    home().join("bin").join(format!("{tool}{EXE_SUFFIX}"))
}

fn installed(tool: &str) -> bool {
    binary(tool).is_file()
}

const BOLD: &str = "1";
const DIM: &str = "2";
const GREEN: &str = "1;32";
const YELLOW: &str = "1;33";
const CYAN: &str = "36";

/// Color text, but only for a person at a terminal that supports it.
fn paint(color: &str, text: &str) -> String {
    // The old Windows console prints color codes as text; Windows Terminal sets WT_SESSION.
    let supported = !cfg!(windows) || env("WT_SESSION").is_some();
    if supported && stdout().is_terminal() && env("NO_COLOR").is_none() {
        format!("\x1b[{color}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

fn show() {
    let width = TOOLS.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    for (name, description) in TOOLS {
        let name_column = format!("{name:<width$}");
        if installed(name) {
            println!(" [{}] {} {description}", paint(GREEN, "V"), paint(BOLD, &name_column));
        } else {
            println!(" [ ] {name_column} {}", paint(DIM, description));
        }
    }
    println!();
    for line in USAGE.lines() {
        match line.split_at_checked(USAGE_COLUMN) {
            Some((command, description)) => println!("{}{}", paint(CYAN, command), paint(DIM, description)),
            None => println!("{}", paint(BOLD, line)),
        }
    }
    show_updates();
}

/// Commit that cargo installed into root, from its own record:
///   "<package> <version> (git+<url>#<commit>)" = [...]
/// None if it was not installed from git.
fn installed_commit(root: &Path, package: &str) -> Option<String> {
    let record = fs::read_to_string(root.join(".crates.toml")).ok()?;
    let line = record.lines().find(|l| l.starts_with(&format!("\"{package} ")))?;
    Some(line.split_once('#')?.1.split_once(')')?.0.to_string())
}

/// Latest commit on GitHub, from what git itself reads: `...<commit> HEAD...`. Unlike the
/// GitHub API, this has no hourly limit.
fn latest_commit(repo: &str) -> Option<String> {
    let url = format!("{ORG}/{repo}/info/refs?service=git-upload-pack");
    let out = Command::new("curl").args(["-fsL", "--max-time", "3", &url]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let (before, _) = text.split_once(" HEAD")?;
    before.get(before.len().checked_sub(40)?..).map(str::to_string)
}

fn show_updates() {
    let mut current: Vec<(&str, String)> = TOOLS
        .iter()
        .filter(|(name, _)| installed(name))
        .filter_map(|(name, _)| Some((*name, installed_commit(&home(), name)?)))
        .collect();
    current.extend(tk_root().and_then(|root| Some(("core", installed_commit(&root, "core")?))));

    // All at once, so the wait is that of the slowest.
    let checks: Vec<_> = current
        .into_iter()
        .map(|(repo, commit)| (repo, commit, std::thread::spawn(move || latest_commit(repo))))
        .collect();
    let mut outdated = Vec::new();
    let mut failed = false;
    for (repo, commit, check) in checks {
        match check.join().ok().flatten() {
            Some(latest) if latest != commit => outdated.push(if repo == "core" { "tk" } else { repo }),
            Some(_) => {}
            None => failed = true,
        }
    }
    if !outdated.is_empty() {
        let notice = format!("update available: {}; run tk update", outdated.join(", "));
        println!("\n{}", paint(YELLOW, &notice));
    }
    if failed {
        eprintln!("\ntk: cannot check for updates");
    }
}

/// Folder that tk was installed into, the parent of its bin.
fn tk_root() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.parent()?.to_path_buf())
}

/// Check names against TOOLS. `all` means every tool.
fn select<'a>(names: &[&'a str]) -> Vec<&'a str> {
    if names == &["all"] {
        return TOOLS.iter().map(|(name, _)| *name).collect();
    }
    if let Some(name) = names.iter().find(|n| !TOOLS.iter().any(|(tool, _)| tool == *n)) {
        fail(&format!("no such tool: {name}; run tk to see tools"));
    }
    names.to_vec()
}

fn cargo(root: &Path, args: &[&str]) {
    if !try_cargo(root, args) {
        fail(&format!("cargo {} failed", args.join(" ")));
    }
}

fn try_cargo(root: &Path, args: &[&str]) -> bool {
    // With bin in PATH, cargo does not advise adding it; tools run through tk.
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::join_paths(std::env::split_paths(&path).chain([root.join("bin")]));
    let status = Command::new("cargo")
        .args(args)
        .arg("--root")
        .arg(root)
        .env("PATH", path.unwrap_or_else(|e| fail(&format!("invalid PATH: {e}"))))
        .status();
    match status {
        Ok(status) => status.success(),
        Err(e) => {
            eprintln!("tk: cannot run cargo: {e}");
            false
        }
    }
}

fn install(names: &[&str]) {
    for name in select(names) {
        cargo(&home(), &["install", "--locked", "--git", &format!("{ORG}/{name}"), name]);
    }
}

fn update() {
    let tools: Vec<&str> = TOOLS.iter().map(|(name, _)| *name).filter(|name| installed(name)).collect();
    install(&tools);

    let tk = std::env::current_exe().unwrap_or_else(|e| fail(&format!("cannot find tk: {e}")));
    let root = tk_root().unwrap_or_else(|| fail("tk is not in a bin folder"));
    // Windows cannot overwrite a running program, but can rename it.
    let old = tk.with_extension("exe.old");
    if cfg!(windows) {
        fs::rename(&tk, &old).unwrap_or_else(|e| fail(&format!("cannot replace tk: {e}")));
    }
    let done = try_cargo(&root, &["install", "--locked", "--git", &format!("{ORG}/core"), "core"]);
    // cargo leaves it missing if it failed or found nothing new.
    if cfg!(windows) && !tk.exists() {
        fs::rename(&old, &tk).unwrap_or_else(|e| fail(&format!("cannot restore {}: {e}", tk.display())));
    }
    if !done {
        fail("cannot update tk");
    }
}

fn uninstall(names: &[&str]) {
    let mut tools = select(names);
    if names == &["all"] {
        tools.retain(|name| installed(name));
    }
    if let Some(name) = tools.iter().find(|name| !installed(name)) {
        fail(&format!("{name} is not installed"));
    }
    if !tools.is_empty() {
        cargo(&home(), &[&["uninstall"], tools.as_slice()].concat());
    }
}

/// Run a tool in place of tk. Returns only on failure.
#[cfg(unix)]
fn exec(tool: &Path, args: &[&str]) -> std::io::Error {
    std::os::unix::process::CommandExt::exec(Command::new(tool).args(args))
}

/// Windows has no exec, so wait for the tool and pass on its exit code.
#[cfg(not(unix))]
fn exec(tool: &Path, args: &[&str]) -> std::io::Error {
    match Command::new(tool).args(args).status() {
        Ok(status) => exit(status.code().unwrap_or(2)),
        Err(e) => e,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] => show(),
        ["install", names @ ..] if !names.is_empty() => install(names),
        ["uninstall", names @ ..] if !names.is_empty() => uninstall(names),
        ["update"] => update(),
        ["install" | "uninstall" | "update", ..] | ["-h" | "--help"] => {
            eprintln!("{USAGE}");
            exit(2);
        }
        [name, args @ ..] => {
            if !TOOLS.iter().any(|(tool, _)| tool == name) {
                fail(&format!("no such tool: {name}; run tk to see tools"));
            }
            if !installed(name) {
                fail(&format!("{name} is not installed; run tk install {name}"));
            }
            let e = exec(&binary(name), args);
            fail(&format!("cannot run {name}: {e}"));
        }
    }
}
