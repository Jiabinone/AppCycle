use std::path::Path;

use super::{
    MAX_HISTORY_ENTRIES, MAX_HISTORY_READ_BYTES, format_history_json, history_path,
    read_history_checked,
};
use crate::fs_utils::write_file_atomic_nofollow;
use crate::i18n::{current_locale, pick_for};
use crate::i18n_core;
use crate::models::HistoryEntry;

pub fn save_history_to_path(path: &Path, entries: &[HistoryEntry]) -> Result<(), String> {
    let loc = current_locale();
    let slice = &entries[..entries.len().min(MAX_HISTORY_ENTRIES)];
    let json = format_history_json(slice)?;
    if json.len() as u64 > MAX_HISTORY_READ_BYTES {
        return Err(pick_for(
            loc,
            "操作记录超过 8 MiB，已保留原文件",
            "Activity history exceeds 8 MiB. The original file was kept.",
        )
        .into());
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| {
            i18n_core::fmt1(loc, "创建目录失败: ", "Failed to create directory: ", e)
        })?;
    }
    // 读取失败后桌面仍可显示本次会话的操作，不能用它覆盖无法解析的历史。
    drop(read_history_checked(path)?);
    write_file_atomic_nofollow(path, json.as_bytes(), 0o600)
}

fn append_at(
    path: Option<&Path>,
    entries: &mut Vec<HistoryEntry>,
    entry: HistoryEntry,
) -> Result<(), String> {
    entries.insert(0, entry);
    let path = path.ok_or_else(|| i18n_core::err_no_home_dir(current_locale()))?;
    save_history_to_path(path, entries)
}

/// 返回该条操作是否保存到磁盘。失败时仍保留窗口内的记录。
pub fn record_history_entry(entries: &mut Vec<HistoryEntry>, entry: HistoryEntry) -> bool {
    if append_at(history_path().as_deref(), entries, entry).is_err() {
        crate::console_log::append_console_log(
            "History",
            pick_for(
                current_locale(),
                "操作记录只保留在当前窗口，请检查历史文件的格式、大小和写入权限。",
                "History saved in memory only. Check file format, size and write access.",
            ),
            true,
        );
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::load_history_from_path;
    use crate::history::query::prune_history_keep_latest_at;
    use crate::models::HistoryKind;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn entry() -> HistoryEntry {
        HistoryEntry {
            kind: HistoryKind::Config,
            title: "Theme".into(),
            detail: "Changed".into(),
            timestamp: "2027-01-01 11:30".into(),
            delta_label: None,
        }
    }

    #[test]
    fn damaged_history_cannot_be_replaced_by_an_append_prune_or_clear() {
        let root = crate::update_verify::create_secure_temp_dir("history-preserve").expect("root");
        let path = root.join("history.json");
        let bad = br#"[{"kind":"private.invalid.kind"}]"#;
        fs::write(&path, bad).expect("invalid");
        let mut memory = load_history_from_path(&path);
        assert!(memory.is_empty());
        let err = append_at(Some(&path), &mut memory, entry()).expect_err("refused");
        assert!(!err.contains("private.invalid.kind"));
        assert_eq!(memory.len(), 1);
        assert!(prune_history_keep_latest_at(&path, &memory, 0).is_err());
        assert!(save_history_to_path(&path, &[]).is_err());
        assert_eq!(fs::read(&path).expect("intact").as_slice(), bad);
        fs::File::create(&path)
            .expect("create")
            .set_len(MAX_HISTORY_READ_BYTES + 1)
            .expect("oversized");
        assert!(append_at(Some(&path), &mut memory, entry()).is_err());
        assert_eq!(memory.len(), 2);
        assert_eq!(
            fs::metadata(path).expect("preserved").len(),
            MAX_HISTORY_READ_BYTES + 1
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn history_checks_encoded_size_before_replacing_valid_content() {
        let root = crate::update_verify::create_secure_temp_dir("history-size").expect("root");
        let path = root.join("nested/history.json");
        let mut memory = Vec::new();
        append_at(Some(&path), &mut memory, entry()).expect("first");
        let intact = fs::read(&path).expect("saved");
        let mut large = entry();
        large.detail = "\n".repeat(MAX_HISTORY_READ_BYTES as usize / 2);
        assert!(append_at(Some(&path), &mut memory, large).is_err());
        assert_eq!(memory.len(), 2);
        assert_eq!(fs::read(&path).expect("unchanged"), intact);
        let linked_dir = root.join("linked");
        symlink(root.join("nested"), &linked_dir).expect("link");
        let link = linked_dir.join("history.json");
        assert!(load_history_from_path(&link).is_empty());
        assert!(save_history_to_path(&link, &[]).is_err());
        assert_eq!(fs::read(&path).expect("unchanged"), intact);
        save_history_to_path(&path, &[]).expect("clear valid data");
        assert!(read_history_checked(&path).expect("read empty").is_empty());
        let _ = fs::remove_dir_all(root);
    }
}
