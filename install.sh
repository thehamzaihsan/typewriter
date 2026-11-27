#!/usr/bin/env bash
# Install Typewriter for the current user (~/.local).
#   ./install.sh             build + install
#   ./install.sh --uninstall remove installed files
set -euo pipefail
cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")"

APP_ID="dev.typewriter.Typewriter"
BIN_DIR="${HOME}/.local/bin"
DATA_DIR="${XDG_DATA_HOME:-${HOME}/.local/share}"
ICON_DIR="${DATA_DIR}/icons/hicolor"
APPS_DIR="${DATA_DIR}/applications"
SIZES=(16 24 32 48 64 128 256 512)

if [[ ${EUID} -eq 0 ]]; then
    echo "Run this as your normal user, not with sudo: it installs into ~/.local." >&2
    exit 1
fi

refresh_caches() {
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -f -t "${ICON_DIR}" >/dev/null 2>&1 || true
    fi
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "${APPS_DIR}" >/dev/null 2>&1 || true
    fi
}

uninstall() {
    echo "Removing Typewriter..."
    rm -f "${BIN_DIR}/typewriter"
    rm -f "${APPS_DIR}/${APP_ID}.desktop"
    for n in "${SIZES[@]}"; do
        rm -f "${ICON_DIR}/${n}x${n}/apps/${APP_ID}.png"
    done
    rm -f "${ICON_DIR}/scalable/apps/${APP_ID}.svg"
    refresh_caches
    echo "Done. (Your documents in ~/Documents/typewriter were left untouched.)"
}

do_install() {
    echo "Building release binary..."
    cargo build --release

    echo "Installing binary to ${BIN_DIR}/typewriter"
    command install -Dm755 target/release/typewriter "${BIN_DIR}/typewriter"

    echo "Installing icons to ${ICON_DIR}"
    for n in "${SIZES[@]}"; do
        command install -Dm644 "assets/icons/hicolor/${n}x${n}/apps/${APP_ID}.png" \
            "${ICON_DIR}/${n}x${n}/apps/${APP_ID}.png"
    done
    command install -Dm644 "assets/icons/hicolor/scalable/apps/${APP_ID}.svg" \
        "${ICON_DIR}/scalable/apps/${APP_ID}.svg"

    echo "Installing desktop entry to ${APPS_DIR}"
    mkdir -p "${APPS_DIR}"
    # Point the launcher at the installed binary so it works even if ~/.local/bin isn't on PATH.
    sed "s|^Exec=typewriter|Exec=${BIN_DIR}/typewriter|" "packaging/${APP_ID}.desktop" \
        > "${APPS_DIR}/${APP_ID}.desktop"
    chmod 644 "${APPS_DIR}/${APP_ID}.desktop"

    refresh_caches

    case ":${PATH}:" in
        *":${BIN_DIR}:"*) ;;
        *) echo "Note: ${BIN_DIR} is not on your PATH; the launcher entry still works." ;;
    esac
    echo "Done. Launch \"Typewriter\" from your app menu or run: typewriter"
}

case "${1:-}" in
    --uninstall|-u) uninstall ;;
    ""|--install) do_install ;;
    -h|--help) echo "Usage: $0 [--uninstall]" ;;
    *) echo "Unknown option: $1" >&2; echo "Usage: $0 [--uninstall]" >&2; exit 2 ;;
esac
