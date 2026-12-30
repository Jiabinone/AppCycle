# 02: APFS Local Snapshots Core Engine

**What to build:** End-to-end core parser, validator, and `/usr/bin/tmutil` orchestration engine for macOS APFS local Time Machine snapshots so users can inspect hidden local snapshots consuming "System Data" and safely thin or delete them without shell injection risk.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] Pure parser extracts structured `ApfsSnapshot` entries (full snapshot ID, validated date token `YYYY-MM-DD-HHMMSS`, formatted display timestamp, volume label, and age summary) from `tmutil listlocalsnapshots` output, ignoring headers/noise and sorting newest-first.
- [x] Strict validator `is_valid_snapshot_date` accepts only exact `YYYY-MM-DD-HHMMSS` ASCII date tokens and rejects path traversal, flags, spaces, or shell metacharacters.
- [x] Safe read-only inspection calls `/usr/bin/tmutil listlocalsnapshots /` cleanly and gracefully handles unavailable/empty outputs.
- [x] Safe thin (`tmutil thinlocalsnapshots / <bytes> 4`) and delete (`tmutil deletelocalsnapshots <date>`) validate inputs strictly, enforce bounded thin budget (e.g. 1 GB – 100 GB), and return clear localized errors when macOS denies privileges.
- [x] Full bilingual labels with zero `.unwrap()`, `.expect()`, `panic!()`, or `xattr` in production code.
- [x] Comprehensive TDD unit tests covering parsing, deduplication, sorting, date validation (valid + injection payloads), and thin-budget validation.
