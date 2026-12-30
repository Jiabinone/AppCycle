# 03: Storage Growth Tracker Core Engine

**What to build:** End-to-end core storage timeline persistence and snapshot diffing engine so AppCycle can automatically capture compact periodic disk/app baselines and explain exactly which apps grew, shrank, appeared, or disappeared between any baseline and current system state.

**Blocked by:** None (can start immediately)

**Status:** done

- [x] Compact `StorageBaseline` captures timestamp (epoch secs + display label), root volume free/total bytes, total deduped app bytes, total cleanup bytes, and per-app `(bundle_id, name, binary_bytes, data_bytes)` entries.
- [x] Pure diff engine `diff_storage_snapshots(baseline, current)` computes overall volume/app/cleanup deltas, per-app binary/data/total growth deltas (sorted by growth desc), newly installed apps, and removed apps.
- [x] File-backed persistence uses `write_file_atomic_nofollow` (`0o600`), supports custom path injection for tests, enforces a maximum retention cap (30 snapshots), and supports throttle-aware auto-recording (`record_baseline_if_due`) plus manual force-recording and clear.
- [x] Gracefully recovers from missing or corrupted JSON files without panicking.
- [x] Full bilingual helper formatting with zero `.unwrap()`, `.expect()`, `panic!()`, or `xattr` in production code.
- [x] Comprehensive TDD unit tests covering snapshot creation, diff math (growth, shrink, added, removed, unchanged), retention cap, throttle window, and corrupt-file handling.
