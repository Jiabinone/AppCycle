<div align="center">

<img src="assets/icon.svg" alt="AppCycle Logo" width="84" height="84" />

# AppCycle

**Native macOS software lifecycle & runtime governance tool built with pure Rust + GPUI 0.3.0 (Metal)**

Zero Electron / WebView bloat · Zero telemetry · ~`7.0M` Release bundle

[简体中文](./README.md) · **English**

[Official Website](https://jiabinone.github.io/AppCycle/?lang=en) · [Latest Release](https://github.com/Jiabinone/AppCycle/releases/latest) · [Workspaces](https://jiabinone.github.io/AppCycle/?lang=en#features) · [Install & FDA Guide](https://jiabinone.github.io/AppCycle/?lang=en#install)

</div>

---

> **Discover → Install → Lossless Homebrew Adopt → 6-Source Updates / APFS Rollback → Runtime Monitor / Orphan Tracing / Zero-`lsof` Port Radar → Deep Clean / Space Lens → Startup / BTM / Extensions → Complete Uninstall → Machine Migration**

![AppCycle All Apps: Disk composition, live physical memory, and lossless Homebrew adoption](docs/screenshots/apps.jpg)

---

## Highlights

- **Disk × Live Memory App Governance**: View app binary vs. associated data footprint alongside real physical memory (`ri_phys_footprint`) and process counts, collapse vendor suites without double-counting, detect web apps, and adopt manually installed apps into Homebrew Cask with `CFBundleIdentifier` verification.
- **Native Runtime Monitor & Zero-`lsof` Port Radar**: Reads macOS `libSystem` directly and aggregates Helper/WebKit processes via XPC responsibility; supports verified graceful quit, restart-to-reclaim, `SIGSTOP` freeze with auto-thaw safety net, orphan daemon tracing, and instant `:3000` port release from `⌘K` (0 polling when hidden).
- **Discovery, 6-Source Updates & APFS Rollback**: 4-source app catalog + deep Homebrew console; concurrent 6-source update checks (with optional dev toolchains) and zero-overhead APFS CoW pre-update snapshots (`/bin/cp -cR`) with signature-verified rollback.
- **Deep Clean, Startup & Migration**: 26+ dev toolchains, protected AI/Xcode/Docker specialty buckets, Project Purge, and native GPUI Space Lens; unified `launchd` / BTM / browser & system extension governance (5-minute ephemeral privilege session, zero persistent root helper), `Brewfile` / JSON migration, and headless `appcycle` CLI.

Explore all 11 native screenshots, interactive `appcycle` CLI reference, keyboard shortcuts, 10-year signing & Full Disk Access guide, and red-team security gates on the **[AppCycle Website →](https://jiabinone.github.io/AppCycle/?lang=en)**.

---

## Quick Install

### Option 1: Homebrew Tap (Recommended)

```bash
brew tap jiabinone/tap
# Homebrew 7+ requires trusting third-party taps once:
brew trust jiabinone/tap
brew install --cask jiabinone/tap/appcycle
```

### Option 2: GitHub Releases

Download `AppCycle-<ver>-arm64-macos.zip` from [GitHub Releases](https://github.com/Jiabinone/AppCycle/releases/latest) (includes `.sha256` digest and offline Ed25519 `.sig` signature; in-app updater verifies both before atomic swap).

### Option 3: Build from Source

> Requires Xcode Metal Toolchain (if `metal` is missing, run `xcodebuild -downloadComponent MetalToolchain`).

```bash
git config core.hooksPath .githooks
./scripts/verify_guards.sh && ./scripts/check_dependencies.sh && ./scripts/check.sh
./scripts/install.sh
```

> For first-launch steps, Full Disk Access (FDA) preservation across upgrades, and zero-cost 10-year local signing for source builds, see the [Install & FDA Guide](https://jiabinone.github.io/AppCycle/?lang=en#install).

---

## Community & Credits

- Thanks to the [LINUX DO](https://linux.do) community for feedback, discussions, and real-world testing.
- UI powered by [GPUI](https://github.com/zed-industries/gpui).

---

## Star History

<a href="https://www.star-history.com/#Jiabinone/AppCycle&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=Jiabinone/AppCycle&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=Jiabinone/AppCycle&type=Date" />
    <img alt="Star History Chart" src="https://api.star-history.com/svg?repos=Jiabinone/AppCycle&type=Date" />
  </picture>
</a>
