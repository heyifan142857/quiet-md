#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -sm) == "Linux x86_64" ]] || { echo 'Requires Linux x86_64' >&2; exit 1; }
for tool in cargo dpkg-deb desktop-file-validate objdump sha256sum; do command -v "$tool" >/dev/null; done
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
app=io.github.heyifan142857.Inkfold
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
root=$work/root
doc=$root/usr/share/doc/inkfold
out=inkfold_${version}-1_amd64.deb
mkdir -p "$root/DEBIAN" "$doc" dist/linux

# Native Debian builds use the system linker. Cross-distribution builds can
# supply a directory of linker names pointing to the target distribution's libraries.
args=()
if [[ -n ${DEB_LIB_DIR:-} ]]; then args=(-L "native=$DEB_LIB_DIR"); fi
cargo rustc --locked --profile dist --bin inkfold --target-dir target -- "${args[@]}"
install -Dm755 target/dist/inkfold "$root/usr/bin/inkfold"
install -Dm644 "packaging/linux/$app.desktop" "$root/usr/share/applications/$app.desktop"
install -Dm644 "packaging/linux/$app.svg" "$root/usr/share/icons/hicolor/scalable/apps/$app.svg"
install -m644 LICENSE "$doc/copyright"
install -m644 THIRD_PARTY.md docs/VIM.md "$doc/"
sed 's|(docs/VIM.md)|(VIM.md)|g' README.zh-CN.md > "$doc/README.zh-CN.md"
desktop-file-validate "$root/usr/share/applications/$app.desktop"
"$root/usr/bin/inkfold" --version | grep -Fx "Inkfold $version"
glibc=$(objdump -T "$root/usr/bin/inkfold" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)
cat > "$root/DEBIAN/control" <<CONTROL
Package: inkfold
Version: $version-1
Section: editors
Priority: optional
Architecture: amd64
Maintainer: Inkfold <heyifan142857@users.noreply.github.com>
Homepage: https://github.com/heyifan142857/quiet-md
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= ${glibc#GLIBC_}), libgcc-s1, libfontconfig1, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libvulkan1, xdg-utils, xdg-desktop-portal
Recommends: fonts-noto-cjk
Suggests: ibus-rime
Description: Offline Markdown notebook with native Vim editing
 Inkfold edits local Markdown files and provides full-text search,
 backlinks, outlines, version history, tables and math typesetting.
CONTROL
dpkg-deb --root-owner-group -Zxz -z6 --build "$root" "$work/$out"
dpkg-deb --info "$work/$out"
dpkg-deb --contents "$work/$out"
cp "$work/$out" dist/linux/
(cd dist/linux && sha256sum "$out" | tee "$out.sha256")
