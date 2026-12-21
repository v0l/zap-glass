#!/usr/bin/env bash
set -u
export ANDROID_SERIAL=${ANDROID_SERIAL:-emulator-5584}
APK=${APK:?path to the zap-glass apk from packaging/android/build.sh}
AMBER=${AMBER:?path to the Amber apk}
AMBER_SHA256=de17ea685621f5d946621f51a8aecbb8c396986d1a0feeea8585fe4d8bae9b1e
WAIT_S=${WAIT_S:-60}
PKG=com.greenart7c3.nostrsigner
SECRET=0000000000000000000000000000000000000000000000000000000000000003
SIGNER_KEY=0000000000000000000000000000000000000000000000000000000000000002
UI=/tmp/zg-proof.ui.xml
I() { adb shell am instrument -w -e args "'$1'" -e stdin "'${2:-x}'" stream.zap.glass/.ProofInstrumentation; }
dump() { adb shell uiautomator dump /sdcard/ui.xml >/dev/null 2>&1 && adb pull /sdcard/ui.xml "$UI" >/dev/null 2>&1; }
visible() { grep -oE '(text|content-desc)="[^"]+"' "$UI" | cut -d'"' -f2 | head -30; }
find_center() {
  grep -oE '<node [^>]*>' "$UI" | grep -F -e "resource-id=\"$1\"" -e "text=\"$1\"" -e "content-desc=\"$1\"" | head -1 |
    grep -oE 'bounds="\[[0-9]+,[0-9]+\]\[[0-9]+,[0-9]+\]"' | tr -c '0-9\n' ' ' | awk '{print int(($1+$3)/2), int(($2+$4)/2)}'
}
wait_for() {
  local end=$((SECONDS + WAIT_S)) c
  while :; do
    if dump; then c=$(find_center "$1"); [ -n "$c" ] && { echo "$c"; return 0; }; fi
    [ $SECONDS -ge $end ] && break
    sleep 1
  done
  echo "node not found: $1 (waited ${WAIT_S}s); visible on screen:" >&2
  visible >&2
  return 1
}
tap() { local c; c=$(wait_for "$1") || exit 1; tap_at "$c"; }
tap_at() { local x y; read -r x y <<<"$1"; adb shell input tap "$x" "$y"; }
wait_pid() {
  local end=$((SECONDS + WAIT_S))
  while [ $SECONDS -lt $end ]; do
    [ -n "$(adb shell pidof "$1" | tr -d '\r')" ] && return 0
    sleep 1
  done
  echo "process not running: $1 (waited ${WAIT_S}s)" >&2
  exit 1
}
wait_keyboard_hidden() {
  local end=$((SECONDS + WAIT_S))
  while [ $SECONDS -lt $end ]; do
    adb shell dumpsys input_method | grep -q 'mInputShown=false' && return 0
    sleep 1
  done
  echo "keyboard still shown after ${WAIT_S}s" >&2
  exit 1
}
advance() {
  local end=$((SECONDS + WAIT_S))
  while [ $SECONDS -lt $end ]; do
    dump && [ -n "$(find_center "$2")" ] && return 0
    c=$(find_center "$1") && [ -n "$c" ] && tap_at "$c"
    sleep 1
  done
  wait_for "$2" >/dev/null
  exit 1
}
sum=$(sha256sum "$AMBER" | cut -d' ' -f1)
[ "$sum" = "$AMBER_SHA256" ] || { echo "Amber apk sha256 $sum, expected $AMBER_SHA256" >&2; exit 1; }
adb install -r "$APK" | tail -1
adb install -r "$AMBER" | tail -1
adb shell am start -n $PKG/.MainActivity >/dev/null
wait_pid $PKG
tap "Use your private key"
tap "Nsec / private key"
adb shell input text $SIGNER_KEY
adb shell input keyevent 4
wait_keyboard_hidden
advance "Next" "Finish"
tap "Finish"
wait_for "Applications" >/dev/null || exit 1
adb shell input keyevent KEYCODE_HOME
adb logcat -c
echo "== local key in the Keystore"
I "auth login --nsec-stdin" $SECRET | grep -E "signed|store"
I "auth sign --kind 1 --content local-key" | cut -c1-200
I "auth logout" | head -1
echo "== NIP-55 through Amber"
I "auth login --android --package $PKG" > /tmp/zg-proof.login 2>&1 &
tap "I fully trust this application"
tap "Connect"
wait
grep -E "signed|npub|store|error" /tmp/zg-proof.login
adb shell input keyevent KEYCODE_HOME
I "auth sign --kind 1 --content via-amber" | cut -c1-200
echo "== canary over logcat"
adb logcat -d > /tmp/zg-proof.logcat
leaks=$(grep -c -E "$SECRET|nsec1" /tmp/zg-proof.logcat)
echo "log lines $(wc -l < /tmp/zg-proof.logcat), secret hits $leaks"
[ "$leaks" = 0 ]
