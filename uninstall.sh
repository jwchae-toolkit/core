#!/bin/sh
# Remove tk and every tool it installed.
#   curl -fsSL https://raw.githubusercontent.com/jwchae-toolkit/core/main/uninstall.sh | sh
set -eu

main() {
    command -v cargo >/dev/null || { echo "uninstall: cargo is required to remove tk" >&2; exit 1; }

    # Only what tk created, in case TK_HOME points to a folder with other files.
    data="${TK_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/tk}"
    # tools and installed.tsv are from older versions.
    rm -rf "$data/bin" "$data/.crates.toml" "$data/.crates2.json" "$data/tools" "$data/installed.tsv"
    rmdir "$data" 2>/dev/null || [ ! -e "$data" ] || echo "uninstall: kept $data, which has other files" >&2

    if cargo install --list | grep -q '^core v'; then
        cargo uninstall core
    fi

    found=$(command -v tk || true)
    [ -z "$found" ] || echo "uninstall: another tk remains at $found" >&2
    if [ -e "$HOME/.ssh/tk_lock" ]; then
        echo "uninstall: kept the ssh key ~/.ssh/tk_lock; if unused, delete it and its line in authorized_keys on the host" >&2
    fi
    echo "uninstalled tk; .tk.lock files in projects are kept"
}

main
