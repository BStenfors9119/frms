#!/usr/bin/env bash
# test-linux-distros.sh — smoke-test a built frms .deb against older Linux
# userspaces, to catch glibc-floor and dynamic-library portability gaps BEFORE
# shipping to an apt repo / AUR / COPR channel.
#
# Why this works on your own laptop (no second machine needed):
#   Containers share the HOST KERNEL but bring their OWN userspace — their own
#   glibc and their own shared libs. So `ubuntu:20.04` here is a genuine
#   glibc-2.31 environment. The host kernel (very new) always satisfies an old
#   glibc's minimum-kernel requirement, so running these locally does not
#   distort the result. A different *machine* would only vary the GPU, which is
#   a hardware axis, not a distro axis.
#
# Two tiers of test:
#   Tier 1 (default): install the .deb and run `ldd` on the binary inside each
#                     old userspace. Catches the real breakage class — a missing
#                     or unresolved shared lib (libxkbcommon, libEGL, fontconfig,
#                     glibc symbol versions, ...). Needs NO display.
#   Tier 2 (--launch): additionally pass your Wayland socket + GPU through and
#                     actually launch frms, so you can watch the window open.
#                     The container's own mesa/wayland client libs talk to your
#                     host compositor.
#
# The glibc floors built by _package/_release.sh are 2.24 / 2.28 / 2.31 / 2.36 /
# 2.41; the default distro list below brackets that range.
#
# Usage:
#   _scripts/test-linux-distros.sh                 # Tier 1 on the default distros
#   _scripts/test-linux-distros.sh --launch        # also open the window on each
#   _scripts/test-linux-distros.sh --distro debian:11 --distro ubuntu:20.04
#   _scripts/test-linux-distros.sh --deb dist/frms_0.2.0_amd64.deb
#
# Exit status: non-zero if any distro fails to resolve the binary's libraries.

set -euo pipefail

# --- locate repo root (this script lives in _scripts/) -----------------------
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

# --- container engine --------------------------------------------------------
ENGINE="$(command -v podman || command -v docker || true)"
if [[ -z "$ENGINE" ]]; then
  echo "error: need podman (or docker) on PATH to run the distro containers." >&2
  exit 1
fi

# --- defaults ----------------------------------------------------------------
# Distro images paired with the glibc they ship, bracketing the _release.sh floors.
DEFAULT_DISTROS=(
  "ubuntu:18.04"   # glibc 2.27  (close to the 2.24/2.28 floor)
  "debian:11"      # glibc 2.31
  "ubuntu:20.04"   # glibc 2.31
  "ubuntu:22.04"   # glibc 2.35
  "debian:12"      # glibc 2.36
)

DEB=""
LAUNCH=0
DISTROS=()

# --- args --------------------------------------------------------------------
while [[ $# -gt 0 ]]; do
  case "$1" in
    --launch)  LAUNCH=1; shift ;;
    --deb)     DEB="${2:?--deb needs a path}"; shift 2 ;;
    --distro)  DISTROS+=("${2:?--distro needs an image}"); shift 2 ;;
    -h|--help)
      sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'
      exit 0 ;;
    *) echo "error: unknown argument: $1 (try --help)" >&2; exit 2 ;;
  esac
done

