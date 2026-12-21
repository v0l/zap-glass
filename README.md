# zap-glass

A zap.stream client built only from glass_bench parts. This slice is the shell: one screen (top bar, scrolling grid of placeholder stream cards, bottom nav on narrow windows, side rail on wide ones), logging, a headless CLI and a config store.

## Build and run

```sh
cargo build
zap-glass                 # opens the window
zap-glass --version
zap-glass check --width 390 --height 844 [--json] [--software] [--no-gpu]
zap-glass still --width 1280 --height 800 --out out/wide.png --software
zap-glass still --page home|streams|category|tag|search [--arg ID_OR_TERM] --fixture tests/fixtures/live_events.json --images DIR --width 390 --height 844 --out out/home.png --software
zap-glass events --relay wss://nos.lol [--relay URL] --kind 30311 --limit 100 [--json] [--out FILE]
zap-glass images --fixture FILE --dir DIR
zap-glass log -n 40
zap-glass config get|set|list|export|import
```

`--home DIR` (or `ZAP_GLASS_HOME`) puts data and config under DIR instead of the platform folders. An unknown argument or `--help` never opens a window.

Software rendering on a machine without a GPU needs `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`. `scripts/headless-window.sh` runs the window in a private headless sway and takes a screenshot.

The app pins glass_bench by git rev (`Cargo.toml`) and builds from it alone. The window loop is `glass_bench::winit_run` and the size class is `Scale::size_class`.

## Android

Build the APK for the emulator (use the default `arm64-v8a` for a phone):

```sh
ABI=x86_64 packaging/android/build.sh
```

It runs cargo-ndk, aapt2 and the debug key and writes `out/android/zap-glass.apk`; `RELEASE=1 KEYSTORE=... KEYSTORE_PASS=...` signs a release. Run it on an API 34 emulator without a window:

```sh
emulator -avd <name> -no-window -no-audio -gpu swiftshader_indirect -no-snapshot -read-only -port 5570 &
adb -s emulator-5570 install -r out/android/zap-glass.apk
adb -s emulator-5570 shell am start -n stream.zap.glass/android.app.NativeActivity
adb -s emulator-5570 logcat -s zap-glass
```

Today the app logs the startup block and `window ready` (class compact, 411 dp), then the emulator's software GPU crashes before the first frame (glass_bench issue 3181). The entry point is `android_main` in `src/lib.rs`.

## iOS

`cargo build --bin zap-glass --target aarch64-apple-ios-sim`, wrap the binary in a `.app` with an `Info.plist` (`stream.zap.glass`) and `xcrun simctl install` it.

## Logging

`tracing` with `tracing-subscriber` and `tracing-appender`: a daily rotating file (7 kept) in `<data dir>/logs/zap-glass.log.*`, plus the console. Level from `ZAP_GLASS_LOG` (env filter syntax), else the `log.level` setting. Panics are logged with a backtrace. Print the tail with `zap-glass log`.

## Config

Settings live in a redb store (`<data dir>/settings.redb`) behind the `ConfigStore` trait (get, set, list, migrate), versioned schema. `<config dir>/zap-glass.toml` is only a one time seed, read when the store is empty and never written. redb is a pure Rust embedded store that works on every target here, so no second engine is needed. Keys: `ui.theme`, `ui.scale`, `log.level`.
