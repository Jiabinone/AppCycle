import type { Dictionary } from './types';
import { SITE } from '../data/site';

export const en: Dictionary = {
  meta: {
    title: 'AppCycle — Native macOS App Lifecycle & Runtime Manager',
    description:
      'Pure Rust + GPUI 0.3.0 (Metal) native macOS software lifecycle and runtime governance tool. ~7.0 MB bundle, zero Electron, zero telemetry.',
  },
  skipToContent: 'Skip to main content',
  nav: {
    features: 'Workspaces',
    runtime: 'Runtime',
    cli: 'CLI',
    install: 'Install',
    faq: 'FAQ',
    download: 'Download',
    toggleLangLabel: '切换至简体中文',
  },
  hero: {
    eyebrowPrefix: 'Built with',
    eyebrowBadge: 'Rust',
    eyebrowSuffix: `+ GPUI 0.3.0 (Metal) · ${SITE.version}`,
    headline: 'Own every macOS app from install to runtime',
    subheadlineLead: 'Pure Rust & Metal in ~7.0 MB—zero Electron, zero telemetry. Unify discovery, Homebrew adoption, 6-source updates, ',
    subheadlineLink: 'real physical memory & ports',
    subheadlineTail: ', deep cleanup, and machine migration.',
    primaryCta: `Download for Mac (${SITE.version})`,
    secondaryCta: 'View on GitHub',
    brewHint: 'Or copy: brew install --cask jiabinone/tap/appcycle',
    copied: 'Copied Homebrew command',
    zoomHint: 'Expand',
    popoverAlt: 'AppCycle Menu Bar Popover showing free disk space, unified memory pressure, and one-click quit for top memory hogs',
    tabs: [
      {
        id: 'apps',
        label: 'All Apps',
        image: 'screenshots/apps.jpg',
        alt: 'AppCycle All Apps: disk composition, live physical memory, and lossless Homebrew adoption',
        caption: 'Disk × memory insight with .app bundle anatomy, linked background ecosystems, batch uninstall, and lossless Homebrew adoption.',
      },
      {
        id: 'runtime',
        label: 'Runtime Monitor',
        image: 'screenshots/runtime.jpg',
        alt: 'AppCycle Runtime Monitor: unified memory pressure, XPC app families, and zero-lsof port radar',
        caption: 'Live memory/CPU sparklines, XPC app families, sleep blocker radar, and port exposure audits.',
      },
      {
        id: 'discover',
        label: 'Discover & Brew',
        image: 'screenshots/discover.jpg',
        alt: 'AppCycle Discover: 4-source app catalog and deep Homebrew console',
        caption: 'Batch install queue, pre-install previews, and custom source health checks alongside Homebrew pin, service logs, and doctor.',
      },
      {
        id: 'updates',
        label: '6-Source Updates',
        image: 'screenshots/updates.jpg',
        alt: 'AppCycle Updates: 6-source concurrent update detection and APFS CoW snapshots',
        caption: '6-source updates with changelog previews, skip-running, toolchain inventory, and dual rollback vaults.',
      },
      {
        id: 'cleanup',
        label: 'Deep Clean',
        image: 'screenshots/cleanup.jpg',
        alt: 'AppCycle Deep Clean: dev caches, Large Files Radar, APFS snapshots, and Space Lens',
        caption: '26+ dev caches with inline peek, Universal binary slimmer, AI/duplicate file radar, and APFS snapshot pruning.',
      },
      {
        id: 'startup',
        label: 'Startup & BTM',
        image: 'screenshots/startup.jpg',
        alt: 'AppCycle Startup: launchd, BTM background items, and extension governance',
        caption: 'launchd plist & log inspection, BTM zombie batch cleanup, and extension toggling with zero persistent root.',
      },
    ],
  },
  techStrip: {
    label: 'Direct native macOS primitives, zero WebView overhead',
    items: [
      'Rust 2024',
      'GPUI 0.3.0',
      'Metal GPU',
      'libSystem',
      'APFS CoW',
      'CoreServices',
      '~7.0 MB',
      '0 Telemetry',
    ],
  },
  runtimeTheater: {
    heading: 'Understands app families better than Activity Monitor',
    subheading:
      'No fake sudo purge tricks. Read real physical footprint from libSystem, roll WebKit & Helper sandboxes back into their host via XPC responsibility, and stay in flow with ⌘K.',
    ctaLabel: 'Explore CLI process & port commands →',
    steps: [
      {
        id: 'xpc',
        title: 'Live sparklines, XPC families & sleep blocker radar',
        description:
          'Reads rusage_info_v4 and vm_pressure_level directly with live memory/swap/CPU sparklines; supports one-click heavy-app freeze, subprocess command/open-files/volume-lock inspection, orphan triage cleanup, and pmset sleep blocker radar. Menu bar popover adds quick freeze and active ports with zero idle polling.',
        image: 'screenshots/runtime.jpg',
        alt: 'AppCycle Runtime Monitor showing unified memory pressure, XPC families, and orphan tracing',
        meta: 'Sparklines · XPC families · Sleep blockers · 0-poll idle',
      },
      {
        id: 'palette',
        title: '⌘K power actions & port exposure radar',
        description:
          'Hit ⌘K anywhere to jump across workspaces, freeze/thaw app families, reveal apps in Finder, or run System Doctor; type :3000 to inspect ports and cwd without lsof, audit LAN vs. loopback exposure, open in browser, or batch-release dev ports.',
        image: 'screenshots/command-palette.jpg',
        alt: 'Global Cmd+K command palette with instant navigation and port release',
        meta: '⌘K · Port exposure audit · Power actions · Native IME',
      },
      {
        id: 'shortcuts',
        title: 'Keyboard-first workflow & custom bindings',
        description:
          'Switch all 7 workspaces with ⌘1–⌘7, pull up the ⌘/ reference overlay anytime, and customize core bindings in Settings with native macOS IME support across every input.',
        image: 'screenshots/shortcuts.jpg',
        alt: 'Cmd+/ keyboard shortcuts reference modal',
        meta: '⌘1–⌘7 · ⌘/ · Customizable keybindings',
      },
    ],
  },
  loopSection: {
    heading: 'Your entire macOS app loop, unified.',
    subheading: 'One cohesive native tool from installation and updates to deep cleanup, audit logs, and Mac migration.',
    tabs: [
      {
        id: 'adopt',
        label: 'Adopt & Inspect',
        title: 'Deep app anatomy, selective reset & lossless Homebrew adoption',
        description:
          'Double-verifies CFBundleIdentifier and /Applications paths to adopt manual installs into Homebrew Cask, alongside .app anatomy, URL schemes, linked background ecosystems, and batch safe uninstall.',
        image: 'screenshots/apps.jpg',
        alt: 'All Apps lossless Homebrew Cask adoption',
        bullets: [
          'Inspect .app bundle anatomy, detect Electron / Tauri / Catalyst frameworks, and parse URL schemes & supported file types',
          'Linked Ecosystem card surfaces each app’s launchd items, extensions, and BTM tasks; supports selective reset & pre-uninstall config backups',
          'Multi-select batch uninstall, granular residual picker, and one-click Markdown / CSV inventory & diagnostics export',
        ],
      },
      {
        id: 'updates',
        label: 'Updates & Vault',
        title: '6-source updates, toolchain inventory & dual rollback vaults',
        description:
          'Scans Homebrew, Sparkle, Electron, Mac App Store (zero-login), Cask API, and dev toolchains with changelog previews, skip-running, and selective batch upgrades backed by automatic snapshots.',
        image: 'screenshots/updates.jpg',
        alt: '6-source concurrent updates and APFS rollback',
        bullets: [
          'Inline changelog previews with breaking-change highlights, skip-running toggle, and an expandable local dev toolchain inventory drawer',
          'Dual Rollback Vault unifies APFS CoW app-version snapshots and pre-reset config backups with signature-verified restore and batch pruning',
          'Discover adds a batch install queue, pre-install preview drawer, and GitHub Release auto-fill & link health checks for custom sources',
        ],
      },
      {
        id: 'cleanup',
        label: 'Space & Slim',
        title: 'Cache peek, Universal slimmer, Large Files & APFS snapshots',
        description:
          'Covers 26+ dev caches with inline directory peek, pure-Rust Universal binary batch slimmer, Project Purge, AI model & duplicate Large Files Radar, APFS snapshot creation/pruning, and Space Lens.',
        image: 'screenshots/cleanup.jpg',
        alt: 'Deep Clean, Large Files Radar, APFS snapshots, and Space Lens',
        bullets: [
          'Universal Binary Slimmer parses Fat Mach-O slices in pure Rust to estimate savings, inspect per-binary slices, and quit running apps cleanly',
          'Large Files Radar detects AI model weights (.gguf, .safetensors, etc.), deduplicates exact copies keeping the newest, and aggregates folder hotspots',
          'Space Lens adds custom folders, category breakdown, top files, multi-select cleanup & bookmarks; Project Purge covers SwiftPM, Web, Flutter, and Zig',
        ],
      },
      {
        id: 'history',
        label: 'Audit & Trends',
        title: 'Reclaimed-space audit log + storage trend & disk-full forecast',
        description:
          'Tracks upgrades, cleanups, uninstalls, and config changes with cumulative reclaimed-space totals and filtered pruning, paired with an interactive storage timeline and disk-full ETA.',
        image: 'screenshots/history.jpg',
        alt: 'Activity Log and Storage Growth Trend Tracker',
        bullets: [
          'Interactive multi-baseline bar timeline estimates daily burn rate and disk-full ETA, with side-by-side comparison between any two baselines',
          'Filter history by category, reclaimed space, or timeframe, prune old entries safely, and export Markdown or JSON audit reports',
          '100% local 0o600 persistence under ~/Library/Application Support/com.appcycle.desktop/',
        ],
      },
      {
        id: 'settings',
        label: 'Doctor & Migrate',
        title: 'System Doctor, security forensics, default apps & full-stack migration',
        description:
          'Run a visual 0–100 System Doctor health check with trend diffs, inspect app signing forensics and prune duplicates, probe any extension/UTI/scheme handler, and export full-stack Mac migration bundles.',
        image: 'screenshots/settings.jpg',
        alt: 'Settings, Security & Privacy Audit, default handlers, and Brewfile migration',
        bullets: [
          'System Doctor scores 5 telemetry dimensions, tracks historical score deltas, and jumps directly to each module or copies fix commands',
          'Security Audit adds inline signing/entitlement forensics and duplicate .app removal; Default Apps probes any extension/UTI and batch-sets code editors',
          'Full-stack Mac Migration Bundle unifies Brewfiles, default handlers, custom sources, and toolchains alongside one-click Settings Profile backup/restore',
        ],
      },
    ],
  },
  ecosystemSection: {
    heading: 'Works across your entire macOS software stack',
    subheading: 'Homebrew, App Store, Sparkle, GitHub Releases, and dev toolchains—governed under one roof.',
    pills: [
      { name: 'Homebrew Cask', tag: 'Adopt / Update' },
      { name: 'Homebrew Formula', tag: 'leaves / deps' },
      { name: 'Mac App Store', tag: 'Zero-login check' },
      { name: 'Sparkle Appcast', tag: 'EdDSA verified' },
      { name: 'Electron', tag: 'Auto-detected' },
      { name: 'GitHub Releases', tag: 'arm64 matching' },
      { name: 'Custom JSON', tag: 'Visual sources' },
      { name: 'Rust / Cargo', tag: 'rustup / target' },
      { name: 'Node / npm / pnpm', tag: 'Global toolchains' },
      { name: 'Xcode & Simulators', tag: 'Protected bucket' },
      { name: 'Ollama / LM Studio', tag: 'AI model guard' },
      { name: 'Docker / OrbStack', tag: 'Safe cleanup' },
      { name: 'launchd & BTM', tag: 'Background items' },
      { name: 'Safari / Chrome / Arc', tag: 'WebApps & Exts' },
      { name: 'APFS CoW & Snapshots', tag: 'Rollback / Prune' },
      { name: 'Codesign & TCC Audit', tag: 'Security forensics' },
      { name: 'Universal Mach-O', tag: 'Batch slimmer' },
      { name: 'SwiftPM / Flutter / Zig', tag: 'Project Purge' },
    ],
    wildcard: 'Drop any .app to inspect immediately',
  },
  bentoSection: {
    heading: 'Hardened by automated gates, end to end.',
    subheading: 'Weight limits, memory safety, untrusted file parsing, and privilege boundaries enforced on every build.',
    cards: [
      {
        id: 'size',
        title: '7.5 MB strict bundle gate',
        description: 'scripts/bundle.sh aborts packaging if the app bundle ever exceeds 8.0 MB—zero runtime bloat.',
        metric: '7.5 / 8.0 MB',
      },
      {
        id: 'guards',
        title: '0 unwrap / panic! in prod',
        description: 'verify_guards.sh enforces strict architecture boundaries, version parity, clippy -D warnings, and 700+ automated unit tests.',
        metric: '700+ Tests',
      },
      {
        id: 'plist',
        title: 'Zero-heap untrusted .plist defense',
        description: 'O_NOFOLLOW | O_NONBLOCK, 2 MiB file cap, and node (32,768) + byte (4 MiB) budgets block bplist DAG memory bombs.',
        metric: 'O_NOFOLLOW',
      },
      {
        id: 'priv',
        title: '5-minute ephemeral auth, zero root daemon',
        description: 'Nothing installed in /Library/PrivilegedHelperTools. Isolated via env -i, 256-bit token, and LOCAL_PEERCRED UID check; never touches com.apple.*.',
        metric: '5-Min TTL',
      },
      {
        id: 'supply',
        title: 'Supply-chain & Ed25519 verification',
        description: 'cargo-deny audits RustSec advisories & licenses; self-updates verify SHA-256 + offline Ed25519 signature before atomic swap.',
        metric: 'Ed25519',
      },
      {
        id: 'icon',
        title: 'Isolated icon extraction worker',
        description: 'Checks cache ownership & write bits, writes exclusively with PNG magic check, 3s sips timeout, and short-lived AppKit subprocess isolation.',
        metric: 'Isolated',
      },
    ],
  },
  cliSection: {
    heading: 'One binary. Full headless CLI included.',
    subheading: 'Zero GUI popups, BrokenPipe safe, escape-sequence sanitized, with --json and --markdown output across all 22 subcommands.',
    symlinkLabel: 'Symlink into PATH (also one-click copyable in Settings)',
    copyLabel: 'Copy',
    copiedLabel: 'Copied',
    categories: [
      { id: 'all', label: 'All (22)' },
      { id: 'runtime', label: 'Memory & Ports' },
      { id: 'inspect', label: 'Inspect & Audit' },
      { id: 'clean', label: 'Clean & Snapshots' },
      { id: 'migrate', label: 'Adopt & Migrate' },
    ],
    commands: [
      {
        command: 'appcycle doctor --markdown --strict',
        category: 'inspect',
        description: 'Run full system health check with 0–100 score, findings, and fix suggestions (--strict exits non-zero on critical)',
        sampleOutput: [
          'System Doctor Score: 88 / 100  (Healthy)',
          '  [WARN] 3 orphan LaunchAgents consuming background resources',
          '  [INFO] 2.14 GB reclaimable across dev caches & Universal slices',
        ],
      },
      {
        command: 'appcycle ps --sleep-blockers --markdown',
        category: 'runtime',
        description: 'Inspect unified memory pressure, XPC-merged app families, orphan daemons, or pmset sleep blockers',
        sampleOutput: [
          'MEMORY PRESSURE: Normal   USED: 12.41 GB / 16.00 GB   SWAP: 3.70 GB',
          'FAMILY              PROCS   PHYS MEM    CPU     STATE',
          'ChatGPT                28    3.63 GB   12.4%    Running',
          'Sleep Blockers: 1 active PreventUserIdleSystemSleep assertion',
        ],
      },
      {
        command: 'appcycle ports --exposed --markdown',
        category: 'runtime',
        description: 'Audit LAN vs. loopback port exposure without lsof, kill a port, or --release-dev --yes to batch-free dev ports',
        sampleOutput: [
          'PROTO  PORT   EXPOSURE      PID    PROCESS   CWD',
          'TCP    3000   LAN 0.0.0.0   48219  node      /Users/dev/workspace/web-app',
          'Exposure Summary: 1 LAN exposed · 4 loopback only',
        ],
      },
      {
        command: 'appcycle apps --arch universal --sort size --markdown',
        category: 'inspect',
        description: 'Filter and export installed apps (--json / --markdown / --csv), or run apps inspect <app> --security',
        sampleOutput: [
          'APP              ARCH        SIZE       SOURCE     LAST USED',
          'Xcode            Universal   12.80 GB   App Store  2h ago',
          'Docker Desktop   Universal    2.14 GB   Homebrew   1d ago',
        ],
      },
      {
        command: 'appcycle clean --kind cache,orphan --apply --yes',
        category: 'clean',
        description: 'Safely clean app caches, orphan residuals, installers, Xcode, and AI model caches (dry-run by default)',
        sampleOutput: [
          'Cleanup Plan: 18 targets selected (reclaimable 4.62 GB)',
          '-> Safely reclaimed 4.62 GB (0 protected paths touched)',
        ],
      },
      {
        command: 'appcycle slim --min-mb 20 --apply --yes',
        category: 'clean',
        description: 'Inspect and batch-thin redundant x86_64 slices from Universal (arm64 + x86_64) apps in pure Rust',
        sampleOutput: [
          'Universal Apps Scanned: 14 candidates · Reclaimable: 1.92 GB',
          '-> Thinned 12 apps safely (2 running apps skipped)',
        ],
      },
      {
        command: 'appcycle startup --btm --zombies --markdown',
        category: 'inspect',
        description: 'Audit launchd startup items & BTM zombie background tasks, or safely toggle user LaunchAgents',
        sampleOutput: [
          'launchd: 19 enabled · 2 broken  |  BTM: 14 items (3 orphaned zombies)',
        ],
      },
      {
        command: 'appcycle toolchain --outdated --markdown',
        category: 'inspect',
        description: 'Audit 9 dev toolchain ecosystems offline, check outdated versions, or --apply --yes to batch-upgrade safely',
        sampleOutput: [
          'ECOSYSTEM   INSTALLED   OUTDATED   STATUS',
          'rustup      1.85.0      1.86.0     Update available',
          'pnpm        10.5.2      10.6.1     Update available',
        ],
      },
      {
        command: 'appcycle scan --json',
        category: 'inspect',
        description: 'Scan installed apps, associated data, cleanable caches, and startup items',
        sampleOutput: [
          '{ "apps": 101, "total_bytes": 97656821760, "cleanable_bytes": 10458241024, "startup_enabled": 19 }',
        ],
      },
      {
        command: 'appcycle updates --source homebrew --skip-running --apply --yes',
        category: 'inspect',
        description: 'Check or filter updates across 6 sources, skip running apps, and safely batch-upgrade Homebrew or toolchains',
        sampleOutput: [
          'Checked 6 sources (Homebrew, Sparkle, Electron, App Store, Cask API, Toolchain).',
          'Upgraded 3 Homebrew casks (1 running app skipped).',
        ],
      },
      {
        command: 'appcycle adopt --json',
        category: 'migrate',
        description: 'Find manually installed apps eligible for lossless Homebrew Cask adoption',
        sampleOutput: [
          '5 manual apps matched (CFBundleIdentifier + /Applications):',
          '  vmpal  |  cursor  |  obsidian  |  orbstack  |  zed',
        ],
      },
      {
        command: 'appcycle purge --days 14 --kind rust,node,swift --apply --yes',
        category: 'clean',
        description: 'Filter stale build artifacts by folder, ecosystem (12 kinds incl. SwiftPM/Flutter/Zig), or size and reclaim safely',
        sampleOutput: [
          'Scanning project roots (stale >= 14 days)...',
          'Reclaimed 14.82 GB across 9 projects (physical st_blocks).',
        ],
      },
      {
        command: 'appcycle export brewfile',
        category: 'migrate',
        description: 'Export a migration Brewfile or full app JSON manifest',
        sampleOutput: [
          `# Generated by AppCycle ${SITE.version}`,
          'tap "jiabinone/tap"',
          'cask "jiabinone/tap/appcycle"',
          'brew "ripgrep"',
        ],
      },
      {
        command: 'appcycle brew doctor --markdown',
        category: 'inspect',
        description: 'Homebrew inventory, doctor diagnostics, services, package info, cleanup dry-run, autoremove, and Brewfile export',
        sampleOutput: [
          'Homebrew Doctor: Healthy (0 warnings) · 24 leaves · 38 casks · 4 services',
        ],
      },
      {
        command: 'appcycle extensions --json',
        category: 'inspect',
        description: 'List system extensions, PlugInKit plugins, input methods, QuickLook, and browser extensions',
        sampleOutput: [
          'System Extensions: 2 | PlugInKit: 14 | Browser Extensions: 11',
        ],
      },
      {
        command: 'appcycle space ~/Developer --json',
        category: 'clean',
        description: 'Compute true physical disk usage proportions for any directory',
        sampleOutput: [
          '~/Developer  total 28.40 GB',
          '  42.1%  11.96 GB  AppCycle/target',
          '  31.4%   8.92 GB  CoreSimulator',
        ],
      },
      {
        command: 'appcycle rollbacks --json',
        category: 'clean',
        description: 'List local APFS CoW pre-update snapshots and code-signature status',
        sampleOutput: [
          'APP       VERSION   CREATED               COW_SNAPSHOT   SIGNATURE',
          'Raycast   1.92.0    2026-12-20 18:42:10   verified       Developer ID OK',
        ],
      },
      {
        command: 'appcycle defaults --json',
        category: 'migrate',
        description: 'Inspect default handlers for URL schemes and code/document/media extensions',
        sampleOutput: [
          'https -> Safari.app | .md -> Obsidian.app | .rs -> Zed.app',
        ],
      },
      {
        command: 'appcycle large-files --kind ai-model --duplicates --markdown',
        category: 'clean',
        description: 'Scan personal or custom folders for oversized, stale, AI model, or exact duplicate files while skipping macOS packages',
        sampleOutput: [
          'Large Files (>= 100 MB): 6 AI models found, 18.40 GB total (2 duplicate copies)',
          '  - 4.68 GB  [AI Model]  ~/.ollama/models/blobs/sha256-9a3f...  (45 days ago)',
        ],
      },
      {
        command: 'appcycle snapshots --prune-keep 3 --markdown',
        category: 'clean',
        description: 'List or create local APFS snapshots on /, or dry-run and safely prune by retention policy',
        sampleOutput: [
          'APFS Local Snapshots (5 found · 58.4 GB available on /)',
          'Prune Plan (keep latest 3): 2 older snapshots eligible for removal (dry-run)',
        ],
      },
      {
        command: 'appcycle trend --record && appcycle trend --json',
        category: 'inspect',
        description: 'Capture a storage baseline or diff current app binary/data growth against history',
        sampleOutput: [
          'Storage Trend (baseline 2026-12-23 09:00 UTC · 7d)',
          '  Free Space: -4.20 GB | Managed Apps: +2.85 GB | Cleanable: +1.10 GB',
        ],
      },
      {
        command: 'appcycle audit --duplicates-only --json',
        category: 'inspect',
        description: 'Audit app codesign, Apple notarization, privacy entitlements, and duplicate installs',
        sampleOutput: [
          'Security Audit complete: 98 apps audited (82 notarized · 14 unsigned/ad-hoc · 7 system ext · 0 duplicate groups)',
        ],
      },
    ],
  },
  comparisonSection: {
    heading: 'Built native, not wrapped.',
    subheading: 'Replace heavy Electron cleaners and ad-hoc terminal scripts with a single 7 MB Rust workspace.',
    colCapability: 'Capability',
    colAppCycle: 'AppCycle (Rust + GPUI)',
    colOthers: 'Cleaners & ad-hoc scripts',
    rows: [
      {
        capability: 'Bundle weight & idle cost',
        appcycle: '~7.0 MB native Metal UI, 0 polling when hidden',
        alternatives: '150–400 MB Electron wrappers, constant background drain',
      },
      {
        capability: 'Memory & process control',
        appcycle: 'Direct rusage_info_v4 + XPC families + safe SIGSTOP freeze',
        alternatives: 'Blunt kill signals or fake sudo purge cache flushes',
      },
      {
        capability: 'Local dev port governance',
        appcycle: 'Zero-lsof socket & cwd radar, instant :3000 kill via ⌘K',
        alternatives: 'Manual lsof -i :3000 & kill -9 in terminal',
      },
      {
        capability: 'Updates & rollback safety',
        appcycle: '6-source updates + zero-overhead APFS CoW snapshots',
        alternatives: 'Single update channel, manual reinstall on regression',
      },
      {
        capability: 'Privilege & telemetry model',
        appcycle: '5-minute ephemeral session, zero root daemon, zero telemetry',
        alternatives: 'Persistent PrivilegedHelperTools & closed telemetry',
      },
      {
        capability: 'Headless automation',
        appcycle: '22 built-in --json / --markdown CLI subcommands in one binary',
        alternatives: 'GUI-only or unstructured shell output',
      },
    ],
  },
  installAndFaq: {
    installHeading: 'Install AppCycle',
    installSubheading: 'Install via Homebrew Tap, download signed GitHub Releases, or build directly from source.',
    tabs: {
      homebrew: {
        label: 'Homebrew Tap',
        desc: 'Install via Cask Tap and stay updated with brew or AppCycle’s verified in-app updater.',
        note: 'Homebrew 7+ requires trusting a third-party tap once: brew trust jiabinone/tap',
      },
      release: {
        label: 'GitHub Releases',
        desc: `Download AppCycle-${SITE.version.slice(1)}-arm64-macos.zip with .sha256 and offline Ed25519 .sig artifacts.`,
        cta: `Download ${SITE.version} on Releases`,
        checks: [
          'In-app updater verifies SHA-256 digest + offline Ed25519 public-key signature first',
          'Checks version, CFBundleIdentifier, and signing identity before atomic same-volume swap',
        ],
      },
      source: {
        label: 'Build from Source',
        desc: 'Run repository guards, cargo-deny, Clippy, and 700+ unit tests before signing and installing to /Applications/AppCycle.app.',
        note: 'Requires Xcode Metal Toolchain (if metal is missing, run xcodebuild -downloadComponent MetalToolchain).',
      },
    },
    faqHeading: 'Frequently asked questions',
    faqs: [
      {
        question: 'How do I handle first launch and Full Disk Access (FDA)?',
        answer: [
          'Because this open-source project does not purchase a paid Apple Developer Program ($99/yr) notarization certificate, click "Open Anyway" once in System Settings → Privacy & Security on first launch.',
          'Then enable AppCycle under Full Disk Access on the same page so it can measure protected containers (like Safari and Mail) and clean leftovers accurately.',
        ],
      },
      {
        question: 'Will upgrades reset Full Disk Access? (10-year pinned certificate)',
        answer: [
          `No. Starting with v0.1.7, official releases are signed with a fixed 10-year certificate (${SITE.cert.name}, valid until ${SITE.cert.validUntil}) anchored by its SHA-1 leaf hash.`,
          'Simply overwrite /Applications/AppCycle.app or use in-app updates—never click "-" to remove the old entry in System Settings—and macOS automatically preserves your FDA grant.',
        ],
        codeBlock: `Certificate: ${SITE.cert.name} (until ${SITE.cert.validUntil})\nSHA-1:       ${SITE.cert.sha1}\nRequirement: ${SITE.cert.designatedRequirement}`,
      },
      {
        question: 'How can source-build users keep FDA forever at zero cost?',
        answer: [
          '1. Open macOS Keychain Access → Keychain Access → Certificate Assistant → Create a Certificate…',
          '2. Name it AppCycle Local Dev, select Self Signed Root + Code Signing, override validity to 3650 days, and back up the .p12.',
          '3. Double-click the certificate in the login keychain, expand Trust, and set Code Signing to Always Trust.',
          '4. Run ./scripts/install.sh (or pass APPCYCLE_CODESIGN_IDENTITY="..."). Every local rebuild will automatically inherit Full Disk Access.',
        ],
      },
      {
        question: 'Does AppCycle collect telemetry or phone home?',
        answer: [
          'Zero behavioral telemetry. Configs, APFS snapshots, and logs live locally in ~/Library/Application Support/com.appcycle.desktop/.',
          'Network requests occur only for update checks and discovery (iTunes Lookup, app-declared appcasts, Homebrew, GitHub), and Offline Mode disables all automatic checks completely.',
        ],
      },
      {
        question: 'Why is there no one-click "free RAM / sudo purge" button?',
        answer: [
          'Flushing the OS disk page cache creates an illusion of free RAM while slowing down file I/O.',
          'AppCycle gives you Activity Monitor–grade physical memory metrics grouped by XPC app family so you can gracefully quit, restart bloated apps, or safely SIGSTOP-freeze idle memory hogs.',
        ],
      },
    ],
  },
  closingCta: {
    heading: 'Get AppCycle',
    subheading: '7 MB of pure Rust & Metal. Take back control of your macOS apps and runtime.',
    primaryCta: `Download for Mac (${SITE.version})`,
    secondaryCta: 'Star on GitHub',
  },
  footer: {
    tagline: 'Native macOS app lifecycle & runtime governance built with pure Rust + GPUI.',
    productTitle: 'Product',
    resourcesTitle: 'Resources',
    communityTitle: 'Community',
    productLinks: [
      { label: 'Workspaces', href: '#features' },
      { label: 'Runtime & Ports', href: '#runtime' },
      { label: 'Security Gates', href: '#security' },
      { label: 'Headless CLI', href: '#cli' },
    ],
    resourceLinks: [
      { label: 'GitHub Releases', href: SITE.allReleasesUrl, external: true },
      { label: '中文 README', href: `${SITE.repoUrl}/blob/master/README.md`, external: true },
      { label: 'English README', href: `${SITE.repoUrl}/blob/master/README.en.md`, external: true },
      { label: 'Star History', href: SITE.starHistoryUrl, external: true },
    ],
    communityLinks: [
      { label: 'GitHub', href: SITE.repoUrl },
      { label: 'Issues', href: `${SITE.repoUrl}/issues` },
      { label: 'LINUX DO', href: SITE.linuxDoUrl },
      { label: 'Zed GPUI', href: SITE.gpuiUrl },
    ],
    copyright: 'AppCycle · Rust + GPUI 0.3.0 (Metal) · Built with feedback from LINUX DO',
  },
  lightbox: {
    closeLabel: 'Close preview',
    escHint: 'Press Esc to close',
  },
};
