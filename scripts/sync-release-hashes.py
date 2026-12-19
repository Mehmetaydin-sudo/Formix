#!/usr/bin/env python3
"""Syncs SHA-256 checksums from a published Formix GitHub Release into:
- packaging/winget/Mehmetaydin.Formix*.yaml
- packaging/homebrew/formix.rb
- packaging/arch/PKGBUILD, PKGBUILD-bin, .SRCINFO, .SRCINFO-bin

Usage:
    python scripts/sync-release-hashes.py v1.2.0
"""

from __future__ import annotations

import pathlib
import re
import sys
import urllib.request

REPO = "Mehmetaydin-sudo/Formix"
ROOT = pathlib.Path(__file__).resolve().parent.parent


def fetch_checksums(tag: str) -> dict[str, str]:
    url = f"https://github.com/{REPO}/releases/download/{tag}/SHA256SUMS.txt"
    text = urllib.request.urlopen(url, timeout=20).read().decode("utf-8")
    sums: dict[str, str] = {}
    for line in text.splitlines():
        m = re.match(r"^\s*([0-9a-fA-F]{64})\s+\*?(.+?)\s*$", line)
        if m:
            sums[m.group(2)] = m.group(1).lower()
    return sums


def patch_file(path: pathlib.Path, replacements: list[tuple[str, str]]) -> None:
    content = path.read_text(encoding="utf-8")
    for pattern, repl in replacements:
        content = re.sub(pattern, repl, content, flags=re.MULTILINE)
    path.write_text(content, encoding="utf-8", newline="\n")


def main() -> int:
    if len(sys.argv) < 2:
        print("Usage: python scripts/sync-release-hashes.py <vX.Y.Z>", file=sys.stderr)
        return 1

    tag = sys.argv[1]
    ver = tag.lstrip("v")
    sums = fetch_checksums(tag)
    win_sha = sums["formix-windows-x86_64.zip"]
    lin_sha = sums["formix-linux-x86_64.tar.gz"]
    mac_sha = sums["formix-macos-arm64.tar.gz"]

    patch_file(
        ROOT / "packaging/winget/Mehmetaydin.Formix.yaml",
        [(r"^PackageVersion: .*", f"PackageVersion: {ver}")],
    )
    patch_file(
        ROOT / "packaging/winget/Mehmetaydin.Formix.locale.en-US.yaml",
        [(r"^PackageVersion: .*", f"PackageVersion: {ver}")],
    )
    patch_file(
        ROOT / "packaging/winget/Mehmetaydin.Formix.installer.yaml",
        [
            (r"^PackageVersion: .*", f"PackageVersion: {ver}"),
            (r"releases/download/v[^/]+/", f"releases/download/{tag}/"),
            (r"InstallerSha256: .*", f"InstallerSha256: {win_sha.upper()}"),
        ],
    )
    patch_file(
        ROOT / "packaging/homebrew/formix.rb",
        [
            (r'version "[^"]+"', f'version "{ver}"'),
            (r"releases/download/v[^/]+/", f"releases/download/{tag}/"),
            (
                r'(formix-macos-arm64\.tar\.gz"\n\s+sha256 ")[^"]+"',
                rf'\g<1>{mac_sha}"',
            ),
            (
                r'(formix-linux-x86_64\.tar\.gz"\n\s+sha256 ")[^"]+"',
                rf'\g<1>{lin_sha}"',
            ),
        ],
    )
    patch_file(
        ROOT / "packaging/arch/PKGBUILD-bin",
        [
            (r"^pkgver=.*", f"pkgver={ver.replace('-', '')}"),
            (r"^_tag=.*", f"_tag={tag}"),
            (r"^sha256sums=\(.*\)", f"sha256sums=('{lin_sha}')"),
        ],
    )
    patch_file(
        ROOT / "packaging/arch/.SRCINFO-bin",
        [
            (r"^\tpkgver = .*", f"\tpkgver = {ver.replace('-', '')}"),
            (
                r"^\tsource = .*",
                f"\tsource = formix-bin-{ver.replace('-', '')}-x86_64.tar.gz::https://github.com/{REPO}/releases/download/{tag}/formix-linux-x86_64.tar.gz",
            ),
            (r"^\tsha256sums = .*", f"\tsha256sums = {lin_sha}"),
        ],
    )

    print(f"Synced {tag} checksums across Winget, Homebrew, and Arch AUR:")
    print(f"  Windows: {win_sha}")
    print(f"  Linux:   {lin_sha}")
    print(f"  macOS:   {mac_sha}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
