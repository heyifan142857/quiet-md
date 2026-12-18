#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $(uname -sm) == "Linux x86_64" ]] || { echo 'Requires Linux x86_64' >&2; exit 1; }
for tool in cargo rpmbuild desktop-file-validate rpm sha256sum; do command -v "$tool" >/dev/null; done
version=$(awk -F '"' '/^version = / {print $2; exit}' Cargo.toml)
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir -p "$work/SOURCES" dist/linux
# Runtime-only Fedora hosts sometimes lack the unversioned linker names.
for lib in wayland-client xkbcommon xkbcommon-x11; do
    if [[ ! -e /usr/lib64/lib$lib.so && -e /usr/lib64/lib$lib.so.0 ]]; then
        ln -s "/usr/lib64/lib$lib.so.0" "$work/lib$lib.so"
    fi
done
export LIBRARY_PATH="$work${LIBRARY_PATH:+:$LIBRARY_PATH}"
cargo build --locked --profile dist --bin inkfold --target-dir target
cp target/dist/inkfold LICENSE THIRD_PARTY.md docs/VIM.md packaging/linux/*.{svg,desktop} "$work/SOURCES/"
sed 's|(docs/VIM.md)|(VIM.md)|g' README.zh-CN.md > "$work/SOURCES/README.zh-CN.md"
rpmbuild -bb --define "_tmppath $work" --define "_topdir $work" --define "inkfold_version $version" packaging/linux/inkfold.spec
for file in "$work"/RPMS/x86_64/inkfold-*.rpm; do
    rpm -K --nosignature "$file"
    rpm -qpl "$file"
    cp "$file" dist/linux/
    (cd dist/linux && sha256sum "$(basename "$file")" | tee "$(basename "$file").sha256")
done
