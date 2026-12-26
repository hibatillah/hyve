#!/usr/bin/env bash
# Build dist/hyve-windows-x64.msi. The version comes from Cargo.toml.
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/shell-common.sh"
cd -- "$repository_root"

version="$(sed -n 's/^version = "\([0-9]*\.[0-9]*\.[0-9]*\)"$/\1/p' Cargo.toml | head -n 1)"
[[ -n "$version" ]] || { printf 'No version in Cargo.toml.\n' >&2; exit 1; }

# Default features only: the test driver is never shipped.
cargo_command build --locked --release -p hyve-desktop

mkdir -p dist
MSYS2_ARG_CONV_EXCL='*' wix build installer/windows/Hyve.wxs -arch x64 -ext WixToolset.Util.wixext \
    -d "ProductVersion=$version" \
    -d "ExecutablePath=$(cygpath -w "$PWD/${CARGO_TARGET_DIR:-target}/release/hyve.exe")" \
    -d "IconPath=$(cygpath -w "$PWD/assets/brand/hyve.ico")" \
    -o dist/hyve-windows-x64.msi
printf 'Created dist/hyve-windows-x64.msi (%s).\n' "$version"
