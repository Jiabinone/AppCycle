# AppCycle Evolution Pack v1 Specification

## Problem Statement

macOS power users and developers using AppCycle still run into four recurring daily governance gaps:

1. **Hidden large and forgotten files eat SSD space**: Directory-by-directory Space Lens exploration is slow when users simply want to surface the biggest forgotten screen recordings, disk images, archives, VM images, or database dumps scattered across `~/Downloads`, `~/Desktop`, `~/Documents`, and `~/Movies`.
2. **"System Data" balloons due to invisible APFS local Time Machine snapshots**: macOS hides local APFS snapshots (`com.apple.TimeMachine.*`) from Finder, causing sudden unexplained storage loss that normal cache cleaners cannot see or safely thin.
3. **No visibility into *why* disk usage grew over time**: Users notice they lost 10–30 GB over the past week, but have no timeline diff showing which specific app's data or binary ballooned or which apps were added or removed.
4. **No bird's-eye security, privacy, and duplicate-app audit**: AppCycle can inspect one app's codesign/entitlements/notarization in detail, but users lack a full-machine audit to see all unsigned/ad-hoc/non-notarized apps, group apps by sensitive entitlements (Camera, Microphone, Screen Recording, Accessibility, System Extensions, Non-Sandboxed), or detect duplicate copies of the same app installed across multiple folders.

## Solution

Deliver four cohesive, native macOS capabilities that integrate into AppCycle's existing architecture (GPUI desktop UI, bilingual Zh-Hans/En i18n, Command Palette `⌘K`, and headless `appcycle` CLI) with zero new third-party dependencies and strict adherence to AppCycle's safety invariants:

1. **Large & Old Files Radar (大文件雷达)**: A dedicated Cleanup sub-tab and CLI command that scans user content roots for large files above configurable thresholds (50 MB / 100 MB / 500 MB / 1 GB), classifies them by media/archive/disk-image/code/other type, shows real allocated physical bytes (`st_blocks * 512`) and age, and supports Reveal in Finder plus confirmed safe removal (respecting Trash vs permanent mode and sensitive-path protection).
2. **APFS Local Snapshots Manager (APFS 快照)**: A dedicated Cleanup sub-tab and CLI command that inspects macOS local Time Machine snapshots via `/usr/bin/tmutil`, displays snapshot timestamps and ages alongside root volume space health, and supports strictly validated safe thinning (`tmutil thinlocalsnapshots`) or per-snapshot deletion with explicit confirmation.
3. **Storage Growth Tracker (空间趋势)**: A lightweight persisted storage timeline and History sub-tab plus CLI command that automatically records compact disk/app baselines after local scans (throttled and bounded) and computes exact per-app binary/data deltas, newly installed apps, removed apps, and cleanup delta between any chosen baseline and current state.
4. **Security & Privacy Audit Console (安全审计)**: A dedicated Settings sub-tab and CLI command that detects duplicate app installations instantaneously and runs bounded parallel codesign/entitlements/notarization audits across installed apps, grouping findings by risk (unsigned/ad-hoc, not notarized, system extensions, non-sandboxed, sensitive privacy capabilities) with one-click jump to the app's detail/TCC panel.

## User Stories

