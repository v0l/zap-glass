#!/bin/bash
set -u
B=${B:?binary}
OUT=${OUT:-/tmp/zg-stills}
mkdir -p "$OUT"
rt=$(mktemp -d /tmp/agent-wl.XXXX); chmod 700 "$rt"
printf 'xwayland disable\noutput HEADLESS-1 resolution %s\ndefault_border none\n' "${RES:-1280x720}" > "$rt/config"
E="env -i HOME=$HOME PATH=$PATH XDG_RUNTIME_DIR=$rt"
$E WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 sway -c "$rt/config" >"$rt/sway.log" 2>&1 &
sway_pid=$!
sleep 2
$E WAYLAND_DISPLAY=wayland-1 VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json __EGL_VENDOR_LIBRARY_FILENAMES=/usr/share/glvnd/egl_vendor.d/50_mesa.json "$B" --home "$rt/home" run --software >"$rt/app.log" 2>&1 &
app=$!
sleep "${WAIT_S:-6}"
$E WAYLAND_DISPLAY=wayland-1 grim "$OUT/${NAME:-window}.png"
kill $app
sleep 1
kill $sway_pid
sed 's/\x1b\[[0-9;]*m//g' "$rt/app.log" | head -${LINES_OUT:-14} | cut -c1-230
rm -rf "$rt"
