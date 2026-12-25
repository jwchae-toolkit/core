//! Install and run toolkit tools.
//! Each tool is the repo ORG/<name>. cargo builds it into $TK_HOME/bin, where TK_HOME defaults to
//! ${XDG_DATA_HOME:-~/.local/share}/tk, or %LOCALAPPDATA%\tk on Windows.

use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const ORG: &str = "https://github.com/jwchae-toolkit";
/// Name and description. Add a line here to publish a tool.
const TOOLS: [(&str, &str); 3] = [
    ("crop", "Render one region of a PDF page to PNG or JPEG."),
    ("lock", "Manage which session owns which file, so parallel sessions do not edit the same one."),
    ("miniskill", "Recommend skill documents for a task."),
];
const USAGE: &str = "usage:
  tk                            show tools and whether they are installed
  tk install <tool>... | all    install tools, or update them if installed
  tk update                     update tk and the installed tools
  tk uninstall <tool>... | all  remove tools
  tk <tool> [args...]           run a tool; run it without args for its usage";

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

fn show() {
    for (name, description) in TOOLS {
        let mark = if installed(name) { "[installed]" } else { "[ ]" };
        println!("  {name:<11} {mark:<12} {description}");
    }
    println!("\n{USAGE}");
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
    let root = tk.parent().and_then(Path::parent).unwrap_or_else(|| fail("tk is not in a bin folder"));
    // Windows cannot overwrite a running program, but can rename it.
    let old = tk.with_extension("exe.old");
    if cfg!(windows) {
        fs::rename(&tk, &old).unwrap_or_else(|e| fail(&format!("cannot replace tk: {e}")));
    }
    let done = try_cargo(root, &["install", "--locked", "--git", &format!("{ORG}/core"), "core"]);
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
