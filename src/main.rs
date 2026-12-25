//! Entry point for toolkit tools: create, install, uninstall, list, and run them.
//! Data lives in $TK_HOME, default ${XDG_DATA_HOME:-~/.local/share}/tk, or %LOCALAPPDATA%\tk on Windows:
//!   bin/<name>      installed binaries, run by `tk <name>`
//!   tools/<name>/   sources cloned from the GitHub org
//!   installed.tsv   <name>\t<source>\t<description>, source is a git URL or a local path
//! A tool's description is the first `//!` line of its src/main.rs, saved at install
//! time with the binary, so installed tools never read their source.

use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{exit, Command};

const USAGE: &str = "usage: tk <command>
  tk new <name>              create ./<name> from the template, with git and origin set
  tk install <name|path>...  build and install tools; a name is cloned from the GitHub org
  tk install                 reinstall every installed tool from its source
  tk uninstall <name>...     remove tools; a local source folder is kept
  tk list [term]             list tools, optionally only those whose name or description contains term
  tk <tool> [args...]        run a tool; run it without args for its usage
  data: $TK_HOME, default ${XDG_DATA_HOME:-~/.local/share}/tk, or %LOCALAPPDATA%\\tk on Windows";
const RESERVED: [&str; 5] = ["install", "list", "new", "tk", "uninstall"];
const ORG: &str = "https://github.com/jwchae-toolkit";
const TEMPLATE: [(&str, &str); 3] = [
    ("Cargo.toml", include_str!("../template/Cargo.toml")),
    (".gitignore", include_str!("../template/.gitignore")),
    ("src/main.rs", include_str!("../template/src/main.rs")),
];

fn fail(msg: &str) -> ! {
    eprintln!("tk: {msg}");
    exit(2);
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

fn home() -> PathBuf {
    if let Some(h) = env("TK_HOME") {
        return h.into();
    }
    if cfg!(windows) {
        return Path::new(&env("LOCALAPPDATA").unwrap_or_else(|| fail("LOCALAPPDATA is not set"))).join("tk");
    }
    let data = env("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| {
        Path::new(&env("HOME").unwrap_or_else(|| fail("HOME is not set"))).join(".local/share")
    });
    data.join("tk")
}

fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| fail(&format!("cannot read {}: {e}", p.display())))
}

fn write(p: &Path, text: &str) {
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir).unwrap_or_else(|e| fail(&format!("cannot create {}: {e}", dir.display())));
    }
    fs::write(p, text).unwrap_or_else(|e| fail(&format!("cannot write {}: {e}", p.display())));
}

fn run(cmd: &str, args: &[&str], dir: &Path) {
    let ok = Command::new(cmd)
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap_or_else(|e| fail(&format!("cannot run {cmd}: {e}")))
        .success();
    if !ok {
        fail(&format!("{cmd} {} failed in {}", args.join(" "), dir.display()));
    }
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !RESERVED.contains(&name)
}

/// installed.tsv as (name, source, description), sorted by name.
fn records() -> Vec<(String, String, String)> {
    let p = home().join("installed.tsv");
    if !p.exists() {
        return Vec::new();
    }
    read(&p)
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            Some((f.next()?.to_string(), f.next()?.to_string(), f.next().unwrap_or("").to_string()))
        })
        .collect()
}

fn save_record(name: &str, source: &str, desc: &str) {
    let mut recs: Vec<_> = records().into_iter().filter(|(n, _, _)| n != name).collect();
    recs.push((name.to_string(), source.to_string(), desc.to_string()));
    recs.sort();
    save_records(&recs);
}

fn save_records(recs: &[(String, String, String)]) {
    let text: String = recs.iter().map(|(n, s, d)| format!("{n}\t{s}\t{d}\n")).collect();
    write(&home().join("installed.tsv"), &text);
}

/// Run a tool in place of tk. Returns only on failure.
#[cfg(unix)]
fn exec(cmd: &mut Command) -> std::io::Error {
    std::os::unix::process::CommandExt::exec(cmd)
}

/// Windows has no exec, so wait for the tool and pass on its exit code.
#[cfg(not(unix))]
fn exec(cmd: &mut Command) -> std::io::Error {
    match cmd.status() {
        Ok(status) => exit(status.code().unwrap_or(2)),
        Err(e) => e,
    }
}

/// Installed tools: files in bin/, except unfinished copies.
fn tools() -> Vec<String> {
    let Ok(entries) = fs::read_dir(home().join("bin")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.metadata().is_ok_and(|m| m.is_file()))
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(EXE_SUFFIX).map(str::to_string))
        .filter(|n| !n.starts_with('.'))
        .collect();
    names.sort();
    names
}

fn list(term: Option<&str>) {
    let term = term.map(|t| t.to_lowercase());
    let recs = records();
    for name in tools() {
        let desc = recs.iter().find(|(n, _, _)| *n == name).map_or("", |(_, _, d)| d.as_str());
        let hay = format!("{name} {desc}").to_lowercase();
        if term.as_ref().map_or(true, |t| hay.contains(t.as_str())) {
            println!("{name:<12} {desc}");
        }
    }
}

/// Package name from Cargo.toml, which is also the binary name.
fn package_name(dir: &Path) -> String {
    read(&dir.join("Cargo.toml"))
        .lines()
        .find_map(|l| l.trim().strip_prefix("name = \"")?.strip_suffix('"').map(str::to_string))
        .unwrap_or_else(|| fail(&format!("no package name in {}/Cargo.toml", dir.display())))
}

