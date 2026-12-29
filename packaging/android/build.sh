#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
ROOT=$PWD
SDK=${ANDROID_HOME:-$HOME/Android/Sdk}
export ANDROID_HOME=$SDK
export ANDROID_NDK_ROOT=${ANDROID_NDK_ROOT:-${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* | sort -V | tail -1)}}
export ANDROID_NDK_HOME=$ANDROID_NDK_ROOT
BT=$(ls -d "$SDK"/build-tools/* | sort -V | tail -1)
TARGET_SDK=34
export CMAKE_POLICY_VERSION_MINIMUM=${CMAKE_POLICY_VERSION_MINIMUM:-3.5}
export ANDROID_NDK=$ANDROID_NDK_ROOT
OUT=${OUT:-$ROOT/out/android}
LIBNAME=libzap_glass.so
ABI=${ABI:-arm64-v8a}
case "$ABI" in arm64-v8a|x86_64) ;; *) echo "ABI must be arm64-v8a or x86_64" >&2; exit 1 ;; esac
if [ -n "${RELEASE:-}" ]; then FLAG=--release; VARIANT=Release; PROFILE=release; else FLAG=; VARIANT=Debug; PROFILE=debug; fi

JNI=$OUT/jni
rm -rf "$OUT"; mkdir -p "$OUT"
cargo ndk --platform 26 -t "$ABI" -o "$JNI" build --lib $FLAG
LIB=$JNI/$ABI/$LIBNAME
[ -f "$LIB" ] || { echo "cargo ndk did not produce $LIB" >&2; exit 1; }

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
IFS=. read -r MAJOR MINOR PATCH <<<"${VERSION%%[-+]*}"
CODE=${VERSION_CODE:-$((MAJOR * 10000 + MINOR * 100 + PATCH))}
crate_dir() {
    cargo metadata --format-version 1 --filter-platform aarch64-linux-android |
        grep -o "\"manifest_path\":\"[^\"]*/$1/Cargo.toml\"" | head -1 | cut -d'"' -f4 | xargs dirname
}
GLASS_BENCH=$(crate_dir glass_bench)
[ -d "$GLASS_BENCH/android" ] || { echo "no android sources in glass_bench at $GLASS_BENCH" >&2; exit 1; }
LUMINA=$(crate_dir lumina-video-core)/../../android
[ -d "$LUMINA/lumina-video-bridge" ] || { echo "no android bridge in lumina-video at $LUMINA" >&2; exit 1; }
bash "$LUMINA/gradlew" -p packaging/android --no-daemon --project-cache-dir "$OUT/gradle-cache" "assemble$VARIANT" \
    -Pout="$OUT" -PjniLibs="$JNI" -PluminaBridge="$LUMINA/lumina-video-bridge" \
    -PglassBenchAndroid="$GLASS_BENCH/android" -PversionCode="$CODE" -PversionName="$VERSION"
BUILT=$(ls "$OUT/gradle/zap-glass/outputs/apk/$PROFILE"/*.apk | head -1)
"$BT/zipalign" -f -p 4 "$BUILT" "$OUT/aligned.apk"

APK=$OUT/zap-glass.apk
if [ -n "${KEYSTORE:-}" ]; then
    "$BT/apksigner" sign --ks "$KEYSTORE" --ks-pass "pass:${KEYSTORE_PASS:?KEYSTORE_PASS is needed with KEYSTORE}" \
        --key-pass "pass:${KEY_PASS:-$KEYSTORE_PASS}" ${KEY_ALIAS:+--ks-key-alias "$KEY_ALIAS"} \
        --out "$APK" "$OUT/aligned.apk"
else
    "$BT/apksigner" sign --ks "$HOME/.android/debug.keystore" --ks-pass pass:android \
        --key-pass pass:android --out "$APK" "$OUT/aligned.apk"
fi
rm -f "$APK.idsig"
unzip -l "$APK" | grep "lib/$ABI/$LIBNAME" >/dev/null || { echo "APK has no native library" >&2; exit 1; }
echo "$APK"
