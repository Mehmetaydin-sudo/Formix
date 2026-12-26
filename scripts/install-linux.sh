#!/usr/bin/env bash
set -euo pipefail

# Formix Linux One-Line Installer (Arch / CachyOS / EndeavourOS / Ubuntu / Fedora)
# Installs Formix into ~/.local without requiring root privileges and verifies
# SHA-256 checksums when SHA256SUMS.txt is published on the release.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/install-linux.sh | bash
#   FORMIX_VERSION=v1.8.0 curl -fsSL https://raw.githubusercontent.com/Mehmetaydin-sudo/Formix/main/scripts/install-linux.sh | bash

REPO="Mehmetaydin-sudo/Formix"
VERSION="${FORMIX_VERSION:-v1.8.0}"
ARCH="$(uname -m)"

if [[ "${ARCH}" != "x86_64" ]]; then
    echo "Error: prebuilt Linux binaries currently target x86_64 (detected: ${ARCH})." >&2
    echo "Please build from source with: cargo build --release --locked" >&2
    exit 1
fi

DATA_HOME="${XDG_DATA_HOME:-${HOME}/.local/share}"
INSTALL_DIR="${DATA_HOME}/formix"
BIN_DIR="${HOME}/.local/bin"
APPS_DIR="${DATA_HOME}/applications"

TARBALL="formix-linux-x86_64.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
TAR_URL="${BASE_URL}/${TARBALL}"
SUMS_URL="${BASE_URL}/SHA256SUMS.txt"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

echo "==> Installing Formix (${VERSION}) for Linux x86_64..."
echo "==> Downloading ${TAR_URL}"
curl -fL --progress-bar "${TAR_URL}" -o "${TMP_DIR}/${TARBALL}"

if curl -fsSL "${SUMS_URL}" -o "${TMP_DIR}/SHA256SUMS.txt" 2>/dev/null; then
    if command -v sha256sum >/dev/null 2>&1; then
        echo "==> Verifying SHA-256 checksum..."
        EXPECTED="$(awk -v f="${TARBALL}" '$2 == f || $2 == ("*" f) { print $1; exit }' "${TMP_DIR}/SHA256SUMS.txt")"
        ACTUAL="$(sha256sum "${TMP_DIR}/${TARBALL}" | awk '{ print $1 }')"
        if [[ -n "${EXPECTED}" && "${EXPECTED}" != "${ACTUAL}" ]]; then
            echo "Error: SHA-256 mismatch!" >&2
            echo "  expected: ${EXPECTED}" >&2
            echo "  actual:   ${ACTUAL}" >&2
            exit 1
        fi
        echo "==> Checksum OK (${ACTUAL})"
    fi
fi

echo "==> Extracting to ${INSTALL_DIR}"
mkdir -p "${INSTALL_DIR}" "${BIN_DIR}" "${APPS_DIR}"
rm -rf "${INSTALL_DIR}/profiles"
tar -xzf "${TMP_DIR}/${TARBALL}" -C "${INSTALL_DIR}"
chmod +x "${INSTALL_DIR}/formix"
ln -sf "${INSTALL_DIR}/formix" "${BIN_DIR}/formix"

if [[ -f "${INSTALL_DIR}/formix-cli" ]]; then
    chmod +x "${INSTALL_DIR}/formix-cli"
    ln -sf "${INSTALL_DIR}/formix-cli" "${BIN_DIR}/formix-cli"
fi

if [[ -f "${INSTALL_DIR}/formix-icon.png" ]]; then
    ICONS_DIR="${DATA_HOME}/icons/hicolor/256x256/apps"
    mkdir -p "${ICONS_DIR}"
    cp "${INSTALL_DIR}/formix-icon.png" "${ICONS_DIR}/formix.png"
fi

if [[ -f "${INSTALL_DIR}/formix.desktop" ]]; then
    sed "s|^Exec=.*|Exec=${BIN_DIR}/formix %F|" "${INSTALL_DIR}/formix.desktop" > "${APPS_DIR}/formix.desktop"
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "${APPS_DIR}" >/dev/null 2>&1 || true
    fi
fi

echo ""
echo "Formix ${VERSION} installed successfully!"
echo "  Binary:   ${BIN_DIR}/formix -> ${INSTALL_DIR}/formix"
if [[ -f "${INSTALL_DIR}/formix-cli" ]]; then
    echo "  CLI:      ${BIN_DIR}/formix-cli -> ${INSTALL_DIR}/formix-cli"
fi
echo "  Profiles: ${INSTALL_DIR}/profiles"
echo "  Desktop:  ${APPS_DIR}/formix.desktop"

case ":${PATH}:" in
    *":${BIN_DIR}:"*) ;;
    *)
        echo ""
        echo "Note: '${BIN_DIR}' is not in your PATH yet. Add this to your shell config (~/.bashrc, ~/.zshrc, or fish):"
        echo "  export PATH=\"\${HOME}/.local/bin:\${PATH}\""
        ;;
esac

echo ""
echo "Run 'formix' to launch Formix IDE."
