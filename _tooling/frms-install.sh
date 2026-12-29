#!/usr/bin/env bash
# frms-install.sh — one-shot installer for frms on Fedora / Fedora-COSMIC.
#
# Adds the SodaPop DNF repo (with AppStream metadata, so frms shows up in
# software centres: GNOME Software / COSMIC Store), installs frms, and leaves
# it in the application drawer. No Python.
#
#   curl -fsSL https://dnf.sodapopsystems.com/frms/frms-install.sh | sudo bash
#
# Or download then run:
#   curl -fsSLO https://dnf.sodapopsystems.com/frms/frms-install.sh
#   sudo bash frms-install.sh
#
# Re-runnable / idempotent. Override the repo URL with FRMS_BASEURL=... if needed
# (e.g. the VPN/LAN host: FRMS_BASEURL=http://10.24.3.9:8090/frms).

set -euo pipefail

if [ "$(id -u)" -ne 0 ]; then
    echo "frms-install: run as root. Re-run with:" >&2
    echo "  curl -fsSL https://dnf.sodapopsystems.com/frms/frms-install.sh | sudo bash" >&2
    exit 1
fi

ARCH="$(uname -m)"
if [ "$ARCH" != "x86_64" ]; then
    echo "frms ships x86_64 only; this machine reports '$ARCH'. Aborting." >&2
    exit 1
fi

if ! command -v dnf >/dev/null 2>&1; then
    echo "frms-install: 'dnf' not found. This installer is for Fedora-based systems." >&2
    echo "  Debian/Ubuntu/Mint: use the apt instructions instead." >&2
    exit 1
fi

REPO_FILE="/etc/yum.repos.d/frms.repo"
BASEURL="${FRMS_BASEURL:-https://dnf.sodapopsystems.com/frms}"

echo "→ Writing ${REPO_FILE}  (baseurl=${BASEURL})"
cat > "$REPO_FILE" <<EOF
[frms]
name=SodaPop Systems — frms
baseurl=${BASEURL}
enabled=1
gpgcheck=0
repo_gpgcheck=0
metadata_expire=1h
optional_metadata_types=appstream
EOF

echo "→ Refreshing repository metadata"
dnf -q clean --repo=frms metadata 2>/dev/null || dnf -q clean metadata || true
dnf -q makecache || true

echo "→ Installing frms"
dnf install -y frms

echo
echo "✓ frms installed."
echo "  • Launch it from your application drawer (search \"frms\"), or run: frms"
echo "  • It also appears in GNOME Software / COSMIC Store (search \"frms\")."
echo

if ! command -v claude >/dev/null 2>&1; then
    echo "Note: the Build / agent panes drive the Claude Code CLI, which isn't a"
    echo "distro package. Install it once (no root needed):"
    echo "    frms-setup-claude"
    echo
fi
