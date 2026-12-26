#!/usr/bin/env bash
set -euo pipefail

# Formix macOS One-Line Installer (Apple Silicon arm64)
# Installs Formix into ~/Library/Application Support/Formix and symlinks ~/.local/bin/formix
# with automatic SHA-256 verification.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/install-macos.sh | bash

REPO="Mehmetaydin-sudo/Formix"
VERSION="${FORMIX_VERSION:-v1.8.0}"
TARBALL="formix-macos-arm64.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
TAR_URL="${BASE_URL}/${TARBALL}"
SUMS_URL="${BASE_URL}/SHA256SUMS.txt"

INSTALL_DIR="${HOME}/Library/Application Support/Formix"
BIN_DIR="${HOME}/.local/bin"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

echo "==> Installing Formix (${VERSION}) for macOS arm64..."
echo "==> Downloading ${TAR_URL}"
curl -fL --progress-bar "${TAR_URL}" -o "${TMP_DIR}/${TARBALL}"

if curl -fsSL "${SUMS_URL}" -o "${TMP_DIR}/SHA256SUMS.txt" 2>/dev/null; then
    echo "==> Verifying SHA-256 checksum..."
    EXPECTED="$(awk -v f="${TARBALL}" '$2 == f || $2 == ("*" f) { print $1; exit }' "${TMP_DIR}/SHA256SUMS.txt")"
    ACTUAL="$(shasum -a 256 "${TMP_DIR}/${TARBALL}" | awk '{ print $1 }')"
    if [[ -n "${EXPECTED}" && "${EXPECTED}" != "${ACTUAL}" ]]; then
        echo "Error: SHA-256 mismatch! expected=${EXPECTED} actual=${ACTUAL}" >&2
        exit 1
    fi
    echo "==> Checksum OK (${ACTUAL})"
fi

echo "==> Extracting to ${INSTALL_DIR}"
mkdir -p "${INSTALL_DIR}" "${BIN_DIR}"
rm -rf "${INSTALL_DIR}/profiles"
tar -xzf "${TMP_DIR}/${TARBALL}" -C "${INSTALL_DIR}"
chmod +x "${INSTALL_DIR}/formix"
ln -sf "${INSTALL_DIR}/formix" "${BIN_DIR}/formix"
if [[ -f "${INSTALL_DIR}/formix-cli" ]]; then
    chmod +x "${INSTALL_DIR}/formix-cli"
    ln -sf "${INSTALL_DIR}/formix-cli" "${BIN_DIR}/formix-cli"
fi

echo ""
echo "Formix ${VERSION} installed successfully!"
echo "  Binary: ${BIN_DIR}/formix"
if [[ -f "${INSTALL_DIR}/formix-cli" ]]; then
    echo "  CLI:    ${BIN_DIR}/formix-cli"
fi
echo "  Ensure ~/.local/bin is in your PATH, then run: formix"
