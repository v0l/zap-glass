# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Fixed

- Chat shows messages as soon as the first relay answers, and a sent message appears at once, marked sending, then sent or failed.

## [0.1.0] - 2026-12-29

First release. Packages for Linux (x86_64 and arm64), Windows, macOS (Apple silicon) and Android (arm64).

### Added

- Home with live streams and categories, search, tags, profiles, videos and shorts, laid out like zap.stream at phone, tablet and desktop widths.
- Stream page with live video on Linux, Windows and macOS.
- Live chat with emoji, reactions and mentions, and zaps with a connected wallet.
- Sign in with a Nostr remote signer, a signer app on Android, or a key kept in the system's credential store.
- Account page with profile, follows and settings.
- Dashboard to set up a stream (key, title, goal, category), watch it while live and manage its wallet.
- Video upload.

### Known limits

- The Android app cannot play video yet.
- The Windows installer is not signed and the macOS app is not notarised, so both systems ask before the first start.
- There is no iOS package.
