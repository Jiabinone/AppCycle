# 04: Security & Privacy Audit Core Engine

**What to build:** End-to-end core duplicate-app detector and full-machine Security & Privacy Audit engine that aggregates codesign, notarization, sandbox, system-extension, and sensitive entitlement signals across installed apps into an actionable audit report.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] Pure `detect_duplicate_apps(apps)` finds all bundle IDs installed at 2+ distinct `.app` paths, reporting each copy's app ID, name, path, version, source, and total bytes, sorted cleanly.
- [x] Pure `build_security_audit_report(apps, profiles)` aggregates per-app audit findings, flags unsigned/ad-hoc, not-notarized, system-extension, and non-sandboxed third-party apps, computes capability-to-app groupings (Camera, Microphone, Screen Recording, Accessibility, etc.), and produces transparent summary counts.
- [x] Bounded parallel runner `run_security_audit(apps)` inspects non-system (or configurable) apps using `inspect_app_security_profile` across a bounded worker pool without spawning unbounded threads.
- [x] Filters cleanly by risk category (`All`, `Risky`, `NotNotarized`, `SystemExt`, `NonSandboxed`, `SensitivePerms`, `Duplicates`).
- [x] Full bilingual labels with zero `.unwrap()`, `.expect()`, `panic!()`, or `xattr` in production code.
- [x] Comprehensive TDD unit tests covering duplicate detection, risk classification, capability grouping, empty/edge cases, and filter predicates.
