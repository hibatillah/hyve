#!/usr/bin/env bash

script_directory="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
repository_root="$(cd -- "$script_directory/.." && pwd)"

# GPUI builds only with the MSVC toolchain, and the AVIF decoder needs NASM.
cargo_command() {
    local nasm_directory
    for nasm_directory in "${LOCALAPPDATA:-}/bin/NASM" "/c/Program Files/NASM"; do
        if [[ -x "$nasm_directory/nasm.exe" ]]; then
            PATH="$PATH:$(cygpath -u "$nasm_directory")"
        fi
    done
    cargo +1.100.1-x86_64-pc-windows-msvc "$@"
}
