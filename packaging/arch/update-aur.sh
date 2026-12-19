#!/usr/bin/env bash
set -euo pipefail

# Fetches SHA256SUMS.txt from a published Formix GitHub Release and updates
# packaging/arch/PKGBUILD-bin and packaging/arch/.SRCINFO-bin automatically.
#
# Usage:
#   ./packaging/arch/update-aur.sh v1.0.0-rc.1

TAG="${1:-v1.0.0-rc.1}"
PKGVER="$(echo "${TAG#v}" | tr -d '-')"
REPO="Mehmetaydin-sudo/Formix"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUMS_URL="https://github.com/${REPO}/releases/download/${TAG}/SHA256SUMS.txt"

echo "Fetching checksums from ${SUMS_URL}..."
SUMS_CONTENT="$(curl -fsSL "${SUMS_URL}")"

LINUX_SHA="$(echo "${SUMS_CONTENT}" | awk '/formix-linux-x86_64\.tar\.gz$/ { print $1; exit }')"
if [[ -z "${LINUX_SHA}" || ! "${LINUX_SHA}" =~ ^[0-9a-fA-F]{64}$ ]]; then
    echo "Error: could not extract a valid SHA-256 digest for formix-linux-x86_64.tar.gz" >&2
    exit 1
fi

echo "Found formix-linux-x86_64.tar.gz SHA-256: ${LINUX_SHA}"

PKGBUILD_BIN="${SCRIPT_DIR}/PKGBUILD-bin"
SRCINFO_BIN="${SCRIPT_DIR}/.SRCINFO-bin"

sed -i -E "s|^pkgver=.*|pkgver=${PKGVER}|" "${PKGBUILD_BIN}"
sed -i -E "s|^_tag=.*|_tag=${TAG}|" "${PKGBUILD_BIN}"
sed -i -E "s|^sha256sums=\(.*\)|sha256sums=('${LINUX_SHA}')|" "${PKGBUILD_BIN}"

if command -v makepkg >/dev/null 2>&1; then
    (cd "${SCRIPT_DIR}" && makepkg -p PKGBUILD-bin --printsrcinfo > "${SRCINFO_BIN}")
    echo "Regenerated ${SRCINFO_BIN} via makepkg --printsrcinfo."
else
    sed -i -E "s|^(\tpkgver = ).*|\1${PKGVER}|" "${SRCINFO_BIN}"
    sed -i -E "s|^(\tsource = ).*|\1formix-bin-${PKGVER}-x86_64.tar.gz::https://github.com/${REPO}/releases/download/${TAG}/formix-linux-x86_64.tar.gz|" "${SRCINFO_BIN}"
    sed -i -E "s|^(\tsha256sums = ).*|\1${LINUX_SHA}|" "${SRCINFO_BIN}"
    echo "Updated ${SRCINFO_BIN} directly (makepkg not installed on host)."
fi

echo "Done! Review git diff in packaging/arch/ before pushing to AUR."
