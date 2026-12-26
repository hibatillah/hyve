#!/usr/bin/env bash
# Install and uninstall the MSI, and check that user data survives. Refuses to touch an existing installation.
set -euo pipefail
source "$(dirname -- "${BASH_SOURCE[0]}")/shell-common.sh"
cd -- "$repository_root"

local_app_data="$(cygpath -u "${LOCALAPPDATA:?LOCALAPPDATA is not set}")"
executable="$local_app_data/Programs/Hyve/hyve.exe"
shortcut="$(cygpath -u "${APPDATA:?APPDATA is not set}")/Microsoft/Windows/Start Menu/Programs/Hyve/Hyve.lnk"
data_directory="$local_app_data/Hyve"
sentinel="$data_directory/installer-test.txt"
installer="$(cygpath -w "$PWD/dist/hyve-windows-x64.msi")"

[[ ! -e "$executable" ]] || { printf 'Hyve is already installed; uninstall it first.\n' >&2; exit 1; }

run_installer() {
    MSYS2_ARG_CONV_EXCL='*' msiexec "$1" "$installer" /qn /norestart /l*v "$(cygpath -w "$PWD/dist/$2")"
}

installed=false
cleanup() {
    if "$installed"; then run_installer /x msi-cleanup.log || true; fi
    rm -f -- "$sentinel"
}
trap cleanup EXIT

mkdir -p "$data_directory"
printf 'Uninstall must keep user data.\n' >"$sentinel"

run_installer /i msi-install.log
installed=true
[[ -f "$executable" ]] || { printf 'hyve.exe was not installed.\n' >&2; exit 1; }
[[ -f "$shortcut" ]] || { printf 'The Start menu shortcut is missing.\n' >&2; exit 1; }

run_installer /x msi-uninstall.log
installed=false
[[ ! -e "$executable" ]] || { printf 'Uninstall left hyve.exe behind.\n' >&2; exit 1; }
[[ ! -e "$shortcut" ]] || { printf 'Uninstall left the Start menu shortcut behind.\n' >&2; exit 1; }
[[ -f "$sentinel" ]] || { printf 'Uninstall removed user data.\n' >&2; exit 1; }

printf 'MSI install, shortcut, uninstall, and kept user data: passed.\n'
