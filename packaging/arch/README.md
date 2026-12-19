# Formix Arch Linux / AUR Packaging

This directory provides two Arch Linux package definitions targeting Arch, CachyOS, EndeavourOS, and other Arch-based distributions (Wayland-first with X11 fallback):

- `PKGBUILD` + `.SRCINFO` — **`formix`**: builds directly from the tagged Rust source archive using `cargo build --release --locked --frozen`.
- `PKGBUILD-bin` + `.SRCINFO-bin` — **`formix-bin`**: installs the prebuilt `formix-linux-x86_64.tar.gz` release binary directly from GitHub Releases without needing a Rust toolchain.

## Local Installation (`makepkg`)

### Build from source (`formix`)
```bash
cd packaging/arch
makepkg -si
```

### Install prebuilt binary (`formix-bin`)
```bash
cd packaging/arch
makepkg -p PKGBUILD-bin -si
```

## Publishing to the AUR

After the GitHub Release publishes `SHA256SUMS.txt`, you can automatically sync `PKGBUILD-bin` and `.SRCINFO-bin` with:
```bash
./packaging/arch/update-aur.sh v1.0.0-rc.1
```

Or manually replace `sha256sums=('SKIP')` with `updpkgsums` and regenerate `.SRCINFO`:

### 1. For `formix` (source package)
```bash
git clone ssh://aur@aur.archlinux.org/formix.git aur-formix
cp packaging/arch/PKGBUILD aur-formix/PKGBUILD
cd aur-formix
updpkgsums
makepkg --printsrcinfo > .SRCINFO
git add PKGBUILD .SRCINFO
git commit -m "chore: release formix 0.3.0"
git push
```

### 2. For `formix-bin` (prebuilt binary package)
```bash
git clone ssh://aur@aur.archlinux.org/formix-bin.git aur-formix-bin
cp packaging/arch/PKGBUILD-bin aur-formix-bin/PKGBUILD
cd aur-formix-bin
updpkgsums
makepkg --printsrcinfo > .SRCINFO
git add PKGBUILD .SRCINFO
git commit -m "chore: release formix-bin 0.3.0"
git push
```

## Installed Files
- `/usr/bin/formix`
- `/usr/share/formix/profiles/{c,cpp,csharp,python}.toml`
- `/usr/share/applications/formix.desktop`
- `/usr/share/doc/formix/README.md`
