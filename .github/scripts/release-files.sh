#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Sums the release files in a directory and writes the notes, shared by the
# release workflow's early draft (Windows x64 only, as soon as it is built
# and checked) and its finalize step (every platform that made it). Usage:
#
#   release-files.sh sum <dir>            # <dir>/SHA256SUMS.txt, and
#                                         # missing.txt beside <dir>
#   release-files.sh notes <dir> <version> <source-dir>
#                                         # <dir>/notes.md (may be empty)
#   release-files.sh files <dir>          # the release files in <dir>, one
#                                         # per line, for the upload list
#
# The sums cover exactly the files that exist, so the attestation and the
# signed feed only ever point at real downloads. The Windows x64 installer
# is required; anything else missing is said in the notes, not hidden.
#
# Bridge copies (0.1.12, the Mintaka -> Zorya rename): a 0.1.11 install only
# takes update files named Mintaka-* (Windows installer, Android APK,
# AppImage, Linux tarball) or nectarlink_*/nectarlink-* (.deb/.rpm) -- see
# is_installer_name in the old updater.rs and AppUpdater.kt -- so a release
# with only Zorya-* files would never reach it. `sum` therefore first copies
# each self-update file to its old name beside the new one; both go into
# SHA256SUMS.txt, the attestation and the signed feed. The new client only
# takes Zorya-*/zorya_* names, so it never picks a bridge copy, and the old
# client never picks a Zorya-* file. Drop this once no 0.1.11 install is
# left to cross over. The .dmg and the CLI tarballs have no self-update
# path, and the .AppImage.zsync describes the Zorya-named file, so none of
# those get a copy.
set -euo pipefail
shopt -s nullglob

# The kinds a release ships. Without the Android signing secrets there's no
# .apk, so absent kinds drop out instead of failing on an unmatched glob.
release_files() {
    shopt -s nullglob
    local files=(*.exe *.dmg *.deb *.rpm *.AppImage *.AppImage.zsync *.tar.gz *.tar.xz *.apk install.s[h])
    # printf with no arguments still prints its format once: an empty
    # line here would reach the caller as a file named "".
    [ "${#files[@]}" -eq 0 ] || printf '%s\n' "${files[@]}"
}

bridge_copies() {
    local dir=$1
    case $dir in /*) ;; *) dir="$PWD/$dir" ;; esac
    cd "$dir"
    local f dest tmp
    for f in Zorya-*-setup.exe Zorya-*-android.apk Zorya-*.AppImage; do
        dest="Mintaka-${f#Zorya-}"
        [ -e "$dest" ] || cp -- "$f" "$dest"
    done
    for f in zorya_*.deb; do
        dest="nectarlink_${f#zorya_}"
        [ -e "$dest" ] || cp -- "$f" "$dest"
    done
    for f in zorya-*.rpm; do
        dest="nectarlink-${f#zorya-}"
        [ -e "$dest" ] || cp -- "$f" "$dest"
    done
    # The Linux tarball's top folder is part of the old client's install
    # command (Mintaka-*/install.sh), so its copy is repacked with the
    # folder renamed, not just the file.
    for f in Zorya-*-linux-*.tar.gz; do
        dest="Mintaka-${f#Zorya-}"
        [ -e "$dest" ] && continue
        tmp=$(mktemp -d)
        tar -xzf "$f" -C "$tmp"
        mv -- "$tmp/${f%.tar.gz}" "$tmp/${dest%.tar.gz}"
        tar -czf "$dest" -C "$tmp" "${dest%.tar.gz}"
        rm -rf "$tmp"
    done
}

sum_files() {
    local dir=$1
    case $dir in /*) ;; *) dir="$PWD/$dir" ;; esac
    local missing_file="$(dirname "$dir")/missing.txt"
    bridge_copies "$dir"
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
    : > "$missing_file"
    if [ "${#missing[@]}" -gt 0 ]; then
        local joined
        joined=$(printf ', %s' "${missing[@]}"); joined=${joined#, }
        echo "::warning::drafting without: $joined"
        printf '⚠️ Esta release saiu sem: %s — a compilação dessas plataformas falhou, foi cancelada ou ainda não terminou. O instalador Windows x64 está completo.\n' "$joined" > "$missing_file"
    fi
    local files
    mapfile -t files < <(release_files)
    sha256sum "${files[@]}" > SHA256SUMS.txt
    cat SHA256SUMS.txt
}

write_notes() {
    local dir=$1 version=$2 source=$3
    case $dir in /*) ;; *) dir="$PWD/$dir" ;; esac
    case $source in /*) ;; *) source="$PWD/$source" ;; esac
    local missing_file="$(dirname "$dir")/missing.txt"
    # The notes: a summary paragraph (the one under this version's heading in
    # CHANGELOG.md, or written from its section), then the section in a part
    # that opens on a click. Empty when there's no section; the caller falls
    # back to GitHub's generated notes.
    python3 "$source/.github/scripts/release-notes.py" changelog "$version" \
        "$source/CHANGELOG.md" > "$dir/notes.md" || : > "$dir/notes.md"
    if [ -s "$missing_file" ]; then
        if [ -s "$dir/notes.md" ]; then
            printf '\n' >> "$dir/notes.md"
            cat "$missing_file" >> "$dir/notes.md"
        else
            cp "$missing_file" "$dir/notes.md"
        fi
    fi
}

case ${1:-} in
    bridge) bridge_copies "${2:?usage: $0 bridge <dir>}" ;;
    sum) sum_files "${2:?usage: $0 sum <dir>}" ;;
    notes) write_notes "${2:?usage: $0 notes <dir> <version> <source-dir>}" "${3:?}" "${4:?}" ;;
    files) cd "${2:?usage: $0 files <dir>}" && release_files ;;
    *) echo "usage: $0 sum|notes|files ..." >&2; exit 2 ;;
esac
