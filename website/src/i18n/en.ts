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
          'Remove a recent search without losing trending results. Browse cached rankings offline and match GitHub releases to your Mac’s processor.',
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
          'Large Files counts hard links once within your selection and checks file identity again before removal.',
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
          'Damaged history files are preserved. Refresh the list before deleting baselines changed by another window.',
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
          'System Doctor marks incomplete disk or snapshot readings and compares only checks that succeeded both times.',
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
    subheading: 'Run 23 subcommands from Terminal. Filter activity, preview cleanup, or set failure thresholds for automated checks.',
    symlinkLabel: 'Symlink into PATH (also one-click copyable in Settings)',
    copyLabel: 'Copy',
    copiedLabel: 'Copied',
    categories: [
      { id: 'all', label: 'All (23)' },
      { id: 'runtime', label: 'Memory & Ports' },
      { id: 'inspect', label: 'Inspect & Audit' },
      { id: 'clean', label: 'Clean & Snapshots' },
      { id: 'migrate', label: 'Adopt & Migrate' },
    ],
    commands: [
      {
        command: 'appcycle doctor --min-score 90 --markdown',
        category: 'inspect',
        description: 'Print the health report and return a nonzero exit code for scores below 90.',
        sampleOutput: [
          '# AppCycle System Health Report',
          '- **Health Score**: **88/100** (Good)',
        ],
      },
      {
        command: 'appcycle history --search Xcode --reclaimed --limit 3',
        category: 'inspect',
        description: 'Search titles and details for Xcode and show up to three recent actions that freed space.',
        sampleOutput: [
          'Activity records: 1 · Reclaimed 512.0 MB',
          '[Clean] [2026-12-18 10:30] Xcode — Build cache (-512.0 MB)',
        ],
      },
      {
        command: 'appcycle ps --sleep-blockers --search backup --markdown',
        category: 'runtime',
        description: 'Find backup tasks that prevent sleep by process name, assertion type or reason.',
        sampleOutput: [
          '# AppCycle Sleep Blockers & Power Assertions Report',
          '- PreventSystemSleep: 0 | PreventUserIdleSystemSleep: 1 | PreventUserIdleDisplaySleep: 0',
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
        command: 'appcycle clean --kind cache,orphan',
        category: 'clean',
        description: 'Preview cache and orphan cleanup targets and estimated savings.',
        sampleOutput: [
          'Safe dry-run mode · 18 planned, 4.62 GB reclaimable',
          'Skipped 2 running, 0 unsafe and 1 by policy',
        ],
      },
      {
        command: 'appcycle slim --min-mb 20 --markdown',
        category: 'clean',
        description: 'Estimate the space you could reclaim from Intel slices in Universal apps.',
        sampleOutput: [
          '# AppCycle Universal Binary Slim Report',
          '- Scanned apps: 14',
          '- Eligible apps: 12 (blocked: 2)',
          '- Total Universal size: 6.40 GB · Estimated reclaimable: 1.92 GB',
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
        command: 'appcycle updates --source homebrew --skip-running --markdown',
        category: 'inspect',
        description: 'List Homebrew updates, skipping running apps while keeping same-named command-line tools.',
        sampleOutput: [
          '# AppCycle Pending Updates',
          '> Generated at: 2026-12-18 10:30 · 3 updates (Homebrew 3)',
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
        command: 'appcycle purge --days 14 --kind rust,node,swift --markdown',
        category: 'clean',
        description: 'Review Rust, Node and Swift build artifacts idle for at least 14 days.',
        sampleOutput: [
          '# AppCycle — Developer Project Purge Audit Report',
          '- **Scan Roots**: ~/Developer',
          '- **Total Artifacts**: 9 (14.82 GB)',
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
        command: 'appcycle extensions --orphans --json',
        category: 'inspect',
        description: 'List extensions without a matched host app. Add --search to narrow the results.',
        sampleOutput: [
          '[]',
        ],
      },
      {
        command: 'appcycle space "~/Developer" --top-files 2',
        category: 'clean',
        description: 'List the two largest files in your developer folder by allocated size.',
        sampleOutput: [
          'Largest files (2) · ~/Developer',
          '  -    4.20 GB  [Archives & Images]  Archives/build.dmg',
          '  -    2.00 GB  [Media]  Demo.mov',
        ],
      },
      {
        command: 'appcycle rollbacks --app Paper --latest',
        category: 'clean',
        description: 'Find the latest rollback snapshot by app name or bundle ID.',
        sampleOutput: [
          '  - Paper v2.1 (2026-12-18 10:30, 38.0 MB)  org.example.paper',
        ],
      },
      {
        command: 'appcycle defaults --query https://',
        category: 'migrate',
        description: 'Show the default HTTPS handler and available browsers.',
        sampleOutput: [
          'https:// → Safari (com.apple.Safari)',
          'Candidates (1)',
          '  - Safari (com.apple.Safari)',
        ],
      },
      {
        command: 'appcycle large-files --kind ai-model --duplicates --markdown',
        category: 'clean',
        description: 'Find duplicate AI models. Filters apply before the result limit.',
        sampleOutput: [
          '# AppCycle Large Files Radar Report',
          '- Matching files: 6',
          '- Total physical size: 18.40 GB',
        ],
      },
      {
        command: 'appcycle snapshots --prune-keep 3 --markdown',
        category: 'clean',
        description: 'Preview the effect of keeping the latest three local snapshots. No snapshots are removed.',
        sampleOutput: [
          '# APFS Local Snapshots Audit Report',
          '- Root Volume Available: 58.40 GB',
          '- Total Snapshots: 5',
          '## Retention Policy Plan',
        ],
      },
      {
        command: 'appcycle trend',
        category: 'inspect',
        description: 'Compare against the latest baseline. Use appcycle trend --record to save the first one.',
        sampleOutput: [
          'Storage Trend (baseline 2026-12-23 09:00 UTC · 7d)',
          '  Free Space: -4.20 GB | Managed Apps: +2.85 GB | Cleanable: +1.10 GB',
        ],
      },
      {
        command: 'appcycle audit --fail-on high',
        category: 'inspect',
        description: 'Audit app signatures and notarization. High-risk findings return a nonzero exit code.',
        sampleOutput: [
          'Security Audit complete: 98 apps audited (82 notarized · 14 unsigned/ad-hoc · 2 unnotarized · 7 system ext · 0 duplicate groups)',
          '1 at or above High Risk',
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
        appcycle: '23 built-in subcommands with filters and report exports',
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