1. As a macOS user running low on SSD space, I want to scan my personal folders for files above a chosen size threshold (50 MB / 100 MB / 500 MB / 1 GB), so that I can immediately spot forgotten giant files without drilling down folder by folder.
2. As a macOS user, I want large files to report real physical allocated disk size rather than inflated sparse logical size, so that VM images and sparse files do not mislead my cleanup decisions.
3. As a macOS user, I want large files categorized (Video, Archive, Disk Image, Audio, Document, Other) and sortable by size or age, so that I can quickly filter stale recordings or archives.
4. As a macOS user, I want Large Files Radar to skip `~/Library`, `.Trash`, `.git`, `node_modules`, `target`, symlinks, and protected/sensitive paths, so that I never accidentally break applications or source checkouts.
5. As a macOS user, I want to multi-select large files, reveal any file in Finder, and move selected files to Trash (or permanently delete only when Trash mode is disabled) behind a confirmation modal, so that cleanup is fast and safe.
6. As a developer using CLI workflows, I want to run `appcycle large-files [--min-mb N] [--limit N] [--json]`, so that I can inspect large files from scripts or terminal sessions.
7. As a macOS user whose "System Data" grew unexpectedly, I want to list all local APFS Time Machine snapshots on `/`, so that I can see whether hidden local snapshots are holding purgeable space.
8. As a macOS user, I want to trigger safe APFS snapshot thinning (e.g., 10 GB) or delete a specific snapshot by validated date token with a clear confirmation dialog, so that I can reclaim purgeable disk space safely without running raw terminal commands.
9. As a security-conscious user, I want snapshot date validation to reject any malformed or shell-metacharacter input before invoking `tmutil`, so that command injection is impossible.
10. As a CLI user, I want to run `appcycle snapshots [--json]`, so that I can audit local APFS snapshots programmatically.
11. As a macOS user wondering where my free disk space went over the past days or weeks, I want AppCycle to automatically record compact periodic storage baselines after local scans, so that I always have historical reference points.
12. As a macOS user, I want to pick any recorded baseline snapshot and see an exact storage diff against the current state (total disk delta, managed apps delta, cleanup delta, top growing apps split by binary vs data growth, newly added apps, and removed apps), so that I can pinpoint the exact culprit.
13. As a macOS user, I want to click any growing app in the Storage Trend list to jump directly to its detail page to clear its cache or residuals, so that diagnosis flows directly into action.
14. As a macOS user, I want to manually record a baseline snapshot or clear stored trend history at any time, so that I control my local timeline data.
15. As a CLI user, I want to run `appcycle trend [--record] [--json]`, so that I can check storage growth or capture a baseline from the terminal.
16. As a macOS power user, I want an instant Duplicate Apps check that detects when the same bundle ID is installed at multiple `.app` paths (e.g., `/Applications` and `~/Applications`), showing each copy's path, version, and disk size, so that I can eliminate conflicting installs.
17. As a security-conscious user, I want to run an on-demand full-machine Security & Privacy Audit across installed apps, so that I can see all unsigned/ad-hoc apps, non-notarized apps, system-extension carriers, non-sandboxed apps, and apps declaring sensitive privacy entitlements (Camera, Microphone, Screen Recording, Accessibility, etc.).
18. As a macOS user, I want to filter audit results by risk category or capability and jump straight to any flagged app's detail view to inspect or reset its TCC permissions, so that I can audit and tighten privacy in one workflow.
19. As a CLI user, I want to run `appcycle audit [--duplicates-only] [--json]`, so that I can run duplicate and security checks headlessly.
20. As a bilingual user (Simplified Chinese / English), I want all four new features across GUI, confirmation modals, Command Palette (`⌘K`), and CLI `--help`/output to follow AppCycle's active locale seamlessly with zero untranslated strings.

## Implementation Decisions

- **Core/UI Separation**: All four domain engines live as independent modules inside `appcycle-core`, completely decoupled from GPUI, using only existing workspace dependencies (`std`, `serde`, `serde_json`, `walkdir`, `plist`, existing `fs_utils`, `trash`, `space_lens`, `security_profile`, `i18n`).
- **Safety & Repository Guards**:
  - Zero `.unwrap()`, `.expect()`, `panic!()`, or `xattr` in production Rust code.
  - Every Rust source file stays strictly `<= 800` lines; new UI views, i18n copy, and CLI subcommands live in dedicated modular files.
  - All persisted JSON files use `write_file_atomic_nofollow` with `0o600` permissions.
  - All file deletions enforce path confinement to allowed user roots, refuse symlinks, and honor `is_space_protected_path` + `settings.use_trash`.
  - All `tmutil` invocations use absolute `/usr/bin/tmutil` with strict allowlist validation of `YYYY-MM-DD-HHMMSS` date tokens and numeric byte budgets (never shell interpolation).
