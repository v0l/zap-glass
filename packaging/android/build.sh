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
JAR=$SDK/platforms/android-$TARGET_SDK/android.jar
[ -f "$JAR" ] || { echo "no $JAR; install it with sdkmanager \"platforms;android-$TARGET_SDK\"" >&2; exit 1; }
LINK_JAR=$(ls -d "$SDK"/platforms/android-* | sort -V | tail -1)/android.jar
OUT=${OUT:-$ROOT/out/android}
LIBNAME=libzap_glass.so
ABI=${ABI:-arm64-v8a}
case "$ABI" in arm64-v8a|x86_64) ;; *) echo "ABI must be arm64-v8a or x86_64" >&2; exit 1 ;; esac
if [ -n "${RELEASE:-}" ]; then FLAG=--release; DEBUGGABLE=false; PROFILE=release; else FLAG=; DEBUGGABLE=true; PROFILE=debug; fi

JNI=$OUT/jni
rm -rf "$OUT"; mkdir -p "$OUT/stage/lib/$ABI"
cargo ndk --platform 26 -t "$ABI" -o "$JNI" build --lib $FLAG
LIB=$JNI/$ABI/$LIBNAME
[ -f "$LIB" ] || { echo "cargo ndk did not produce $LIB" >&2; exit 1; }

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
IFS=. read -r MAJOR MINOR PATCH <<<"${VERSION%%[-+]*}"
CODE=${VERSION_CODE:-$((MAJOR * 10000 + MINOR * 100 + PATCH))}
sed "s/@DEBUGGABLE@/$DEBUGGABLE/" packaging/android/AndroidManifest.xml > "$OUT/AndroidManifest.xml"
"$BT/aapt2" compile --dir packaging/android/res -o "$OUT/res.zip"
"$BT/aapt2" link -o "$OUT/base.apk" -I "$LINK_JAR" --manifest "$OUT/AndroidManifest.xml" "$OUT/res.zip" \
    --min-sdk-version 26 --target-sdk-version "$TARGET_SDK" --version-code "$CODE" --version-name "$VERSION"
cp "$LIB" "$OUT/stage/lib/$ABI/"
KOTLINC=${KOTLINC:-$(command -v kotlinc || true)}
[ -x "$KOTLINC" ] || { echo "kotlinc is needed for the Android glue; set KOTLINC" >&2; exit 1; }
KOTLIN_HOME=$(dirname "$(dirname "$(readlink -f "$KOTLINC")")")
mkdir -p "$OUT/classes"
GLASS_BENCH=$(dirname "$(cargo metadata --format-version 1 --filter-platform aarch64-linux-android |
    grep -o '"manifest_path":"[^"]*/glass_bench/Cargo.toml"' | head -1 | cut -d'"' -f4)")
[ -d "$GLASS_BENCH/android" ] || { echo "no android sources in glass_bench at $GLASS_BENCH" >&2; exit 1; }
"$KOTLINC" -nowarn -jvm-target 17 -no-stdlib -cp "$JAR:$KOTLIN_HOME/lib/kotlin-stdlib.jar" -d "$OUT/classes" $(find packaging/android/kotlin "$GLASS_BENCH/android" -name '*.kt')
mkdir -p "$OUT/dex"
"$BT/d8" --min-api 26 --lib "$JAR" --output "$OUT/dex" $(find "$OUT/classes" -name '*.class') "$KOTLIN_HOME/lib/kotlin-stdlib.jar"
(cd "$OUT/dex" && zip -q -0 "$OUT/base.apk" classes.dex)
(cd "$OUT/stage" && zip -q -0 "$OUT/base.apk" "lib/$ABI/$LIBNAME")
"$BT/zipalign" -f -p 4 "$OUT/base.apk" "$OUT/aligned.apk"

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