[[ ${#DISTROS[@]} -eq 0 ]] && DISTROS=("${DEFAULT_DISTROS[@]}")

# --- find the .deb -----------------------------------------------------------
if [[ -z "$DEB" ]]; then
  # newest frms_*_amd64.deb in dist/ (exclude the keyring helper deb)
  DEB="$(ls -t "$REPO_ROOT"/dist/frms_*_amd64.deb 2>/dev/null | head -1 || true)"
fi
if [[ -z "$DEB" || ! -f "$DEB" ]]; then
  echo "error: no frms .deb found." >&2
  echo "       build one first (toolbox run -c conveyor ./_package/_release.sh)" >&2
  echo "       or pass --deb <path>." >&2
  exit 1
fi
DEB="$(cd "$(dirname "$DEB")" && pwd)/$(basename "$DEB")"
DEB_DIR="$(dirname "$DEB")"
DEB_FILE="$(basename "$DEB")"

echo "Testing: $DEB"
echo "Engine:  $ENGINE"
echo "Mode:    $([[ $LAUNCH -eq 1 ]] && echo 'Tier 2 (install + ldd + launch)' || echo 'Tier 1 (install + ldd)')"
echo

# --- the in-container probe ---------------------------------------------------
# Runs as root inside each image. Installs the local .deb (apt pulls its
# declared Depends), then resolves the binary's libraries.
make_probe() {
  cat <<PROBE
set -e
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq >/dev/null 2>&1
PKG="\$(dpkg-deb -f "/deb/$DEB_FILE" Package 2>/dev/null)"
# dpkg installs the local .deb; 'apt-get -f install' then pulls its declared
# Depends and configures it. This is portable across apt versions — plain
# 'apt-get install /path.deb' is rejected as "unsupported file" on several
# releases.
dpkg -i "/deb/$DEB_FILE" >/dev/null 2>&1 || true
apt-get install -f -y -qq >/dev/null 2>&1 || true
if ! dpkg -s "\$PKG" 2>/dev/null | grep -q "^Status: install ok installed"; then
  echo "INSTALL-FAILED"; exit 10;
fi
BIN="\$(command -v frms || dpkg -L "\$PKG" 2>/dev/null | grep -m1 -E '/frms\$' || true)"
if [[ -z "\$BIN" ]]; then echo "BINARY-NOT-FOUND"; exit 11; fi
echo "binary: \$BIN"
MISSING="\$(ldd "\$BIN" 2>/dev/null | grep -i 'not found' || true)"
if [[ -n "\$MISSING" ]]; then
  echo "MISSING-LIBS"
  echo "\$MISSING"
  exit 12
fi
echo "LIBS-OK"
PROBE
}

# --- Tier 2 extras: Wayland + GPU passthrough --------------------------------
launch_args=()
if [[ $LAUNCH -eq 1 ]]; then
  if [[ -z "${WAYLAND_DISPLAY:-}" || -z "${XDG_RUNTIME_DIR:-}" ]]; then
    echo "warning: WAYLAND_DISPLAY / XDG_RUNTIME_DIR not set — skipping launch, Tier 1 only." >&2
    LAUNCH=0
  else
    launch_args=(
      -e "WAYLAND_DISPLAY=$WAYLAND_DISPLAY"
      -e "XDG_RUNTIME_DIR=/run/host-xdg"
      -v "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY:/run/host-xdg/$WAYLAND_DISPLAY"
    )
    [[ -e /dev/dri ]] && launch_args+=(--device /dev/dri)
  fi
fi

# --- run ---------------------------------------------------------------------
declare -a RESULTS
fail=0
for img in "${DISTROS[@]}"; do
  echo "================================================================"
  echo ">>> $img"
  echo "----------------------------------------------------------------"
  probe="$(make_probe)"
  if [[ $LAUNCH -eq 1 ]]; then
    probe+=$'\n''echo "launching frms (close the window to continue)..."; frms || true'
  fi

  set +e
  "$ENGINE" run --rm \
    --security-opt label=disable \
    -v "$DEB_DIR:/deb:ro" \
    "${launch_args[@]}" \
    "$img" bash -c "$probe"
  rc=$?
  set -e

  case "$rc" in
    0)  RESULTS+=("PASS  $img"); echo "  --> PASS" ;;
    10) RESULTS+=("FAIL  $img  (package install failed — check Depends)"); fail=1 ;;
    11) RESULTS+=("FAIL  $img  (installed but binary not found)"); fail=1 ;;
    12) RESULTS+=("FAIL  $img  (unresolved shared libraries — see above)"); fail=1 ;;
    *)  RESULTS+=("FAIL  $img  (container exit $rc)"); fail=1 ;;
  esac
  echo
done

# --- summary -----------------------------------------------------------------
echo "================================================================"
echo "SUMMARY"
echo "----------------------------------------------------------------"
for r in "${RESULTS[@]}"; do echo "  $r"; done
echo "================================================================"
exit $fail
