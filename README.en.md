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

- **Disk × Live Memory App Governance**: View app binary vs. associated data footprint alongside real physical memory (`ri_phys_footprint`) and process counts; inspect `.app` bundle anatomy, URL schemes, and linked background ecosystems; selectively reset or batch-uninstall with pre-action config backups; and adopt manual apps into Homebrew Cask with `CFBundleIdentifier` verification.
- **Native Runtime Monitor & Zero-`lsof` Port Radar**: Direct `libSystem` metrics & XPC family grouping with live memory/swap/CPU sparklines, one-click heavy-app freeze, open-files/volume-lock inspection, `pmset` sleep blocker radar, port exposure audits with batch release, menu-bar quick freeze, and `⌘K` power actions (0 polling when hidden).
- **Discovery, 6-Source Updates & Dual Rollback Vault**: 4-source catalog with batch install queues, pre-install previews, and GitHub Release health checks alongside a full Homebrew console (Brewfile, reverse deps, pin/unpin, service logs, `brew doctor`); concurrent 6-source updates with changelog preview, skip-running, toolchain inventory, and APFS CoW + config backup rollback vaults.
- **Deep Clean, System Doctor & Migration**: 26+ dev caches with inline directory peek, pure-Rust Universal binary batch slimmer, Project Purge (SwiftPM/Web/Flutter/Zig), AI model & duplicate Large Files Radar, APFS snapshot creation/pruning, GPUI Space Lens, and disk-full trend forecasting; plus System Doctor health scoring, `launchd`/BTM/extensions/default-apps governance, full-stack Mac migration bundles, and 22 headless `appcycle` CLI subcommands.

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
