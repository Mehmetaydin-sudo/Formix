#!/usr/bin/env bash
set -euo pipefail

DATA_HOME="${XDG_DATA_HOME:-${HOME}/.local/share}"
INSTALL_DIR="${DATA_HOME}/formix"
BIN_LINK="${HOME}/.local/bin/formix"
CLI_LINK="${HOME}/.local/bin/formix-cli"
DESKTOP_FILE="${DATA_HOME}/applications/formix.desktop"

echo "==> Removing Formix user installation..."
rm -f "${BIN_LINK}" "${CLI_LINK}" "${DESKTOP_FILE}"
rm -rf "${INSTALL_DIR}"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${DATA_HOME}/applications" >/dev/null 2>&1 || true
fi

echo "Formix has been uninstalled. User settings in ~/.config/formix were preserved."
