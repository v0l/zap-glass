# zap-glass

A zap.stream client built only from glass_bench parts. The frame and home page are laid out to match the web app at every width, and `zap-glass rects --width W --height H --fixture FILE` prints their boxes as JSON. `scripts/site-measure.ts` records the site the tests compare against.

## Install

Packages are on the [releases page](https://github.com/v0l/zap-glass/releases), with `SHA256SUMS`.

| System | How |
|---|---|
| Debian, Ubuntu (x86_64, arm64) | `sudo apt install ./zap-glass-v<version>-<target>.deb` |
| Arch | the AUR package `zap-glass-bin` |
| Other Linux | unpack the `.tar.gz` and run `./zap-glass` |
| Windows x86_64 | run the `.msi`, or unpack the `.zip`. It is not signed, so SmartScreen asks first |
| macOS 15, Apple silicon | open the `.dmg` and drag the app to Applications. It is not notarised: allow it in System Settings, Privacy and Security |
| Android 8 or later, arm64 | install the `.apk`. No video playback yet |

There is no iOS package. The Linux and macOS packages carry their own LGPL FFmpeg; its licence and source are in the package.

## Releasing

Set `version` in `Cargo.toml`, move the changelog entries under `## [x.y.z] - date`, run `cargo check` and push. Dry run with `gh workflow run release.yml -f tag=vx.y.z` (builds everything, publishes nothing), then push the tag `vx.y.z`.

Repository secrets: `SIGNING_KEYSTORE_BASE64`, `SIGNING_STORE_PASSWORD`, `SIGNING_KEY_PASSWORD`, `SIGNING_KEY_ALIAS` (Android, a tag build fails without them), `APT_API_USER`, `APT_API_PASSWORD` (apt) and `AUR_SSH_KEY` (AUR).

## Build and run

Linux and macOS need the FFmpeg development libraries, ALSA on Linux, and pkg-config and libclang.

```sh
cargo build
zap-glass                 # opens the window
zap-glass --version
zap-glass check --width 390 --height 844 [--json] [--software] [--no-gpu]
zap-glass still --width 1280 --height 800 --out out/wide.png --software
zap-glass still --page home|streams|category|tag|search [--arg ID_OR_TERM] --fixture tests/fixtures/live_events.json --images DIR --width 390 --height 844 --out out/home.png --software
zap-glass events --relay wss://nos.lol [--relay URL] --kind 30311 --limit 100 [--json] [--out FILE]
zap-glass history category:music back back [--json]
zap-glass screens [--page home|category:music|tag:art|search:radio|videos] [--relay URL] [--viewer NPUB] [--json]
zap-glass upload publish VIDEO --title TITLE [--summary TEXT] [--thumb PICTURE] [--server URL] [--json]
zap-glass upload servers [--add URL | --remove URL] [--json]
zap-glass upload files [--json]
zap-glass images --fixture FILE --dir DIR
zap-glass log -n 40
zap-glass config get|set|list|export|import
zap-glass auth status|login --bunker URL|login --nsec-stdin|login --generate|logout [--json]
zap-glass profile check --nip05 NAME@DOMAIN --lud16 NAME@DOMAIN|upload FILE|wallet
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

It needs `kotlinc` (set `KOTLINC`), the API 34 platform and, for the manifest link, the newest installed platform (36 or later). It runs cargo-ndk, aapt2 and the debug key and writes `out/android/zap-glass.apk`; `RELEASE=1 KEYSTORE=... KEYSTORE_PASS=...` signs a release. Run it on an API 34 emulator without a window:

```sh
emulator -avd <name> -no-window -no-audio -gpu swiftshader_indirect -no-snapshot -read-only -port 5570 &
adb -s emulator-5570 install -r out/android/zap-glass.apk
adb -s emulator-5570 shell am start -n stream.zap.glass/android.app.NativeActivity
adb -s emulator-5570 logcat -s zap-glass
```

The app draws (class compact, 411 dp) and connects to the relays. It has no video player on Android. The entry point is `android_main` in `src/lib.rs`.

## iOS

`cargo build --bin zap-glass --target aarch64-apple-ios-sim`, wrap the binary in a `.app` with an `Info.plist` (`stream.zap.glass`) and `xcrun simctl install` it.

## Logging

`tracing` with `tracing-subscriber` and `tracing-appender`: a daily rotating file (7 kept) in `<data dir>/logs/zap-glass.log.*`, plus the console. Level from `ZAP_GLASS_LOG` (env filter syntax), else the `log.level` setting. Panics are logged with a backtrace. Print the tail with `zap-glass log`.

## Config

Settings live in a redb store (`<data dir>/settings.redb`) behind the `ConfigStore` trait (get, set, list, migrate), versioned schema. `<config dir>/zap-glass.toml` is only a one time seed, read when the store is empty and never written. redb is a pure Rust embedded store that works on every target here, so no second engine is needed. Keys: `ui.theme`, `ui.accent`, `ui.scale`, `ui.language`, `log.level`, `auth.signer_timeout_secs`, `account.relays`, `account.search_relays`, `account.provider_relays`, `account.relay_timeout_secs`. Store links open with the `webbrowser` crate (MIT or Apache-2.0, covers all five targets). Signer timeout is how long a remote signer may take to answer, 120 by default.

## Sign in

One `Signer` trait (`src/signer.rs`: public key, sign event, NIP-44 encrypt and decrypt, NIP-98 header) with three implementations: a local key, a NIP-46 remote signer and a NIP-55 Android signer behind an `IntentBridge`, plus a `FakeSigner` for tests. Chat, zaps and go live call only the trait.

Crates, from crates.io: `nostr` 0.45.11 (MIT, keys, NIP-44, NIP-98, NIP-46 types), `nostr-connect` 0.45.4 (MIT, the NIP-46 client), `nostr-sdk` 0.45.7 (MIT, relay pool for profile and follows), `keyring` 4.2.0 (MIT or Apache-2.0, macOS Keychain, Windows Credential Manager, Linux Secret Service) and, on iOS, `apple-native-keyring-store` 1.0.3 (MIT or Apache-2.0, released 2026-11-22, the protected data store) through `keyring-core` 1. `keyring` 4 itself cannot use it on iOS: its `v1` facade refuses iOS and Android, while its macOS build already uses the same crate. `keyring` has no Android store. On Android the local key is wrapped with an AES-GCM key in the Android Keystore (Kotlin glue in `packaging/android/kotlin`, `jni` 0.22.5, MIT or Apache-2.0, released 2026-12-15) and stored in app private storage, and NIP-55 launches the signer app's `nostrsigner:` intent through the same glue. NIP-07 does not apply.

The session (the nsec, or the NIP-46 app key and bunker URL) is stored only in the platform credential store, never in the config store, a log or a file. `scripts/private-keyring.sh CMD` runs CMD under a private D-Bus session with its own `gnome-keyring-daemon`, so tests never touch the user's keyring.

Proofs, run from the repo root (both need `nak` and the first needs `dbus-run-session` and `gnome-keyring-daemon`):

```sh
scripts/private-keyring.sh bash -c 'printf %s "$NSEC" | target/debug/zap-glass --home /tmp/zg auth login --nsec-stdin --json && target/debug/zap-glass --home /tmp/zg auth status && target/debug/zap-glass --home /tmp/zg auth logout'
nak serve --hostname 127.0.0.1 --port 19997 &
nak bunker --sec <hex> -s test ws://127.0.0.1:19997 &
target/debug/zap-glass --home /tmp/zg auth login --bunker 'bunker://...&secret=test'
cargo test --test auth --test relay -- --nocapture
```

`account.relays` (comma separated, default `relay.damus.io`, `nos.lol`, `relay.primal.net`) is a setting: `zap-glass config set account.relays ws://127.0.0.1:7777`. `account.search_relays` is the NIP-50 list search asks (default the web app's four search relays). Tests only ever use loopback relays from `nak serve`.

iOS simulator proof: `scripts/ios-sim-build.sh` on the Mac builds `aarch64-apple-ios-sim` with `packaging/ios/simulator.entitlements` linked in (the protected store needs a keychain access group, the simulator accepts a test one), then `xcrun simctl spawn <udid> <binary> --home /tmp/zg auth login --generate`, `auth status`, `auth sign`, `auth logout`, each a new process. macOS: the login keychain refuses a headless ssh run ("User interaction is not allowed"), so use a temporary keychain from `security create-keychain`, make it the default for the run and delete it after. A physical iPhone is not tested.

Android proof: `scripts/android-proof.sh` runs `zap-glass auth` through an `am instrument` test on a headless API 34 emulator (google_apis x86_64) against Amber 7.2.0 (GPL-3.0, release page https://github.com/greenart7c3/Amber/releases/tag/v7.2.0, `amber-offline-x86_64-v7.2.0.apk`, sha256 de17ea685621f5d946621f51a8aecbb8c396986d1a0feeea8585fe4d8bae9b1e) and scans logcat for the secret. Amber exposes no resource ids for its onboarding, so the script finds each control by its text in a uiautomator dump, taps the center of its bounds, waits on conditions (timeout WAIT_S, default 60 s, the slowest Amber screen on a cold emulator) and refuses an Amber apk whose sha256 differs. Passes at density 420 and 320. A physical phone is not tested.
