# Build and install tk from source, then the given tools. Run again to update.
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/jwchae-toolkit/core/main/install.ps1))) <tool>...
# Errors use throw, because exit would close the user's terminal.
$ErrorActionPreference = "Stop"

if (-not (Get-Command git -ErrorAction SilentlyContinue)) {
    throw "git is required; install it from https://git-scm.com"
}
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust is required; install it from https://rustup.rs and open a new terminal"
}

cargo install --locked --git https://github.com/jwchae-toolkit/core core
if ($LASTEXITCODE -ne 0) { throw "cannot build tk" }

$root = if ($env:CARGO_INSTALL_ROOT) { $env:CARGO_INSTALL_ROOT }
    elseif ($env:CARGO_HOME) { $env:CARGO_HOME }
    else { Join-Path $HOME ".cargo" }
$tk = Join-Path (Join-Path $root "bin") "tk.exe"
if ($args.Count -gt 0) {
    & $tk install @args
    if ($LASTEXITCODE -ne 0) { throw "cannot install tools" }
}

$found = Get-Command tk -ErrorAction SilentlyContinue
if (-not $found) {
    Write-Warning "add $(Split-Path $tk) to PATH"
} elseif ($found.Source -ne $tk) {
    Write-Warning "installed $tk, but tk runs $($found.Source)"
}
