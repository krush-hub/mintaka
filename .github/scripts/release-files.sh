#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Sums the release files in a directory and writes the notes, shared by the
# release workflow's early draft (Windows x64 only, as soon as it is built
# and checked) and its finalize step (every platform that made it). Usage:
#
#   release-files.sh sum <dir>            # SHA256SUMS.txt + ../missing.txt
#   release-files.sh notes <dir> <version> <source-dir>
#                                         # <dir>/notes.md (may be empty)
#
# The sums cover exactly the files that exist, so the attestation and the
# signed feed only ever point at real downloads. The Windows x64 installer
# is required; anything else missing is said in the notes, not hidden.
set -euo pipefail
shopt -s nullglob

# The kinds a release ships. Without the Android signing secrets there's no
# .apk, so absent kinds drop out instead of failing on an unmatched glob.
release_files() {
    shopt -s nullglob
    local files=(*.exe *.dmg *.deb *.rpm *.AppImage *.AppImage.zsync *.tar.gz *.tar.xz *.apk install.s[h])
    printf '%s\n' "${files[@]}"
}

sum_files() {
    local dir=$1
    cd "$dir"
    local installers=(*-x64-setup.exe)
    if [ "${#installers[@]}" -eq 0 ]; then
        echo "::error::no Windows x64 installer among the build artifacts"
        exit 1
    fi
    local missing=()
    local arm64=(*-arm64-setup.exe); [ "${#arm64[@]}" -eq 0 ] && missing+=("instalador Windows ARM64")
    local dmg=(*.dmg); [ "${#dmg[@]}" -eq 0 ] && missing+=("macOS (.dmg)")
    local linux=(*.deb); [ "${#linux[@]}" -eq 0 ] && missing+=("pacotes Linux")
    : > ../missing.txt
    if [ "${#missing[@]}" -gt 0 ]; then
        local joined
        joined=$(printf ', %s' "${missing[@]}"); joined=${joined#, }
        echo "::warning::drafting without: $joined"
        printf '⚠️ Esta release saiu sem: %s — a compilação dessas plataformas falhou, foi cancelada ou ainda não terminou. O instalador Windows x64 está completo.\n' "$joined" > ../missing.txt
    fi
    local files
    mapfile -t files < <(release_files)
    sha256sum "${files[@]}" > SHA256SUMS.txt
    cat SHA256SUMS.txt
}

write_notes() {
    local dir=$1 version=$2 source=$3
    # The notes: a summary paragraph (the one under this version's heading in
    # CHANGELOG.md, or written from its section), then the section in a part
    # that opens on a click. Empty when there's no section; the caller falls
    # back to GitHub's generated notes.
    python3 "$source/.github/scripts/release-notes.py" changelog "$version" \
        "$source/CHANGELOG.md" > "$dir/notes.md" || : > "$dir/notes.md"
    if [ -s missing.txt ]; then
        if [ -s "$dir/notes.md" ]; then
            printf '\n' >> "$dir/notes.md"
            cat missing.txt >> "$dir/notes.md"
        else
            cp missing.txt "$dir/notes.md"
        fi
    fi
}

case ${1:-} in
    sum) sum_files "$2" ;;
    notes) write_notes "$2" "$3" "$4" ;;
    files) cd "$2" && release_files ;;
    *) echo "usage: $0 sum|notes|files ..." >&2; exit 2 ;;
esac
