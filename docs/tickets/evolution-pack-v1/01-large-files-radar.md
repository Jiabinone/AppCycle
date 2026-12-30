# 01: Large & Old Files Radar Core Engine

**What to build:** End-to-end core scanning, categorization, filtering, and safe deletion engine for Large & Old Files Radar so users can locate oversized forgotten files in personal folders and safely move them to Trash (or permanently delete when configured) without risking symlinks, system files, or sensitive user directories.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] Scans default or caller-supplied user roots recursively with bounded depth/entry caps while skipping `.Trash`, `Library`, `.git`, `node_modules`, `target`, hidden build folders, and symlinks.
- [x] Reports physical allocated bytes (matching macOS Finder/APFS sparse semantics), last-modified age days/label, and file category (`Video`, `Archive`, `DiskImage`, `Audio`, `Document`, `Other`).
- [x] Supports configurable minimum size in MB and result limit, sorted descending by allocated size.
- [x] Safe batch removal validates root confinement, refuses symlinks and protected/sensitive paths, respects `use_trash`, and returns structured `(removed_count, reclaimed_bytes, errors)`.
- [x] Full bilingual (Zh-Hans / En) category and error labels with zero `.unwrap()`, `.expect()`, `panic!()`, or `xattr` in production code.
- [x] Comprehensive TDD unit tests covering scanning, pruning, categorization, sorting, confinement refusal, symlink refusal, and real temp-dir removal.
