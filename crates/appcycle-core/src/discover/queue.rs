use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{DiscoverItem, DiscoverSource};
use crate::brew_api::is_valid_cask_token;

/// 装机勾选清单中的单个待安装条目。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoverQueueEntry {
    pub key: String,
    pub source: DiscoverSource,
    pub id: String,
    pub name: String,
    pub version: String,
    pub cask_token: Option<String>,
}

/// 装机勾选清单的统计摘要。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiscoverQueueSummary {
    pub total: usize,
    pub cask_count: usize,
    pub formula_count: usize,
}

/// 校验 Homebrew Formula 名称（含 `tap/formula`），拦截空串、超长、前导 `-`、路径穿越及非法字符。
pub fn is_valid_formula_token(token: &str) -> bool {
    !token.is_empty()
        && token.len() <= 128
        && !token.starts_with('-')
        && !token.starts_with('/')
        && !token.ends_with('/')
        && !token.contains("..")
        && !token.contains("//")
        && token.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'@' | b'/')
        })
}

fn is_safe_cask_token(token: &str) -> bool {
    is_valid_cask_token(token) && !token.contains("..")
}

fn extract_custom_cask_token(item: &DiscoverItem) -> Option<&str> {
    if item.source != DiscoverSource::Custom {
        return None;
    }
    if let Some(raw) = item.badge.as_deref().and_then(|b| b.strip_prefix("cask:")) {
        let trimmed = raw.trim();
        return is_safe_cask_token(trimmed).then_some(trimmed);
    }
    if let Some(raw) = item.id.strip_prefix("cask:") {
        let trimmed = raw.trim();
        return is_safe_cask_token(trimmed).then_some(trimmed);
    }
    None
}

/// 判断发现页条目是否支持加入批量静默安装队列（仅未安装 Cask / Formula / 带 cask 字段的自定义源）。
pub fn is_batch_installable(item: &DiscoverItem) -> bool {
    if item.installed {
        return false;
    }
    match item.source {
        DiscoverSource::Cask => is_safe_cask_token(&item.id),
        DiscoverSource::Formula => is_valid_formula_token(&item.id),
        DiscoverSource::Custom => extract_custom_cask_token(item).is_some(),
        DiscoverSource::GitHub | DiscoverSource::All => false,
    }
}

/// 自定义源与官方目录指向同一个 Cask 时共享队列和安装状态。
pub fn queue_key_for_item(item: &DiscoverItem) -> String {
    if let Some(token) = extract_custom_cask_token(item) {
        return format!("Cask:{token}");
    }
    format!("{:?}:{}", item.source, item.id)
}

/// 同次搜索中可能有多张卡片指向同一个安装目标。
pub fn mark_target_installed(items: &mut [DiscoverItem], key: &str) {
    for item in items {
        if is_batch_installable(item) && queue_key_for_item(item) == key {
            item.installed = true;
        }
    }
}

fn installed_after_success(item: &DiscoverItem, on_disk: impl FnOnce(&str) -> bool) -> bool {
    let token = match item.source {
        DiscoverSource::Formula => return true,
        DiscoverSource::Cask => Some(item.id.as_str()),
        DiscoverSource::Custom => extract_custom_cask_token(item),
        DiscoverSource::GitHub | DiscoverSource::All => None,
    };
    // 没有 Homebrew 时，打开下载页也会返回成功，不能据此宣称已安装。
    token.is_some_and(|t| item.download_url.is_none() || on_disk(t))
}

/// 单项获取保留原有提示，并单独返回是否应同步已安装状态。
pub fn install_with_status(item: &DiscoverItem) -> Result<(String, bool), String> {
    let message = super::install_discover_item(item)?;
    let installed = installed_after_success(item, crate::brew_api::is_cask_installed_on_disk);
    Ok((message, installed))
}

