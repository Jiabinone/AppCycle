//! 快照元数据与原应用、备份目录及实际应用包的归属校验。

use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use super::{
    MAX_META_JSON_BYTES, RollbackSnapshot, canonical_snapshot_paths_in_root,
    read_bundle_id_from_app, read_text_nofollow_bounded, rollbacks_root_dir, sanitize_segment,
};

fn invalid_record() -> String {
    crate::i18n::pick(
        "快照记录与应用包不一致，请刷新后重试",
        "Snapshot record does not match its app. Refresh and try again.",
    )
    .into()
}

pub(super) fn real_directory(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir())
}

fn directory_identity(path: &Path) -> Result<(u64, u64), String> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| invalid_record())?;
    if !meta.is_dir() {
        return Err(invalid_record());
    }
    Ok((meta.dev(), meta.ino()))
}

/// 必须从枚举到的目录读取记录，再校验记录声明的路径，不能由记录决定要操作哪个目录。
pub(super) fn load_record(
    root: &Path,
    dir: &Path,
) -> Result<(RollbackSnapshot, PathBuf, PathBuf), String> {
    let bundle = dir.parent().ok_or_else(invalid_record)?;
    if !root.is_absolute()
        || bundle.parent() != Some(root)
        || dir.components().any(|part| part == Component::ParentDir)
        || !real_directory(root)
        || !real_directory(bundle)
    {
        return Err(invalid_record());
    }
    let identity = directory_identity(dir)?;
    let raw = read_text_nofollow_bounded(&dir.join("meta.json"), MAX_META_JSON_BYTES)
        .ok_or_else(invalid_record)?;
    let snap: RollbackSnapshot = serde_json::from_str(&raw).map_err(|_| invalid_record())?;
    let slot = dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(invalid_record)?;
    let key = sanitize_segment(&snap.bundle_id);
    let declared_bundle = root.join(&key);
    let declared_dir = declared_bundle.join(slot);
    let app = Path::new(&snap.snapshot_app_path);
    let original = Path::new(&snap.original_path);
    if snap.bundle_id.trim().is_empty()
        || snap.id != format!("{key}/{slot}")
        || app.parent() != Some(declared_dir.as_path())
        || !real_directory(&declared_bundle)
        || app.extension().and_then(|ext| ext.to_str()) != Some("app")
        || !original.is_absolute()
        || original
            .components()
            .any(|part| part == Component::ParentDir)
        || app.file_name() != original.file_name()
    {
        return Err(invalid_record());
    }

    let (canon_dir, canon_app) = canonical_snapshot_paths_in_root(root, app)?;
    // 大小写不敏感的卷可能用不同拼写访问同一目录，以实际目录核对记录的归属。
    if directory_identity(&canon_dir)? != identity
        || !real_directory(&canon_app.join("Contents"))
        || read_bundle_id_from_app(&canon_app)
            .is_none_or(|bid| !bid.eq_ignore_ascii_case(snap.bundle_id.trim()))
    {
        return Err(invalid_record());
    }
    Ok((snap, canon_dir, canon_app))
}

fn checked_paths_at(root: &Path, snap: &RollbackSnapshot) -> Result<(PathBuf, PathBuf), String> {
    let dir = Path::new(&snap.snapshot_app_path)
        .parent()
        .ok_or_else(invalid_record)?;
    let (current, canon_dir, canon_app) = load_record(root, dir)?;
    if &current != snap {
        return Err(invalid_record());
    }
    Ok((canon_dir, canon_app))
}

/// 列表加载与用户操作之间，快照可能被轮换或替换。操作前重新比对完整磁盘记录。
pub(super) fn checked_paths(snap: &RollbackSnapshot) -> Result<(PathBuf, PathBuf), String> {
    let root = rollbacks_root_dir().ok_or_else(invalid_record)?;
    checked_paths_at(&root, snap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn fixture(root: &Path, slot: &str) -> RollbackSnapshot {
        let id = format!("org.demo/{slot}");
        let app = root.join(&id).join("Demo.app");
        let contents = app.join("Contents");
        fs::create_dir_all(&contents).expect("snapshot");
        fs::write(
            contents.join("Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>org.demo</string>
</dict></plist>"#,
        )
        .expect("plist");
        let snap = RollbackSnapshot {
            id,
            app_name: "Demo".into(),
            bundle_id: "org.demo".into(),
            version: "1".into(),
            original_path: "/Applications/Demo.app".into(),
            snapshot_app_path: app.to_string_lossy().into_owned(),
            created_ts: 1,
            created_label: "Today".into(),
            size_bytes: 100,
            cdhash: None,
        };
        write_record(&root.join(&snap.id), &snap);
        snap
    }

    fn write_record(dir: &Path, snap: &RollbackSnapshot) {
        let data = serde_json::to_vec(snap).expect("encode");
        fs::write(dir.join("meta.json"), data).expect("metadata");
    }

    #[test]
    fn metadata_cannot_redirect_a_record_to_a_sibling_or_another_bundle() {
        let root = crate::update_verify::create_secure_temp_dir("rollback-record").expect("dir");
        let first = fixture(&root, "first");
        let other = fixture(&root, "second");
        let dir = root.join(&first.id);
        assert_eq!(load_record(&root, &dir).expect("load").0, first);
        assert!(checked_paths_at(&root, &first).is_ok());
        let alias = root.join("ORG.DEMO/first");
        if alias.exists() {
            assert_eq!(load_record(&root, &alias).expect("same directory").0, first);
        }

        let mut invalid = first.clone();
        invalid
            .snapshot_app_path
            .clone_from(&other.snapshot_app_path);
        write_record(&dir, &invalid);
        assert!(load_record(&root, &dir).is_err());
        assert!(checked_paths_at(&root, &invalid).is_err());
        write_record(&dir, &other);
        assert!(load_record(&root, &dir).is_err());
        let mut invalid = first.clone();
        invalid.bundle_id = "org.other".into();
        write_record(&dir, &invalid);
        assert!(load_record(&root, &dir).is_err());
        let mut invalid = first.clone();
        invalid.id = "org.demo/../first".into();
        write_record(&dir, &invalid);
        assert!(load_record(&root, &dir).is_err());
        write_record(&dir, &first);
        let plist = dir.join("Demo.app/Contents/Info.plist");
        fs::write(plist, b"invalid").expect("corrupt app identity");
        assert!(checked_paths_at(&root, &first).is_err());
        assert!(checked_paths_at(&root, &other).is_ok());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn changed_records_and_symlinked_storage_are_rejected() {
        let root = crate::update_verify::create_secure_temp_dir("rollback-links").expect("dir");
        let snap = fixture(&root, "first");
        let dir = root.join(&snap.id);
        let mut stale = snap.clone();
        stale.version = "2".into();
        assert!(checked_paths_at(&root, &stale).is_err());
        let mut renamed = snap.clone();
        renamed.original_path = "/Applications/Other.app".into();
        write_record(&dir, &renamed);
        assert!(load_record(&root, &dir).is_err());
        write_record(&dir, &snap);
        symlink(&dir, root.join("org.demo/alias")).expect("link");
        assert!(load_record(&root, &root.join("org.demo/alias")).is_err());
        let moved = root.join("moved");
        fs::rename(root.join("org.demo"), &moved).expect("move");
        symlink(&moved, root.join("org.demo")).expect("linked parent");
        assert!(checked_paths_at(&root, &snap).is_err());
        let _ = fs::remove_dir_all(root);
    }
}
