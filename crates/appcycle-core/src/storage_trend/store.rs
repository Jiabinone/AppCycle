//! 仅在读到的基线原文仍与磁盘一致时更新趋势记录。

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::Path;

use super::{
    MAX_STORAGE_BASELINES, MAX_STORE_BYTES, StorageBaseline, require_store_path, sort_newest_first,
};
use crate::fs_utils::bounded;
use crate::i18n::{Locale, current_locale, pick};

struct Store {
    original: Option<Vec<u8>>,
    rows: Vec<StorageBaseline>,
}

fn store_limit_error() -> String {
    pick(
        "空间趋势文件超过 16 MiB 上限",
        "Storage trend file exceeds the 16 MiB limit",
    )
    .into()
}

fn validate(rows: &[StorageBaseline]) -> Result<(), String> {
    let mut ids = HashSet::new();
    let invalid = rows
        .iter()
        .any(|b| b.id.trim().is_empty() || !ids.insert(&b.id));
    if invalid || rows.len() > MAX_STORAGE_BASELINES {
        return Err(pick(
            "基线数量或标识无效，请检查空间趋势文件",
            "Invalid baseline count or ID. Check the storage trend file.",
        )
        .into());
    }
    Ok(())
}

impl Store {
    fn open(path: &Path) -> Result<Self, String> {
        let bytes = match bounded::read(path, MAX_STORE_BYTES) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => {
                return Ok(Self {
                    original: None,
                    rows: Vec::new(),
                });
            }
            Err(e) => {
                return Err(match e.kind() {
                    ErrorKind::InvalidData => store_limit_error(),
                    ErrorKind::InvalidInput => pick(
                        "空间趋势必须是普通文件，且不能含有链接",
                        "Storage trend data must be a regular file without links",
                    )
                    .into(),
                    _ => crate::i18n_err::err_colon("读取基线失败", "Failed to read baselines", e),
                });
            }
        };
        let mut rows: Vec<StorageBaseline> = serde_json::from_slice(&bytes).map_err(|err| {
            let (line, column) = (err.line(), err.column());
            match current_locale() {
                Locale::ZhHans => format!("空间趋势格式无效（第 {line} 行，第 {column} 列）"),
                Locale::En => format!("Invalid storage trend data at line {line}, column {column}"),
            }
        })?;
        validate(&rows)?;
        sort_newest_first(&mut rows);
        Ok(Self {
            original: Some(bytes),
            rows,
        })
    }

    fn check_displayed(&self, expected: &[StorageBaseline]) -> Result<(), String> {
        if self.rows.as_slice() != expected {
            return Err(pick(
                "基线已变化，请刷新后再试",
                "Baselines changed. Refresh and try again.",
            )
            .into());
        }
        Ok(())
    }

    fn publish(mut self, path: &Path) -> Result<Vec<StorageBaseline>, String> {
        sort_newest_first(&mut self.rows);
        self.rows.truncate(MAX_STORAGE_BASELINES);
        validate(&self.rows)?;
        let bytes = serde_json::to_vec_pretty(&self.rows).map_err(|e| {
            crate::i18n_err::err_colon("序列化存储基线失败", "Failed to serialize baselines", e)
        })?;
        if bytes.len() as u64 > MAX_STORE_BYTES {
            return Err(store_limit_error());
        }
        bounded::write_if_unchanged(path, self.original.as_deref(), &bytes, MAX_STORE_BYTES)?;
        Ok(self.rows)
    }
}

pub(super) fn read_baselines(path: &Path) -> Result<Vec<StorageBaseline>, String> {
    Ok(Store::open(path)?.rows)
}

pub fn save_baselines_to(path: &Path, baselines: &[StorageBaseline]) -> Result<(), String> {
    let mut store = Store::open(path)?;
    store.rows = baselines.to_vec();
    store.publish(path).map(|_| ())
}

