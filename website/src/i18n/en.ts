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
        caption: 'Disk × live physical memory insight with CFBundleIdentifier-verified Homebrew Cask adoption.',
      },
      {
        id: 'runtime',
        label: 'Runtime Monitor',
        image: 'screenshots/runtime.jpg',
        alt: 'AppCycle Runtime Monitor: unified memory pressure, XPC app families, and zero-lsof port radar',
        caption: 'Direct libSystem physical memory metrics, XPC family grouping, and zero-lsof port control.',
      },
      {
        id: 'discover',
        label: 'Discover & Brew',
        image: 'screenshots/discover.jpg',
        alt: 'AppCycle Discover: 4-source app catalog and deep Homebrew console',
        caption: 'Cask, CLI, GitHub Releases, and custom sources alongside a full Homebrew leaves & services console.',
      },
      {
        id: 'updates',
        label: '6-Source Updates',
        image: 'screenshots/updates.jpg',
        alt: 'AppCycle Updates: 6-source concurrent update detection and APFS CoW snapshots',
        caption: 'Concurrent checks across 6 sources with zero-overhead APFS CoW pre-update rollback snapshots.',
      },
      {
        id: 'cleanup',
        label: 'Deep Clean',
        image: 'screenshots/cleanup.jpg',
        alt: 'AppCycle Deep Clean: dev caches, Large Files Radar, APFS snapshots, and Space Lens',
        caption: '26+ dev caches, Project Purge, Space Lens, Large Files Radar, and APFS local snapshot thinning.',
      },
      {
        id: 'startup',
        label: 'Startup & BTM',
        image: 'screenshots/startup.jpg',
        alt: 'AppCycle Startup: launchd, BTM background items, and extension governance',
        caption: 'Unified launchd, BTM, and browser/system extension control with 5-minute ephemeral auth.',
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
        title: 'Unified memory & XPC family aggregation',
        description:
          'Reads rusage_info_v4 and vm_pressure_level directly, surfaces orphan daemons, and supports graceful quit, restart-to-reclaim, and SIGSTOP freeze with an auto-thaw safety net. Zero polling while hidden.',
        image: 'screenshots/runtime.jpg',
        alt: 'AppCycle Runtime Monitor showing unified memory pressure, XPC families, and orphan tracing',
        meta: 'rusage_info_v4 · 32-hop ancestry · 0-poll idle',
      },
      {
        id: 'palette',
        title: '⌘K command palette & instant :3000 port release',
        description:
          'Hit ⌘K anywhere to jump to apps and workspaces—or type :3000 to inspect the listening process and project cwd via PROC_PIDFDSOCKETINFO without lsof and free it in one keypress.',
        image: 'screenshots/command-palette.jpg',
        alt: 'Global Cmd+K command palette with instant navigation and port release',
        meta: '⌘K · PROC_PIDFDSOCKETINFO · Native IME',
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
        label: 'Adopt',
        title: 'Adopt manual installs into Homebrew losslessly',
        description:
          'Double-verifies CFBundleIdentifier and /Applications paths to hand single or batch manually installed apps over to Homebrew Cask.',
        image: 'screenshots/apps.jpg',
        alt: 'All Apps lossless Homebrew Cask adoption',
        bullets: [
          'Compare app binary vs. associated data footprint in one view',
          'Collapse vendor suites without double-counting and detect browser web apps',
          'Inspect Apple notarization, Team ID, Hardened Runtime, and Entitlements on demand',
        ],
      },
      {
        id: 'updates',
        label: 'Updates',
        title: '6-source updates with automatic APFS snapshots',
        description:
          'Scans Homebrew, Sparkle, Electron, Mac App Store (zero-login), Cask API, and dev toolchains in parallel, snapshotting apps before direct upgrades.',
        image: 'screenshots/updates.jpg',
        alt: '6-source concurrent updates and APFS rollback',
        bullets: [
          'Same-volume /bin/cp -cR Copy-on-Write snapshots with near-zero extra disk cost',
          'Re-verifies developer signing identity or CDHash prior to any rollback',
          'Per-version skip, permanent ignore rules, and native macOS notifications',
        ],
      },
      {
        id: 'cleanup',
        label: 'Space Lens',
        title: 'Dev caches, Large Files, APFS snapshots & GPUI Treemap',
        description:
          'Covers 26+ language caches, Project Purge for stale builds, Large & Old Files Radar, APFS local Time Machine snapshot thinning, and Space Lens.',
        image: 'screenshots/cleanup.jpg',
        alt: 'Deep Clean, Large Files Radar, APFS snapshots, and Space Lens',
        bullets: [
          'Large Files Radar reports physical blocks (st_blocks * 512) and skips Photos Library and macOS package bundles',
          'Safely thins hidden APFS local Time Machine snapshots via tmutil without touching external backup drives',
          'Ollama, Xcode, and Docker buckets stay unchecked by default; hard-protects .ssh and Keychains',
        ],
      },
      {
        id: 'history',
        label: 'Audit & Trends',
        title: 'Noise-filtered activity log + storage growth trend tracker',
        description:
          'Records real upgrades, cleanups, uninstalls, and force-quits while capturing compact periodic storage baselines to pinpoint ballooning apps.',
        image: 'screenshots/history.jpg',
        alt: 'Activity Log and Storage Growth Trend Tracker',
        bullets: [
          'Retains up to 30 local 0o600 storage baselines and diffs per-app binary vs. data growth over time',
          'Click any growing app to jump straight to its detail view for cache cleanup or residual inspection',
          '100% local persistence under ~/Library/Application Support/com.appcycle.desktop/',
        ],
      },
      {
        id: 'settings',
        label: 'Audit & Migrate',
        title: 'Full-machine security audit, default handlers & Mac migration',
        description:
          'Audits codesign, Apple notarization, privacy entitlements, and duplicate installs concurrently; switches default handlers and exports Brewfiles.',
        image: 'screenshots/settings.jpg',
        alt: 'Settings, Security & Privacy Audit, default handlers, and Brewfile migration',
        bullets: [
          'Security & Privacy Audit Console surfaces unsigned, unnotarized, non-sandboxed, and duplicate .app copies with clickable permission filters',
          'Generates clean Brewfiles with Tap, brew leaves, Cask, and App Store annotations for diff-aware Mac setup',
          'Includes Offline Mode to disable all automatic background update checks',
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
      { name: 'APFS CoW & Snapshots', tag: 'Rollback / Thin' },
      { name: 'Codesign & TCC Audit', tag: 'Security audit' },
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
        description: 'verify_guards.sh enforces <= 800 lines per Rust file, version parity, clippy -D warnings, and 254 unit tests.',
        metric: '254 Tests',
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
    subheading: 'Zero GUI popups, BrokenPipe safe, escape-sequence sanitized, with --json output across all 16 subcommands.',
    symlinkLabel: 'Symlink into PATH (also one-click copyable in Settings)',
    copyLabel: 'Copy',
    copiedLabel: 'Copied',
    categories: [
      { id: 'all', label: 'All (16)' },
      { id: 'runtime', label: 'Memory & Ports' },
      { id: 'inspect', label: 'Inspect & Audit' },
      { id: 'clean', label: 'Clean & Snapshots' },
      { id: 'migrate', label: 'Adopt & Migrate' },
    ],
    commands: [
      {
        command: 'appcycle ps --orphans --limit 10 --json',
        category: 'runtime',
        description: 'Inspect unified memory pressure, XPC-merged app families, and orphan background daemons',
        sampleOutput: [
          'MEMORY PRESSURE: Normal   USED: 12.41 GB / 16.00 GB   SWAP: 3.70 GB',
          'FAMILY              PROCS   PHYS MEM    CPU     STATE',
          'ChatGPT                28    3.63 GB   12.4%    Running',
          'Safari                 19    720.3 MB   1.1%    Running (XPC merged)',
          'Orphan LaunchAgents: 4 detected',
        ],
      },
      {
        command: 'appcycle ports 3000 --kill',
        category: 'runtime',
        description: 'List listening sockets & project cwd without lsof, or safely release a port',
        sampleOutput: [
          'PROTO  PORT   PID    PROCESS   CWD',
          'TCP    3000   48219  node      /Users/dev/workspace/web-app',
          '-> Verified graceful stop sent to PID 48219 (port 3000 released)',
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
        command: 'appcycle updates --toolchain --json',
        category: 'inspect',
        description: 'Check all 6 app update sources plus rustup / npm / pnpm / cargo toolchains',
        sampleOutput: [
          'Checked 6 sources (Homebrew, Sparkle, Electron, App Store, Cask API, Toolchain).',
          '3 app updates and 1 toolchain update available.',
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
        command: 'appcycle purge --days 14 --apply --yes',
        category: 'clean',
        description: 'Reclaim stale target / node_modules / .venv / Pods directories older than N days',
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
        command: 'appcycle brew inventory --json',
        category: 'inspect',
        description: 'Inspect Homebrew leaves, dependencies, services, and taps—or run autoremove / cleanup',
        sampleOutput: [
          '{ "leaves": 24, "dependencies": 61, "casks": 38, "services": 4, "taps": 3 }',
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
        command: 'appcycle large-files --min-mb 100 --limit 10 --json',
        category: 'clean',
        description: 'Scan personal folders for oversized files using physical block sizes while skipping Photos Library bundles',
        sampleOutput: [
          'Large Files (>= 100 MB): 10 files found, 1.84 GB allocated total',
          '  - 399.0 MB  [Archive]  ~/Downloads/archive.zip  (2 years ago)',
        ],
      },
      {
        command: 'appcycle snapshots --json',
        category: 'clean',
        description: 'List local APFS Time Machine snapshots on / and root volume available space',
        sampleOutput: [
          'APFS Local Snapshots (2 found · 58.4 GB available on /)',
          '  - 2026-12-30 14:15:22  [Time Machine]  com.apple.TimeMachine.2026-12-30-141522.local',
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
        appcycle: '16 built-in --json CLI subcommands in the same binary',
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
        desc: 'Run repository guards, cargo-deny, Clippy, and 254 unit tests before signing and installing to /Applications/AppCycle.app.',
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
