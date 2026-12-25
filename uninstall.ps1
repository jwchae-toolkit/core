# Remove tk and every tool it installed.
#   irm https://raw.githubusercontent.com/jwchae-toolkit/core/main/uninstall.ps1 | iex
# Errors use throw, because exit would close the user's terminal.
$ErrorActionPreference = "Stop"

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw "cargo is required to remove tk" }

# Only what tk created, in case TK_HOME points to a folder with other files.
$data = if ($env:TK_HOME) { $env:TK_HOME } else { Join-Path $env:LOCALAPPDATA "tk" }
# tools and installed.tsv are from older versions.
foreach ($name in "bin", ".crates.toml", ".crates2.json", "tools", "installed.tsv") {
    $path = Join-Path $data $name
    if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Recurse -Force }
}
if (Test-Path -LiteralPath $data) {
    if (Get-ChildItem -LiteralPath $data -Force) { Write-Warning "kept $data, which has other files" }
    else { Remove-Item -LiteralPath $data }
}

if (cargo install --list | Select-String "^core v") {
    cargo uninstall core
    if ($LASTEXITCODE -ne 0) { throw "cannot remove tk" }
}

# Left by tk update, which cannot delete itself while running.
$cargoRoot = if ($env:CARGO_INSTALL_ROOT) { $env:CARGO_INSTALL_ROOT }
    elseif ($env:CARGO_HOME) { $env:CARGO_HOME }
    else { Join-Path $HOME ".cargo" }
$old = Join-Path (Join-Path $cargoRoot "bin") "tk.exe.old"
if (Test-Path -LiteralPath $old) { Remove-Item -LiteralPath $old }

$found = Get-Command tk -ErrorAction SilentlyContinue
if ($found) { Write-Warning "another tk remains at $($found.Source)" }
if (Test-Path (Join-Path $HOME ".ssh/tk_lock")) {
    Write-Warning "kept the ssh key ~/.ssh/tk_lock; if unused, delete it and its line in authorized_keys on the host"
}
Write-Output "uninstalled tk; .tk.lock files in projects are kept"