/// 从可批量安装的 `DiscoverItem` 构造队列条目；不满足条件返回 `None`。
pub fn queue_entry_from_item(item: &DiscoverItem) -> Option<DiscoverQueueEntry> {
    if !is_batch_installable(item) {
        return None;
    }
    let cask_token = match item.source {
        DiscoverSource::Cask => Some(item.id.clone()),
        DiscoverSource::Custom => extract_custom_cask_token(item).map(str::to_string),
        DiscoverSource::Formula | DiscoverSource::GitHub | DiscoverSource::All => None,
    };
    Some(DiscoverQueueEntry {
        key: queue_key_for_item(item),
        source: item.source,
        id: item.id.clone(),
        name: item.name.clone(),
        version: item.version.clone(),
        cask_token,
    })
}

/// 将队列条目还原为可供 `install_discover_item` 执行的 `DiscoverItem`。
pub fn entry_to_discover_item(entry: &DiscoverQueueEntry) -> DiscoverItem {
    let badge = if entry.source == DiscoverSource::Custom {
        entry.cask_token.as_ref().map(|t| format!("cask: {t}"))
    } else {
        None
    };
    let id = if entry.source == DiscoverSource::Custom {
        entry.cask_token.clone().unwrap_or_else(|| entry.id.clone())
    } else {
        entry.id.clone()
    };
    DiscoverItem {
        id,
        source: entry.source,
        name: entry.name.clone(),
        desc: String::new(),
        version: entry.version.clone(),
        badge,
        stars: None,
        homepage: None,
        download_url: None,
        installed: false,
    }
}

/// 统计装机勾选清单中的总数、Cask 数与 Formula 数。
pub fn summarize_discover_queue(entries: &[DiscoverQueueEntry]) -> DiscoverQueueSummary {
    let mut cask_count = 0usize;
    let mut formula_count = 0usize;
    for entry in entries {
        match entry.source {
            DiscoverSource::Cask => cask_count += 1,
            DiscoverSource::Custom if entry.cask_token.is_some() => cask_count += 1,
            DiscoverSource::Formula => formula_count += 1,
            DiscoverSource::Custom | DiscoverSource::GitHub | DiscoverSource::All => {}
        }
    }
    DiscoverQueueSummary {
        total: entries.len(),
        cask_count,
        formula_count,
    }
}

