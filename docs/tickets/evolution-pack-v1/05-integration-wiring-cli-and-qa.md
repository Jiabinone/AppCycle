# 05: GPUI Views, Navigation, Command Palette, CLI & Automated QA

**What to build:** Integrate all four evolution engines end-to-end into AppCycle's GPUI desktop interface (Cleanup sub-tabs for Large Files & APFS Snapshots, History sub-tab for Storage Trend, Settings sub-tab for Security Audit), native confirmation modals, bilingual Command Palette commands, headless CLI subcommands (`large-files`, `snapshots`, `trend`, `audit`), auto-baseline scan hook, and complete automated verification + heterogeneous review + `decision-gate` QA verdict.

**Blocked by:** 01, 02, 03, 04

**Status:** done

- [x] Four dedicated GPUI view modules + bilingual i18n modules rendered cleanly in both Dark and Light themes, matching AppCycle's native macOS design language.
- [x] Cleanup sub-tabs include Large Files Radar and APFS Snapshots; History includes Activity | Storage Trend; Settings includes General | Default Apps | Security Audit.
- [x] Confirmation modals guard Large Files batch deletion and APFS Snapshot thinning/deletion; History records actions and updates reclaimed bytes.
- [x] Command Palette (`⌘K`) includes bilingual jump commands for all 4 features with passing bilingual unit tests.
- [x] CLI supports `appcycle large-files`, `appcycle snapshots`, `appcycle trend`, `appcycle audit` with `--json`, strict flag validation, and bilingual `--help` tests.
- [x] Full local scan triggers throttled async Storage Trend baseline recording.
- [x] `./scripts/verify_guards.sh`, `./scripts/check_dependencies.sh`, `./scripts/check.sh`, compiled CLI smoke tests, independent heterogeneous code review, and `decision-gate` QA gate all PASS.
