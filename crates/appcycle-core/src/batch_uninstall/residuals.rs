use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use super::{BulkUninstallPlan, BulkUninstallSummary};
use crate::cleanup::is_safe_residual_target;
use crate::fs_utils::expand_home;
use crate::models::AppEntry;

#[derive(Clone, Default)]
pub(super) struct Owners<'a> {
    pub(super) preserved: bool,
    pub(super) paths: BTreeSet<&'a str>,
    pub(super) primary: Option<(&'a str, &'a str)>,
}

impl Owners<'_> {
    fn include(&mut self, other: &Self) {
        self.preserved |= other.preserved;
        self.paths.extend(other.paths.iter().copied());
    }
}

pub(super) fn key(path: &str) -> PathBuf {
    // 同一目录可能同时来自绝对路径和主目录缩写。只用归一化结果做保护与去重。
    let expanded = expand_home(path);
    PathBuf::from(expanded.to_string_lossy().to_lowercase())
}

pub(super) fn index<'a>(
    apps: &'a [AppEntry],
    selected: &HashSet<usize>,
) -> HashMap<PathBuf, Owners<'a>> {
    let mut direct = HashMap::<PathBuf, Owners<'a>>::new();
    for app in apps {
        let chosen = selected.contains(&app.id);
        for residual in &app.residuals {
            let owners = direct.entry(key(&residual.path)).or_default();
            if chosen {
                owners.paths.insert(app.path.as_str());
                // 用稳定安装路径分配去重后的体积，列表重排不改变预览归属。
                let candidate = (app.path.as_str(), residual.path.as_str());
                if owners.primary.is_none_or(|current| candidate < current)
                    && is_safe_residual_target(&residual.path)
                {
                    owners.primary = Some(candidate);
                }
            } else {
                owners.preserved = true;
            }
        }
    }

    // 只合并真实父子路径，不把同一套件下彼此独立的兄弟目录当作共享项。
    let mut result = direct.clone();
    for (path, owners) in &direct {
        for parent in path.ancestors().skip(1) {
            if let Some(ancestor) = direct.get(parent) {
                if let Some(entry) = result.get_mut(path) {
                    entry.include(ancestor);
                }
                if let Some(entry) = result.get_mut(parent) {
                    entry.include(owners);
                }
            }
        }
    }
    result
}

pub(super) fn covered_by_parent(
    index: &HashMap<PathBuf, Owners<'_>>,
    path: &std::path::Path,
) -> bool {
    path.ancestors().skip(1).any(|parent| {
        index
            .get(parent)
            .is_some_and(|owners| owners.primary.is_some() && !owners.preserved)
    })
}

/// 先收齐所有本体的实际结果，再按路径清理。未关联、失败或缺失结果均不得放行。
pub(super) fn apply_after_uninstall(
    plan: &BulkUninstallPlan,
    summary: &mut BulkUninstallSummary,
    mut remove: impl FnMut(&str) -> bool,
) {
    let removed: HashSet<&str> = plan
        .items
        .iter()
        .zip(&summary.outcomes)
        .filter(|(app, out)| out.removed && app.app_id == out.app_id && app.path == out.path)
        .map(|(app, _)| app.path.as_str())
        .collect();
    let mut seen = HashSet::new();
    for (app, out) in plan.items.iter().zip(&mut summary.outcomes) {
        if !out.removed || app.app_id != out.app_id || app.path != out.path {
            continue;
        }
        for residual in &app.exclusive_residuals {
            if !residual.owner_paths.contains(&app.path)
                || !residual
                    .owner_paths
                    .iter()
                    .all(|p| removed.contains(p.as_str()))
                || !seen.insert(key(&residual.path))
                || !remove(&residual.path)
            {
                continue;
            }
            out.freed_bytes = out.freed_bytes.saturating_add(residual.size_bytes);
            out.removed_residuals += 1;
            summary.total_freed_bytes = summary
                .total_freed_bytes
                .saturating_add(residual.size_bytes);
            summary.total_removed_residuals += 1;
        }
    }
}
