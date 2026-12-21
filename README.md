# zap-glass

A zap.stream client built only from glass_bench parts. This slice is the shell: one screen (top bar, scrolling grid of placeholder stream cards, bottom nav on narrow windows, side rail on wide ones), logging, a headless CLI and a config store.

## Build and run

```sh
cargo build
zap-glass                 # opens the window
zap-glass --version
zap-glass check --width 390 --height 844 [--json] [--software] [--no-gpu]
zap-glass still --width 1280 --height 800 --out out/wide.png --software
zap-glass log -n 40
zap-glass config get|set|list|export|import
```

`--home DIR` (or `ZAP_GLASS_HOME`) puts data and config under DIR instead of the platform folders. An unknown argument or `--help` never opens a window.

Software rendering on a machine without a GPU needs `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`. `scripts/headless-window.sh` runs the window in a private headless sway and takes a screenshot.

The app pins glass_bench by git rev. The size class (`Scale::size_class`) is not in that rev yet, so `.cargo/config.toml` (not committed) patches `glass_bench_core` to a local branch until glass_bench merges it.

The window loop is `glass_bench::winit_run` (glass_bench branch `winit-runner`), the size class is `Scale::size_class` (branch `zap-glass-size-class`); `zap-glass-integ` merges both.

## Android

`ABI=x86_64 packaging/android/build.sh` (or the default `arm64-v8a`) builds `out/android/zap-glass.apk` with cargo-ndk, aapt2 and the debug key; `RELEASE=1 KEYSTORE=... KEYSTORE_PASS=...` signs a release. The entry point is `android_main` in `src/lib.rs` on winit's native-activity backend. Logs also go to logcat under the tag `zap-glass`.

## iOS

`cargo build --bin zap-glass --target aarch64-apple-ios-sim`, wrap the binary in a `.app` with an `Info.plist` (`stream.zap.glass`) and `xcrun simctl install` it.

## Logging

`tracing` with `tracing-subscriber` and `tracing-appender`: a daily rotating file (7 kept) in `<data dir>/logs/zap-glass.log.*`, plus the console. Level from `ZAP_GLASS_LOG` (env filter syntax), else the `log.level` setting. Panics are logged with a backtrace. Print the tail with `zap-glass log`.

## Config

Settings live in a redb store (`<data dir>/settings.redb`) behind the `ConfigStore` trait (get, set, list, migrate), versioned schema. `<config dir>/zap-glass.toml` is only a one time seed, read when the store is empty and never written. redb is a pure Rust embedded store that works on every target here, so no second engine is needed. Keys: `ui.theme`, `ui.scale`, `log.level`.
