#!/usr/bin/env bash
# setup-claude.sh — install the Claude Code CLI that frms' Build/agent panes use.
#
# Claude Code ships via npm, not as a distro package, so an .rpm/.deb install of
# frms can't pull it in automatically. This one-shot helper does the whole setup:
#   1. installs Node.js + npm (via the system package manager) if missing,
#   2. installs Claude Code globally (npm install -g @anthropic-ai/claude-code),
#   3. offers the one-time interactive sign-in.
#
# It ships in the package as `frms-setup-claude` and is also invoked by
# install.sh, so this file is the single source of truth for the flow.
#
# Re-running it is safe: present components are detected and skipped.

set -euo pipefail

CLAUDE_PKG="@anthropic-ai/claude-code"

detect_pkg_manager() {
    if   command -v apt-get    &>/dev/null; then echo apt
    elif command -v dnf        &>/dev/null; then echo dnf
    elif command -v rpm-ostree &>/dev/null; then echo rpm-ostree
    elif command -v pacman     &>/dev/null; then echo pacman
    elif command -v zypper     &>/dev/null; then echo zypper
    elif command -v brew       &>/dev/null; then echo brew
    else echo ""; fi
}

# Distro package(s) providing node + npm for the given manager.
node_pkgs() {
    case "$1" in
        apt|dnf|rpm-ostree|zypper|pacman) echo "nodejs npm" ;;
        brew)                             echo "node" ;;
        *)                                echo "" ;;
    esac
}

install_pkgs() {
    local mgr="$1"; shift
    case "$mgr" in
        apt)        sudo apt-get update -qq && sudo apt-get install -y "$@" ;;
        dnf)        sudo dnf install -y "$@" ;;
        rpm-ostree) sudo rpm-ostree install --idempotent --allow-inactive "$@" ;;
        pacman)     sudo pacman -S --needed --noconfirm "$@" ;;
        zypper)     sudo zypper --non-interactive install "$@" ;;
        brew)       brew install "$@" ;;
    esac
}

# ── user-local install (no root, no reboot) ───────────────────────────────
# Used when frms requests it via FRMS_USER_LOCAL=1 — the in-app "Yes, Install
# Claude Code" button. On an atomic/immutable host (e.g. Fedora Silverblue +
# COSMIC) layering Node via rpm-ostree would need a reboot; instead everything
# lands under ~/.frms, with thin symlinks in ~/.local/bin (already on PATH) so
# both frms and the user's own shells find node + claude. Nothing touches the
# system: no root, no package manager, no reboot. Works on any Linux, so the
# in-app installer uses it everywhere.
NODE_SERIES="${FRMS_NODE_SERIES:-v22.x}"   # Node LTS series to fetch
FRMS_HOME="$HOME/.frms"
FRMS_NODE_DIR="$FRMS_HOME/node"
FRMS_NPM_PREFIX="$FRMS_HOME/npm"
LOCAL_BIN="$HOME/.local/bin"

node_tarball_arch() {
    case "$(uname -m)" in
        x86_64)        echo x64 ;;
        aarch64|arm64) echo arm64 ;;
        *)             echo "" ;;
    esac
}

ensure_user_local_node() {
    [ -x "$FRMS_NODE_DIR/bin/node" ] && return 0
    local arch base tarball
    arch="$(node_tarball_arch)"
    [ -n "$arch" ] || { echo "unsupported CPU arch $(uname -m) for a user-local Node install" >&2; return 1; }
    base="https://nodejs.org/dist/latest-$NODE_SERIES"
    echo "Fetching Node.js ($NODE_SERIES, linux-$arch) into $FRMS_NODE_DIR …"
    tarball="$(curl -fsSL "$base/" | grep -oE "node-v[0-9.]+-linux-$arch\.tar\.xz" | head -1)"
    [ -n "$tarball" ] || { echo "couldn't find a Node.js download at $base/" >&2; return 1; }
    mkdir -p "$FRMS_NODE_DIR"
    curl -fL "$base/$tarball" -o "$FRMS_HOME/$tarball" || { echo "Node.js download failed" >&2; return 1; }
    tar -xJf "$FRMS_HOME/$tarball" -C "$FRMS_NODE_DIR" --strip-components=1
    rm -f "$FRMS_HOME/$tarball"
}