pub fn record_baseline_at(
    path: &Path,
    baseline: StorageBaseline,
    min_interval_secs: u64,
) -> Result<bool, String> {
    let mut store = Store::open(path)?;
    if min_interval_secs > 0
        && let Some(latest) = store.rows.first()
        && baseline.epoch_secs < latest.epoch_secs.saturating_add(min_interval_secs)
    {
        return Ok(false);
    }
    store.rows.retain(|b| b.id != baseline.id);
    store.rows.push(baseline);
    store.publish(path)?;
    Ok(true)
}

pub(super) fn delete_at(
    path: &Path,
    id: &str,
    expected: Option<&[StorageBaseline]>,
) -> Result<(bool, Vec<StorageBaseline>), String> {
    let mut store = Store::open(path)?;
    if let Some(displayed) = expected {
        store.check_displayed(displayed)?;
    }
    let Some(index) = store.rows.iter().position(|b| b.id == id) else {
        return Ok((false, store.rows));
    };
    store.rows.remove(index);
    Ok((true, store.publish(path)?))
}

pub fn delete_matching_baseline(
    id: &str,
    expected: &[StorageBaseline],
) -> Result<(bool, Vec<StorageBaseline>), String> {
    delete_at(&require_store_path()?, id, Some(expected))
}

fn clear_at(path: &Path, expected: &[StorageBaseline]) -> Result<(), String> {
    let mut store = Store::open(path)?;
    store.check_displayed(expected)?;
    store.rows.clear();
    store.publish(path).map(|_| ())
}

pub fn clear_matching_baselines(expected: &[StorageBaseline]) -> Result<(), String> {
    clear_at(&require_store_path()?, expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn sample(epoch_secs: u64) -> StorageBaseline {
        StorageBaseline {
            id: epoch_secs.to_string(),
            epoch_secs,
            timestamp_label: format!("sample-{epoch_secs}"),
            volume_total_bytes: 1000,
            volume_available_bytes: 200,
            total_apps_bytes: 300,
            total_cleanup_bytes: 0,
            app_count: 0,
            apps: Vec::new(),
        }
    }

    #[test]
    fn stale_writers_and_stale_selections_keep_the_latest_version() {
        let dir = crate::update_verify::create_secure_temp_dir("trend-conflict").expect("dir");
        let path = dir.join("trend.json");
        let mut initial = Store::open(&path).expect("missing");
        let rows = [sample(10)];
        save_baselines_to(&path, &rows).expect("published");
        initial.rows.push(sample(20));
        assert!(initial.publish(&path).is_err());
        let mut old = Store::open(&path).expect("old");
        let mut newer = sample(10);
        newer.total_apps_bytes = 400;
        record_baseline_at(&path, newer.clone(), 0).expect("update");
        old.rows.clear();
        assert!(old.publish(&path).is_err());
        assert!(delete_at(&path, "10", Some(&rows)).is_err());
        assert!(clear_at(&path, &rows).is_err());
        assert_eq!(read_baselines(&path).expect("new"), [newer]);

        record_baseline_at(&path, sample(30), 0).expect("append");
        let current = read_baselines(&path).expect("two");
        let (deleted, rest) = delete_at(&path, "10", Some(&current)).expect("delete");
        assert!(deleted);
        assert_eq!(rest, [sample(30)]);
        clear_at(&path, &rest).expect("clear");
        assert!(read_baselines(&path).expect("empty").is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn malformed_or_ambiguous_store_cannot_be_erased() {
        let dir = crate::update_verify::create_secure_temp_dir("trend-invalid").expect("dir");
        let path = dir.join("trend.json");
        let duplicate = serde_json::to_vec(&[sample(11), sample(11)]).expect("duplicate");
        for raw in [b"{".to_vec(), duplicate] {
            fs::write(&path, &raw).expect("invalid");
            assert!(clear_at(&path, &[]).is_err());
            assert!(delete_at(&path, "11", None).is_err());
            assert!(save_baselines_to(&path, &[]).is_err());
            assert_eq!(fs::read(&path).expect("preserved"), raw);
        }
        let _ = fs::remove_dir_all(dir);
    }
}
