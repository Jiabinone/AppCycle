use super::*;
use appcycle_core::residuals::reset::{ResetBackupManifestItem, ResetCategory};

fn mk_backup(count: usize, total_bytes: u64) -> ResetBackupSnapshot {
    let items = (0..count)
        .map(|i| ResetBackupManifestItem {
            category: ResetCategory::Preferences,
            original_path: format!("~/Library/Preferences/com.demo.{i}.plist"),
            backup_rel_path: format!("items/{i:03}_plist"),
            bytes: 512,
        })
        .collect();
    ResetBackupSnapshot {
        id: "com.demo.app-20261231-210000".into(),
        backup_dir: "/tmp/rb/com.demo.app-20261231-210000".into(),
        app_name: "Demo".into(),
        bundle_id: "com.demo.app".into(),
        created_at: "2026-12-31 21:00".into(),
        created_ts: 1_700_000_000,
        total_bytes,
        skipped_large_count: 1,
        categories: vec![ResetCategory::Preferences],
        items,
    }
}

#[test]
fn bilingual_labels_outcomes_and_state_work_cleanly() {
    assert_eq!(
        mode_switcher_labels(Locale::ZhHans, 3, 2),
        ("应用版本快照 (3)".into(), "重置配置备份 (2)".into())
    );
    assert_eq!(
        mode_switcher_labels(Locale::En, 3, 2),
        (
            "App Version Snapshots (3)".into(),
            "Reset Config Backups (2)".into()
        )
    );
    let (s1, s3) = (mk_backup(1, 1024), mk_backup(3, 2048));
    assert!(
        backup_meta_line(Locale::En, &s1).contains("1 item")
            && backup_meta_line(Locale::ZhHans, &s1).contains("1 项")
            && backup_meta_line(Locale::En, &s3).contains("3 items")
    );
    assert_eq!(
        (
            confirm_copy(Locale::ZhHans, &s3, false).2,
            confirm_copy(Locale::En, &s3, false).2,
            confirm_copy(Locale::ZhHans, &s1, true).2,
            confirm_copy(Locale::En, &s1, true).2
        ),
        ("确认还原", "Confirm Restore", "确认删除", "Confirm Delete")
    );
    assert!(confirm_copy(Locale::En, &s3, false).1.contains("3 items"));
    let rep = |ok, fail| ResetRestoreReport {
        restored_count: ok,
        restored_bytes: 1024 * ok as u64,
        failed_count: fail,
        last_error: None,
        quit_attempted: true,
    };
    assert!(
        restore_outcome_copy(Locale::En, &s3, &rep(2, 0))
            .2
            .contains("2 config items")
    );
    assert!(
        restore_outcome_copy(Locale::ZhHans, &s3, &rep(1, 1))
            .1
            .contains("另有 1 项")
    );
    let (dt, _, dto) = delete_outcome_copy(Locale::En, &s3, 4096);
    assert!(dt.contains("Demo") && dto.contains("4 KB"));
    let mut st = ResetBackupVaultUiState::default();
    assert!(st.should_preload());
    st.request_restore(s1.clone());
    assert!(st.pending_restore.is_some() && st.pending_delete.is_none());
    st.request_delete(s1.clone());
    assert!(st.pending_delete.is_some() && st.pending_restore.is_none());
    st.set_mode(VaultViewMode::ResetBackups);
    assert!(
        st.active_mode == VaultViewMode::ResetBackups
            && st.pending_delete.is_none()
            && st.pending_restore.is_none()
    );
    st.loading = true;
    assert!(!st.should_preload());
    st.loading = false;
    st.busy = true;
    assert!(!st.should_preload());
    st.finish_load(vec![s1]);
    assert!(st.loaded_once && !st.loading && !st.busy && st.backups.len() == 1);
    assert!(!st.should_preload());
}
