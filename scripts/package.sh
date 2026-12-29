#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
target=${1:?usage: FFMPEG_PREFIX=<dir> package.sh <target triple>}
ffmpeg=$(cd "${FFMPEG_PREFIX:?FFMPEG_PREFIX is the prefix scripts/ffmpeg.sh built}" && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
name=zap-glass-v$version-$target
release=${CARGO_TARGET_DIR:-target}/$target/release
dist=$PWD/out/dist
stage=$PWD/out/stage/$name
rm -rf "$stage"
mkdir -p "$stage" "$dist"

documents() {
    cp README.md LICENSE CHANGELOG.md "$1/"
    cp "$ffmpeg"/{COPYING.LGPLv2.1,THIRD_PARTY_LICENSES,CONFIGURE_LINE.txt,SOURCE_URL.txt} "$1/"
}

linux_libraries() {
    LD_LIBRARY_PATH=$ffmpeg/lib ldd "$1" |
        awk '$1 ~ /^lib(av|sw|dav1d|xml2|icu)/ && $3 ~ /^\// {print $1, $3}'
}

package_linux() {
    cp "$release/zap-glass" "$stage/"
    mkdir "$stage/lib" "$stage/licenses"
    linux_libraries "$release/zap-glass" | while read -r soname path; do
        cp -L "$path" "$stage/lib/$soname"
        case "$soname" in
            libdav1d* | libxml2* | libicu*)
                package=$(dpkg -S "$(basename "$(readlink -f "$path")")" | cut -d: -f1 | head -n 1)
                cp "/usr/share/doc/$package/copyright" "$stage/licenses/$package"
                ;;
        esac
    done
    documents "$stage"
    cp packaging/linux/zap-glass.desktop "$stage/"
    cp packaging/icons/icon-256.png "$stage/zap-glass.png"

    local loaded
    loaded=$(env -u LD_LIBRARY_PATH ldd "$stage/zap-glass")
    if grep 'not found' <<<"$loaded"; then
        echo "a library of the bundle does not resolve" >&2
        exit 1
    fi
    if grep -E '^\s*lib(av|sw|dav1d|xml2|icu)' <<<"$loaded" | grep -v "$stage/lib/"; then
        echo "a bundled library resolves outside the bundle" >&2
        exit 1
    fi
    tar -C out/stage -czf "$dist/$name.tar.gz" "$name"

    rm -rf out/deb
    mkdir -p out/deb
    cp -r "$stage/lib" "$stage/licenses" out/deb/
    mkdir out/deb/doc
    documents out/deb/doc
    cargo deb --no-build --target "$target" --deb-version "$version" --output "$dist/$name.deb"
}

macos_dependencies() {
    otool -L "$1" | tail -n +2 | awk '{print $1}' |
        grep -Ev '^(/usr/lib/|/System/)' || true
}

macos_bundle() {
    local binary=$1 libs=$2 brew_lib
    brew_lib=$(brew --prefix 2>/dev/null || echo /opt/homebrew)/lib
    mkdir -p "$libs"
    local queue=("$binary") file dep base source
    while [ ${#queue[@]} -gt 0 ]; do
        file=${queue[0]}
        queue=("${queue[@]:1}")
        for dep in $(macos_dependencies "$file"); do
            base=$(basename "$dep")
            case "$dep" in
                @*)
                    source=$ffmpeg/lib/$base
                    [ -f "$source" ] || source=$brew_lib/$base
                    ;;
                *) source=$dep ;;
            esac
            if [ "$(basename "$file")" != "$base" ]; then
                install_name_tool -change "$dep" "@rpath/$base" "$file"
            fi
            [ -f "$libs/$base" ] && continue
            [ -f "$source" ] || { echo "cannot find $dep needed by $file" >&2; exit 1; }
            cp -L "$source" "$libs/$base"
            chmod u+w "$libs/$base"
            install_name_tool -id "@rpath/$base" "$libs/$base"
            queue+=("$libs/$base")
        done
    done
    for file in "$libs"/*.dylib; do
        codesign --force --sign - "$file"
    done
}

macos_check() {
    local file
    for file in "$@"; do
        if macos_dependencies "$file" | grep -v '^@rpath/'; then
            echo "$file still loads a library from outside the bundle" >&2
            exit 1
        fi
    done
}

macos_licences() {
    local keg file
    for keg in dav1d libxml2; do
        for file in "$(brew --prefix "$keg" 2>/dev/null)"/{COPYING,Copyright}; do
            if [ -f "$file" ]; then cp "$file" "$1/LICENSE.$keg"; fi
        done
    done
}

package_macos() {
    cp "$release/zap-glass" "$stage/"
    chmod u+w "$stage/zap-glass"
    macos_bundle "$stage/zap-glass" "$stage/lib"
    codesign --force --sign - "$stage/zap-glass"
    macos_check "$stage/zap-glass" "$stage"/lib/*.dylib
    documents "$stage"
    macos_licences "$stage"

    local dmg=$PWD/out/dmg app
    app=$dmg/zap-glass.app
    rm -rf "$dmg"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$app/Contents/Frameworks"
    cp "$stage/zap-glass" "$app/Contents/MacOS/"
    cp "$stage"/lib/*.dylib "$app/Contents/Frameworks/"
    sed "s/__VERSION__/$version/g" packaging/macos/Info.plist > "$app/Contents/Info.plist"
    cp packaging/macos/icon.icns "$app/Contents/Resources/"
    documents "$app/Contents/Resources"
    macos_licences "$app/Contents/Resources"
    codesign --force --sign - "$app"
    codesign --verify --deep --strict "$app"
    ln -s /Applications "$dmg/Applications"

    tar -C out/stage -czf "$dist/$name.tar.gz" "$name"
    hdiutil create -volname zap-glass -srcfolder "$dmg" -fs HFS+ -format UDZO -ov "$dist/$name.dmg"
}

package_windows() {
    cp "$release/zap-glass.exe" "$ffmpeg"/bin/*.dll "$ffmpeg"/LICENSE.* "$stage/"
    documents "$stage"
    (cd out/stage && 7z a "$dist/$name.zip" "$name")
    wix build -arch x64 -pdbtype none \
        -d "Version=${version%%[-+]*}" \
        -d "BinDir=$(cygpath -w "$stage")" \
        -d "Icon=$(cygpath -w "$PWD/packaging/windows/icon.ico")" \
        -o "$dist/$name.msi" packaging/windows/zap-glass.wxs
}

case "$target" in
    *-linux-*) package_linux ;;
    *-apple-darwin) package_macos ;;
    *-windows-*) package_windows ;;
    *) echo "no packaging for $target" >&2; exit 1 ;;
esac
ls -l "$dist"