- **UI Placement & Discoverability**:
  - Cleanup page sub-tabs expand to: `System` | `Project Purge` | `Space Lens` | `Large Files` | `APFS Snapshots`.
  - History page adds sub-tabs: `Activity` | `Storage Trend`.
  - Settings page sub-tabs expand to: `General` | `Default Apps` | `Security Audit`.
  - Command Palette (`⌘K`) adds bilingual global jump commands for all four features.
  - Existing `PendingRoadmapConfirm` modal handles confirmations for Large Files deletion and APFS Snapshot thinning/deletion.
- **On-Demand Performance Discipline**:
  - Large Files scan, APFS Snapshot listing, and full Security Audit run on-demand in background threads (never blocking startup or running idle timers).
  - Storage Trend baseline auto-recording runs asynchronously after full local scan completion with a minimum interval throttle (e.g., 6 hours, or immediate if no baseline exists) and keeps at most 30 snapshots.
- **Testing Seams**:
  1. **Large Files seam**: Public scan function accepting custom root directories, size threshold, and limit + public deletion function accepting target paths and allowed roots. Catches traversal pruning, sparse/allocated sizing, category classification, sorting, symlink/protected-path refusal, and root confinement; misses live Finder reveal UI.
  2. **APFS Snapshots seam**: Pure output parsers for `tmutil listlocalsnapshots` / `listlocalsnapshotdates` + strict snapshot-date validator + age calculator. Catches parsing edge cases, malformed lines, injection payloads, and sorting; misses real macOS APFS kernel deletion (covered by safe read-only CLI smoke test).
  3. **Storage Trend seam**: Pure snapshot builder, pure diff engine (`diff_storage_snapshots`), and file-backed store functions accepting an explicit storage path. Catches baseline recording, throttle/retention cap, binary/data delta math, added/removed app detection, and corrupt-file resilience; misses GPUI state wiring.
  4. **Security Audit seam**: Pure duplicate-app detector (`detect_duplicate_apps`) and pure report aggregator (`aggregate_security_audit`) over `AppEntry` + `AppSecurityProfile` slices, plus bounded parallel runner. Catches duplicate grouping, risk bucketing, capability counting, and sorting; misses live `codesign`/`spctl` execution on external bundles (covered by CLI smoke test).
  5. **CLI & Command Palette seam**: Existing unit tests for `validate_flags`, `help_text` bilingual parity, `match_global_commands` bilingual coverage, plus live compiled-binary CLI `--json` smoke execution.

## Testing Decisions

- **Good test criteria**: Tests assert external behavior at the five public seams above using deterministic temporary directories and realistic fixture inputs — never asserting private internals or tautological recomputations.
- **TDD discipline**: Each core module is developed Red → Green in vertical slices before UI wiring.
- **Verification gates**:
  - `./scripts/verify_guards.sh` (line limit `<= 800`, version consistency, zero forbidden patterns)
  - `./scripts/check_dependencies.sh` (`cargo deny --locked`)
  - `./scripts/check.sh` (`cargo fmt`, `cargo clippy -D warnings`, `cargo test --locked --workspace`)
  - Compiled CLI smoke tests for all four new subcommands (`--json` & human output)
  - Independent heterogeneous read-only code review + calibrated `decision-gate` QA verdict.

## Out of Scope

- Modifying `Cargo.toml` / `Cargo.lock` dependencies or bumping release version numbers.
- Running `./scripts/release.sh`, `git push`, or publishing GitHub Releases.
- Website (`website/`) marketing redesign or taking new marketing screenshots (unless explicitly requested later).
- Automatic background deletion of user files or snapshots without explicit user confirmation.

## Further Notes

- Existing uncommitted workspace modifications in `.github/workflows/pages.yml` and `crates/appcycle-core/src/orphans.rs` must remain intact and untouched throughout implementation.
