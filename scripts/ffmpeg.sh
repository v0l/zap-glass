#!/usr/bin/env bash
set -euo pipefail
prefix=${1:?usage: ffmpeg.sh <install prefix>}
mkdir -p "$prefix"
prefix=$(cd "$prefix" && pwd)
cd "$(dirname "$0")/.."

manifest=$(cargo metadata --locked --format-version 1 |
    grep -o '"manifest_path":"[^"]*lumina-video-core[^"]*Cargo.toml"' |
    head -n 1 | cut -d'"' -f4 | sed 's#\\\\#/#g')
[ -n "$manifest" ] || { echo "no lumina-video-core in the dependency graph" >&2; exit 1; }
lumina=$(dirname "$(dirname "$(dirname "$manifest")")")

windows() {
    bash "$lumina/scripts/build-ffmpeg-windows.sh" "$prefix" "$prefix-deps"
    for library in dav1d libxml2; do
        cp "$prefix-deps/installed/x64-windows-static-md/share/$library/copyright" "$prefix/LICENSE.$library"
    done
}

case "$(uname -s)" in
    MINGW* | MSYS*) windows ;;
    Darwin) FFMPEG_TARGET_OS=macos bash "$lumina/scripts/build-ffmpeg.sh" "$prefix" ;;
    *) bash "$lumina/scripts/build-ffmpeg.sh" "$prefix" ;;
esac
bash "$lumina/scripts/write-third-party-licenses.sh" "$prefix" "$prefix" > "$prefix/THIRD_PARTY_LICENSES"
