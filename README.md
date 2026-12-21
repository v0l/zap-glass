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
zap-glass auth status|login --bunker URL|login --nsec-stdin|login --generate|logout [--json]
zap-glass still --view login|account --width 390 --height 844 --out out/login.png --software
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

Settings live in a redb store (`<data dir>/settings.redb`) behind the `ConfigStore` trait (get, set, list, migrate), versioned schema. `<config dir>/zap-glass.toml` is only a one time seed, read when the store is empty and never written. redb is a pure Rust embedded store that works on every target here, so no second engine is needed. Keys: `ui.theme`, `ui.scale`, `ui.language`, `log.level`, `auth.signer_timeout_secs`, `account.relays`, `account.relay_timeout_secs`. Signer timeout is how long a remote signer may take to answer, 120 by default.

## Sign in

One `Signer` trait (`src/signer.rs`: public key, sign event, NIP-44 encrypt and decrypt, NIP-98 header) with three implementations: a local key, a NIP-46 remote signer and a NIP-55 Android signer behind an `IntentBridge`, plus a `FakeSigner` for tests. Chat, zaps and go live call only the trait.

Crates, from crates.io: `nostr` 0.45.11 (MIT, keys, NIP-44, NIP-98, NIP-46 types), `nostr-connect` 0.45.4 (MIT, the NIP-46 client), `nostr-sdk` 0.45.7 (MIT, relay pool for profile and follows), `keyring` 4.2.0 (MIT or Apache-2.0, macOS Keychain, Windows Credential Manager, Linux Secret Service). `keyring` has no Android or iOS store. On Android the local key is wrapped with an AES-GCM key in the Android Keystore (Kotlin glue in `packaging/android/kotlin`, `jni` 0.22.5, MIT or Apache-2.0, released 2026-12-15) and stored in app private storage; NIP-55 launches the signer app's `nostrsigner:` intent through the same glue. `scripts/android-proof.sh` runs `zap-glass auth` through an `am instrument` test on a headless emulator against Amber 7.2.0 (GPL-3.0, sha256 de17ea685621f5d946621f51a8aecbb8c396986d1a0feeea8585fe4d8bae9b1e for `amber-offline-x86_64-v7.2.0.apk`) and checks logcat for the secret. On iOS the local key method reports no credential store. NIP-07 does not apply.

The session (the nsec, or the NIP-46 app key and bunker URL) is stored only in the platform credential store, never in the config store, a log or a file. `scripts/private-keyring.sh CMD` runs CMD under a private D-Bus session with its own `gnome-keyring-daemon`, so tests never touch the user's keyring.

Proofs, run from the repo root (both need `nak` and the first needs `dbus-run-session` and `gnome-keyring-daemon`):

```sh
scripts/private-keyring.sh bash -c 'printf %s "$NSEC" | target/debug/zap-glass --home /tmp/zg auth login --nsec-stdin --json && target/debug/zap-glass --home /tmp/zg auth status && target/debug/zap-glass --home /tmp/zg auth logout'
nak serve --hostname 127.0.0.1 --port 19997 &
nak bunker --sec <hex> -s test ws://127.0.0.1:19997 &
target/debug/zap-glass --home /tmp/zg auth login --bunker 'bunker://...&secret=test'
cargo test --test auth --test relay -- --nocapture
```

`account.relays` (comma separated, default `relay.damus.io`, `nos.lol`, `relay.primal.net`) is a setting: `zap-glass config set account.relays ws://127.0.0.1:7777`. Tests only ever use loopback relays from `nak serve`.

iOS Keychain: zap-glass 3186, not built.
