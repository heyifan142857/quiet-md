#!/usr/bin/env bash
set -euo pipefail
# Fedora Workstation, with Rust installed via rustup.
sudo dnf install gcc gcc-c++ clang cmake pkgconf-pkg-config fontconfig-devel freetype-devel \
    libxcb-devel libxkbcommon-devel libxkbcommon-x11-devel wayland-devel libX11-devel \
    openssl-devel vulkan-loader mesa-vulkan-drivers xdg-desktop-portal xdg-utils \
    rpm-build desktop-file-utils