user_local_setup() {
    mkdir -p "$FRMS_HOME" "$LOCAL_BIN"
    if command -v claude &>/dev/null && [ -x "$LOCAL_BIN/claude" ]; then
        echo "Claude Code is already installed ($(command -v claude)). ✓"
        return 0
    fi
    ensure_user_local_node || return 1
    export PATH="$FRMS_NODE_DIR/bin:$PATH"
    echo "Installing Claude Code into $FRMS_NPM_PREFIX (no root needed) …"
    "$FRMS_NODE_DIR/bin/npm" install -g --prefix "$FRMS_NPM_PREFIX" "$CLAUDE_PKG" \
        || { echo "npm install of Claude Code failed" >&2; return 1; }
    # Thin symlinks in ~/.local/bin (on the default PATH) so frms' host probe and
    # the user's shells resolve node + claude without any PATH edits.
    ln -sf "$FRMS_NODE_DIR/bin/node"     "$LOCAL_BIN/node"
    ln -sf "$FRMS_NODE_DIR/bin/npm"      "$LOCAL_BIN/npm"
    ln -sf "$FRMS_NODE_DIR/bin/npx"      "$LOCAL_BIN/npx"
    ln -sf "$FRMS_NPM_PREFIX/bin/claude" "$LOCAL_BIN/claude"
    if [ -x "$LOCAL_BIN/claude" ]; then
        echo "Claude Code installed ($LOCAL_BIN/claude). ✓"
        case ":$PATH:" in
            *":$LOCAL_BIN:"*) : ;;
            *) echo "Note: add $LOCAL_BIN to your PATH to run 'claude' directly from a terminal." ;;
        esac
    else
        echo "⚠ Claude Code did not land in $LOCAL_BIN — see the output above." >&2
        return 1
    fi
}

echo "── Claude Code setup ────────────────────────────────────────────────"

if [ "${FRMS_USER_LOCAL:-}" = 1 ]; then
    # frms in-app installer: user-local, no root, no reboot.
    user_local_setup || exit 1
elif command -v claude &>/dev/null; then
    echo "Claude Code is already installed ($(command -v claude)). ✓"
else
    mgr="$(detect_pkg_manager)"

    # Ensure Node.js / npm first — Claude Code is an npm global.
    if ! command -v npm &>/dev/null; then
        pkgs="$(node_pkgs "$mgr")"
        if [ -z "$mgr" ] || [ -z "$pkgs" ]; then
            echo "Node.js/npm not found and no known package manager to install them."
            echo "Install Node 18+ manually, then:  sudo npm install -g $CLAUDE_PKG"
            exit 1
        fi
        echo "Node.js/npm not found — installing them first ($pkgs)…"
        install_pkgs "$mgr" $pkgs
        if [ "$mgr" = rpm-ostree ] && ! command -v npm &>/dev/null; then
            echo
            echo "⚠ rpm-ostree layered Node.js but it won't be active until you reboot."
            echo "  Reboot, then re-run:  frms-setup-claude"
            exit 1
        fi
    fi

    echo "Installing Claude Code:  npm install -g $CLAUDE_PKG"
    # Default npm global prefix (/usr or /usr/local) needs root; Homebrew's is
    # user-writable, so skip sudo there.
    if [ "$mgr" = brew ]; then
        npm install -g "$CLAUDE_PKG"
    else
        sudo npm install -g "$CLAUDE_PKG"
    fi

    if command -v claude &>/dev/null; then
        echo "Claude Code installed ($(command -v claude)). ✓"
    else
        echo "⚠ 'claude' still isn't on PATH — open a new shell, then run: claude"
        exit 1
    fi
fi

# One-time sign-in (Pro/Max account or API credits). Interactive, so offer it
# rather than assuming. Skip the prompt when not on a terminal (e.g. piped).
echo
if [ -t 0 ]; then
    read -r -p "Sign in to Claude now (opens the login flow)? [Y/n] " ans
    case "${ans:-Y}" in
        [nN]*) echo "Skipped — run 'claude' once to sign in before using Build panes." ;;
        *)     claude || echo "Sign-in didn't complete — run 'claude' again when ready." ;;
    esac
else
    echo "Run 'claude' once to sign in before using Build panes."
fi

echo
echo "Done. Build/agent panes in frms will now launch Claude Code."
echo "(Research/Chat panes use an Anthropic API key entered in frms' Profile tab.)"
