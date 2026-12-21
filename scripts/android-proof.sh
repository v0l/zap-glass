#!/usr/bin/env bash
set -u
export ANDROID_SERIAL=${ANDROID_SERIAL:-emulator-5584}
APK=${APK:?path to the zap-glass apk from packaging/android/build.sh}
AMBER=${AMBER:?path to the Amber apk}
PKG=com.greenart7c3.nostrsigner
SECRET=0000000000000000000000000000000000000000000000000000000000000003
SIGNER_KEY=0000000000000000000000000000000000000000000000000000000000000002
I() { adb shell am instrument -w -e args "'$1'" -e stdin "'${2:-x}'" stream.zap.glass/.ProofInstrumentation; }
adb install -r "$APK" | tail -1
adb install -r "$AMBER" | tail -1
adb shell am start -n $PKG/.MainActivity >/dev/null
sleep 5
adb shell input tap 540 1177; sleep 3
adb shell input tap 540 840; adb shell input text $SIGNER_KEY
adb shell input keyevent 4; sleep 1
adb shell input tap 540 1046; sleep 4
adb shell input tap 540 1678; sleep 4
adb shell input keyevent KEYCODE_HOME
adb logcat -c
echo "== local key in the Keystore"
I "auth login --nsec-stdin" $SECRET | grep -E "signed|store"
I "auth sign --kind 1 --content local-key" | cut -c1-200
I "auth logout" | head -1
echo "== NIP-55 through Amber"
I "auth login --android --package $PKG" > /tmp/zg-proof.login 2>&1 &
sleep 10
adb shell input tap 540 1260; adb shell input tap 777 2236
wait
grep -E "signed|npub|store|error" /tmp/zg-proof.login
adb shell input keyevent KEYCODE_HOME
I "auth sign --kind 1 --content via-amber" | cut -c1-200
echo "== canary over logcat"
adb logcat -d > /tmp/zg-proof.logcat
leaks=$(grep -c -E "$SECRET|nsec1" /tmp/zg-proof.logcat)
echo "log lines $(wc -l < /tmp/zg-proof.logcat), secret hits $leaks"
[ "$leaks" = 0 ]