/// Build, copy the binary into bin/, and return the description to record.
fn build(name: &str, dir: &Path) -> String {
    run("cargo", &["build", "--release", "--quiet"], dir);
    let bin = home().join("bin");
    fs::create_dir_all(&bin).unwrap_or_else(|e| fail(&format!("cannot create {}: {e}", bin.display())));
    // Copy then rename, so a running copy of the old binary is not overwritten in place.
    let tmp = bin.join(format!(".{name}.tmp"));
    let exe = format!("{name}{EXE_SUFFIX}");
    fs::copy(dir.join("target/release").join(&exe), &tmp)
        .unwrap_or_else(|e| fail(&format!("cannot copy {name}: {e}")));
    fs::rename(&tmp, bin.join(&exe)).unwrap_or_else(|e| fail(&format!("cannot install {name}: {e}")));
    println!("installed {name}");
    fs::read_to_string(dir.join("src/main.rs"))
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("//!").map(|d| d.trim().to_string())))
        .unwrap_or_default()
}

fn install_remote(name: &str, url: &str) {
    let dir = home().join("tools").join(name);
    if dir.exists() {
        run("git", &["pull", "--ff-only", "--quiet"], &dir);
    } else {
        let tools = home().join("tools");
        fs::create_dir_all(&tools).unwrap_or_else(|e| fail(&format!("cannot create {}: {e}", tools.display())));
        run("git", &["clone", "--quiet", url, name], &tools);
    }
    if package_name(&dir) != name {
        fail(&format!("{url} builds {}, not {name}", package_name(&dir)));
    }
    let desc = build(name, &dir);
    save_record(name, url, &desc);
}

fn install_local(path: &str) {
    let dir = fs::canonicalize(path)
        .unwrap_or_else(|e| fail(&format!("cannot open {path}: {e}; if it moved, install from the new path")));
    // Windows canonical paths start with \\?\, which cargo and git do not handle well.
    let dir = match dir.to_str().and_then(|d| d.strip_prefix(r"\\?\")) {
        Some(plain) if !plain.starts_with("UNC") => PathBuf::from(plain),
        _ => dir,
    };
    let name = package_name(&dir);
    if !valid_name(&name) {
        fail(&format!("invalid tool name {name} in {}", dir.display()));
    }
    let desc = build(&name, &dir);
    save_record(&name, &dir.to_string_lossy(), &desc);
}

fn install(args: &[&str]) {
    if args.is_empty() {
        let recs = records();
        if recs.is_empty() {
            fail("nothing installed");
        }
        for (name, source, _) in recs {
            if source.contains("://") {
                install_remote(&name, &source);
            } else {
                install_local(&source);
            }
        }
        return;
    }
    for arg in args {
        if arg.contains(std::path::is_separator) || *arg == "." || *arg == ".." {
            install_local(arg);
        } else if valid_name(arg) {
            install_remote(arg, &format!("{ORG}/{arg}.git"));
        } else {
            fail(&format!("invalid tool name: {arg}"));
        }
    }
}

fn uninstall(names: &[&str]) {
    let installed = tools();
    if let Some(name) = names.iter().find(|n| !installed.iter().any(|t| t == *n)) {
        fail(&format!("no such tool: {name} (see tk list)"));
    }
    for name in names {
        let check = |p: &Path, removed: std::io::Result<()>| match removed {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => fail(&format!("cannot remove {}: {e}", p.display())),
            _ => {}
        };
        let bin = home().join("bin").join(format!("{name}{EXE_SUFFIX}"));
        check(&bin, fs::remove_file(&bin));
        let source = home().join("tools").join(name);
        check(&source, fs::remove_dir_all(&source));
        let recs: Vec<_> = records().into_iter().filter(|(n, _, _)| n != name).collect();
        save_records(&recs);
        println!("uninstalled {name}");
    }
}

fn new(name: &str) {
    if !valid_name(name) {
        fail(&format!("invalid name: {name}"));
    }
    let dir = PathBuf::from(name);
    if dir.exists() {
        fail(&format!("{name} already exists"));
    }
    for (file, text) in TEMPLATE {
        write(&dir.join(file), &text.replace("NAME", name));
    }
    run("git", &["init", "--quiet", "-b", "main"], &dir);
    run("git", &["remote", "add", "origin", &format!("{ORG}/{name}.git")], &dir);
    println!("created {name}; install with: tk install ./{name}");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["new", name] => new(name),
        ["install", rest @ ..] => install(rest),
        ["uninstall", names @ ..] if !names.is_empty() => uninstall(names),
        ["list"] => list(None),
        ["list", term] => list(Some(term)),
        [cmd, rest @ ..] if !RESERVED.contains(cmd) => {
            if !tools().iter().any(|t| t == cmd) {
                fail(&format!("no such tool: {cmd} (see tk list)"));
            }
            let bin = home().join("bin").join(format!("{cmd}{EXE_SUFFIX}"));
            let err = exec(Command::new(&bin).args(rest));
            fail(&format!("cannot run {}: {err}", bin.display()));
        }
        _ => {
            eprintln!("{USAGE}");
            exit(2);
        }
    }
}
