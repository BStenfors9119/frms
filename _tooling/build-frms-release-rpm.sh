#!/usr/bin/env bash
# build-frms-release-rpm.sh — build the tiny `frms-release` RPM: a noarch
# package whose only job is to drop /etc/yum.repos.d/frms.repo on the system,
# the Fedora-native "add our repo" artifact (like rpmfusion-release etc.).
#
#   Install flow for end users:
#     sudo dnf install -y https://dnf.sodapopsystems.com/frms-release.rpm
#     sudo dnf install -y frms
#
# The repo config is sourced from _tooling/frms.repo (single source of truth).
# Needs rpmbuild (run inside the `bottle` toolbox on Silverblue). No Python.
#
#   Usage:  ./build-frms-release-rpm.sh [version]   (default version: 1.0)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
REPOFILE="$SCRIPT_DIR/frms.repo"
VERSION="${1:-1.0}"
OUT_DIR="$REPO_ROOT/dist/latest"

[ -f "$REPOFILE" ] || { echo "missing $REPOFILE" >&2; exit 1; }
command -v rpmbuild >/dev/null 2>&1 || {
    echo "rpmbuild not found — run inside the bottle toolbox:" >&2
    echo "  toolbox run -c bottle $0 $*" >&2
    exit 1
}

TOP="$(mktemp -d)"
trap 'rm -rf "$TOP"' EXIT
mkdir -p "$TOP"/{BUILD,RPMS,SPECS,SRPMS,BUILDROOT}
SPEC="$TOP/SPECS/frms-release.spec"

cat > "$SPEC" <<'EOF'
%global debug_package %{nil}
Name:           frms-release
Version:        %{ver}
Release:        1%{?dist}
Summary:        SodaPop frms DNF repository configuration
License:        Proprietary
BuildArch:      noarch

%description
Installs the SodaPop "frms" DNF repository configuration so that
`dnf install frms` works and frms appears in software centres
(GNOME Software / COSMIC Store).

After installing this package:
    sudo dnf install frms

%install
install -Dm644 %{repofile} %{buildroot}/etc/yum.repos.d/frms.repo

%files
%config(noreplace) /etc/yum.repos.d/frms.repo
EOF

TODAY="$(date +'%a %b %d %Y')"
cat >> "$SPEC" <<EOF

%changelog
* $TODAY Bryan <bstenfors@sodapopsystems.com> - $VERSION-1
- Repo configuration package for frms.
EOF

log="$TOP/rpmbuild.log"
if ! rpmbuild -bb "$SPEC" \
        --define "_topdir $TOP" \
        --define "ver $VERSION" \
        --define "repofile $REPOFILE" \
        >"$log" 2>&1; then
    echo "  ✗ rpmbuild failed — last lines:"; tail -20 "$log" | sed 's/^/    /'; exit 1
fi

built="$(find "$TOP/RPMS" -name 'frms-release-*.rpm' | head -1)"
[ -n "$built" ] || { echo "no rpm produced" >&2; exit 1; }
mkdir -p "$OUT_DIR"
# Stable, unversioned filename so the install URL never changes.
cp -f "$built" "$OUT_DIR/frms-release.rpm"
# Also keep the versioned name alongside it.
cp -f "$built" "$OUT_DIR/$(basename "$built")"
echo "  → $OUT_DIR/frms-release.rpm  (also $(basename "$built"))"
