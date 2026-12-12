#!/usr/bin/env bash
# Build and install KProton for the current user (no root, no system changes).
#   scripts/install.sh [--prefix DIR]   (default: ~/.local)
# Installs binaries, the desktop entry and a systemd --user unit. It does NOT
# enable the unit; the commands to do so are printed at the end.
set -euo pipefail
PREFIX="${HOME}/.local"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --prefix) PREFIX="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "==> Building Rust components"
cargo build --release --locked

echo "==> Building Control Center"
if pkg-config --exists Qt6Quick 2>/dev/null || [[ -d /usr/lib64/cmake/Qt6Quick || -d /usr/lib/cmake/Qt6Quick || -d /usr/lib/x86_64-linux-gnu/cmake/Qt6Quick ]]; then
  cmake -S desktop -B desktop/build-release -DCMAKE_BUILD_TYPE=Release -DCMAKE_SKIP_RPATH=ON >/dev/null
  cmake --build desktop/build-release
  HAVE_UI=1
else
  echo "    Qt 6 Quick development files not found; skipping the Control Center" >&2
  HAVE_UI=0
fi

echo "==> Installing to ${PREFIX}"
install -Dm755 target/release/kprotond "${PREFIX}/bin/kprotond"
install -Dm755 target/release/kproton "${PREFIX}/bin/kproton"
if [[ $HAVE_UI == 1 ]]; then
  install -Dm755 desktop/build-release/kproton-control-center "${PREFIX}/bin/kproton-control-center"
  install -Dm644 packaging/desktop/io.github.kproton.ControlCenter.desktop "${PREFIX}/share/applications/io.github.kproton.ControlCenter.desktop"
fi
sed "s|%h/.local/bin/kprotond|${PREFIX}/bin/kprotond|" packaging/systemd/kprotond.service \
  | install -Dm644 /dev/stdin "${PREFIX}/share/systemd/user/kprotond.service"

cat <<MSG

Installed. Optional, to run kprotond as a user service:
  systemctl --user link ${PREFIX}/share/systemd/user/kprotond.service
  systemctl --user enable --now kprotond.service
(The Control Center also starts kprotond on demand.)
MSG