/// 根据队列条目生成标准 `Brewfile`（`brew` 与 `cask` 分类、去重、字母序稳定排序并过滤非法 token）。
pub fn build_discover_brewfile(entries: &[DiscoverQueueEntry]) -> String {
    let mut formulas = BTreeSet::new();
    let mut casks = BTreeSet::new();

    for entry in entries {
        match entry.source {
            DiscoverSource::Formula => {
                if is_valid_formula_token(&entry.id) {
                    formulas.insert(entry.id.clone());
                }
            }
            DiscoverSource::Cask => {
                if is_safe_cask_token(&entry.id) {
                    casks.insert(entry.id.clone());
                }
            }
            DiscoverSource::Custom => {
                if let Some(token) = entry.cask_token.as_deref()
                    && is_safe_cask_token(token)
                {
                    casks.insert(token.to_string());
                }
            }
            DiscoverSource::GitHub | DiscoverSource::All => {}
        }
    }

    if formulas.is_empty() && casks.is_empty() {
        return String::new();
    }

    let mut lines = Vec::with_capacity(formulas.len() + casks.len());
    for formula in formulas {
        lines.push(format!("brew \"{formula}\""));
    }
    for cask in casks {
        lines.push(format!("cask \"{cask}\""));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_item(source: DiscoverSource, id: &str, installed: bool) -> DiscoverItem {
        DiscoverItem {
            id: id.into(),
            source,
            name: id.into(),
            desc: String::new(),
            version: "1.0.0".into(),
            badge: None,
            stars: None,
            homepage: None,
            download_url: None,
            installed,
        }
    }

    #[test]
    fn formula_token_validation_accepts_valid_and_rejects_unsafe() {
        for ok in ["ripgrep", "node@20", "gtk+3", "oven-sh/bun/bun", "eza_0.1"] {
            assert!(is_valid_formula_token(ok), "expected valid: {ok}");
        }
        let too_long = "a".repeat(129);
        for bad in [
            "",
            "-rf",
            "foo;rm",
            "foo..bar",
            "../evil",
            "foo bar",
            "foo\nbar",
            "/leading",
            "trailing/",
            "double//slash",
            &too_long,
        ] {
            assert!(!is_valid_formula_token(bad), "expected invalid: {bad}");
        }
    }

    #[test]
    fn is_batch_installable_enforces_source_installed_and_token_safety() {
        assert!(is_batch_installable(&make_item(
            DiscoverSource::Cask,
            "ghostty",
            false
        )));
        assert!(is_batch_installable(&make_item(
            DiscoverSource::Formula,
            "ripgrep",
            false
        )));

        // 已安装项不可加入队列
        assert!(!is_batch_installable(&make_item(
            DiscoverSource::Cask,
            "ghostty",
            true
        )));
        assert!(!is_batch_installable(&make_item(
            DiscoverSource::Formula,
            "ripgrep",
            true
        )));

        // GitHub 与 All 不可加入批量静默安装队列
        assert!(!is_batch_installable(&make_item(
            DiscoverSource::GitHub,
            "owner/repo",
            false
        )));
        assert!(!is_batch_installable(&make_item(
            DiscoverSource::All,
            "ghostty",
            false
        )));

        // 自定义源仅当携带合法 cask token 时才可批量安装
        let mut custom_url_only = make_item(DiscoverSource::Custom, "AppCycle", false);
        custom_url_only.download_url = Some("https://github.com/Jiabinone/AppCycle".into());
        assert!(!is_batch_installable(&custom_url_only));

        let mut custom_with_cask = make_item(DiscoverSource::Custom, "ghostty", false);
        custom_with_cask.badge = Some("cask: ghostty".into());
        assert!(is_batch_installable(&custom_with_cask));

        let mut custom_bad_cask = make_item(DiscoverSource::Custom, "evil", false);
        custom_bad_cask.badge = Some("cask: foo;rm".into());
        assert!(!is_batch_installable(&custom_bad_cask));

        // 拦截非法 token（含 ;、..、-rf、空格）
        for bad in ["foo;rm", "foo..bar", "../evil", "-rf", "foo bar"] {
            assert!(
                !is_batch_installable(&make_item(DiscoverSource::Cask, bad, false)),
                "cask should reject {bad}"
            );
            assert!(
                !is_batch_installable(&make_item(DiscoverSource::Formula, bad, false)),
                "formula should reject {bad}"
            );
        }
    }

    #[test]
    fn queue_entry_roundtrip_preserves_custom_cask_badge() {
        let mut custom = make_item(DiscoverSource::Custom, "Ghostty", false);
        custom.name = "Ghostty".into();
        custom.badge = Some("cask: ghostty".into());

        let entry = queue_entry_from_item(&custom).expect("custom cask should enqueue");
        assert_eq!(entry.key, "Cask:ghostty");
        assert_eq!(entry.cask_token.as_deref(), Some("ghostty"));

        let restored = entry_to_discover_item(&entry);
        assert_eq!(restored.source, DiscoverSource::Custom);
        assert_eq!(restored.id, "ghostty");
        assert_eq!(restored.badge.as_deref(), Some("cask: ghostty"));
    }

    #[test]
    fn cask_aliases_share_install_status_but_not_other_types_or_invalid_sources() {
        let cask = make_item(DiscoverSource::Cask, "demo", false);
        let mut alias = make_item(DiscoverSource::Custom, "My Demo", false);
        alias.badge = Some("cask: demo".into());
        let mut invalid = make_item(DiscoverSource::Custom, "demo", false);
        invalid.badge = Some("cask: ../demo".into());
        let formula = make_item(DiscoverSource::Formula, "demo", false);
        let url = make_item(DiscoverSource::Custom, "demo", false);
        let key = queue_key_for_item(&cask);
        assert_eq!(key, queue_key_for_item(&alias));
        assert_ne!(key, queue_key_for_item(&formula));
        assert_ne!(key, queue_key_for_item(&invalid));
        assert!(queue_entry_from_item(&invalid).is_none());
        let mut items = [cask, alias, invalid, formula, url];
        mark_target_installed(&mut items, &key);
        assert!(items[0].installed && items[1].installed);
        assert!(items[2..].iter().all(|item| !item.installed));
        assert_eq!(queue_key_for_item(&items[1]), key);
    }

    #[test]
    fn opening_a_download_page_does_not_confirm_an_install() {
        let mut item = make_item(DiscoverSource::Custom, "alias", false);
        item.download_url = Some("https://example.invalid/app".into());
        assert!(!installed_after_success(&item, |_| true));
        item.badge = Some("cask: demo".into());
        assert!(!installed_after_success(&item, |_| false));
        assert!(installed_after_success(&item, |token| token == "demo"));
        item.download_url = None;
        assert!(installed_after_success(&item, |_| false));
    }

    #[test]
    fn summarize_counts_casks_custom_casks_and_formulas() {
        let mut custom = make_item(DiscoverSource::Custom, "ghostty", false);
        custom.badge = Some("cask: ghostty".into());
        let entries = vec![
            queue_entry_from_item(&make_item(DiscoverSource::Cask, "raycast", false)).unwrap(),
            queue_entry_from_item(&custom).unwrap(),
            queue_entry_from_item(&make_item(DiscoverSource::Formula, "ripgrep", false)).unwrap(),
        ];
        let summary = summarize_discover_queue(&entries);
        assert_eq!(
            summary,
            DiscoverQueueSummary {
                total: 3,
                cask_count: 2,
                formula_count: 1,
            }
        );
    }

    #[test]
    fn build_brewfile_empty_dedup_sort_and_filter_invalid() {
        assert_eq!(build_discover_brewfile(&[]), "");

        let mut custom_ghostty = make_item(DiscoverSource::Custom, "Ghostty", false);
        custom_ghostty.badge = Some("cask: ghostty".into());

        let mut entries = vec![
            queue_entry_from_item(&make_item(DiscoverSource::Cask, "zed", false)).unwrap(),
            queue_entry_from_item(&make_item(DiscoverSource::Cask, "ghostty", false)).unwrap(),
            queue_entry_from_item(&custom_ghostty).unwrap(),
            queue_entry_from_item(&make_item(DiscoverSource::Formula, "ripgrep", false)).unwrap(),
            queue_entry_from_item(&make_item(DiscoverSource::Formula, "fd", false)).unwrap(),
            queue_entry_from_item(&make_item(DiscoverSource::Formula, "fd", false)).unwrap(),
        ];
        // 注入畸形手工条目，确保 build_discover_brewfile 仍做二次过滤
        entries.push(DiscoverQueueEntry {
            key: "Formula:bad".into(),
            source: DiscoverSource::Formula,
            id: "bad;echo\npwned".into(),
            name: "bad".into(),
            version: "1.0".into(),
            cask_token: None,
        });
        entries.push(DiscoverQueueEntry {
            key: "Cask:bad".into(),
            source: DiscoverSource::Cask,
            id: "-rf".into(),
            name: "bad".into(),
            version: "1.0".into(),
            cask_token: None,
        });

        let brewfile = build_discover_brewfile(&entries);
        assert_eq!(
            brewfile,
            "brew \"fd\"\nbrew \"ripgrep\"\ncask \"ghostty\"\ncask \"zed\""
        );
    }
}
