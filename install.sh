#!/bin/sh
# Build and install tk from source, then the given tools. Run again to update.
#   curl -fsSL https://raw.githubusercontent.com/jwchae-toolkit/core/main/install.sh | sh -s -- <tool>...
set -eu

fail() {
    echo "install: $1" >&2
    exit 1
}

# A function, so a partly downloaded script does nothing.
main() {
    command -v git >/dev/null || fail "git is required; install it with your package manager"
    command -v cargo >/dev/null || fail "Rust is required; install it from https://rustup.rs and open a new terminal"

    cargo install --locked --git https://github.com/jwchae-toolkit/core core
    bin="${CARGO_INSTALL_ROOT:-${CARGO_HOME:-$HOME/.cargo}}/bin"
    [ $# -eq 0 ] || "$bin/tk" install "$@"

    found=$(command -v tk || true)
    if [ -z "$found" ]; then
        echo "install: add tk to PATH: export PATH=\"$bin:\$PATH\"" >&2
    elif [ "$found" != "$bin/tk" ]; then
        echo "install: installed $bin/tk, but tk runs $found" >&2
    fi
}

main "$@"
