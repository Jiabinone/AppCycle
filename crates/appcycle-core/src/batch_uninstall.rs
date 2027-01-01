use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::cleanup::is_safe_residual_target;
use crate::fs_utils::{escape_markdown_cell, expand_home, now_timestamp_label};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::{AppEntry, AppSource, Arch, deduped_total_bytes, format_size};
use crate::process::quit_app;
use crate::trash::{is_protected_path, remove_item};

mod residuals;

/// 一条去重后的残留及所有关联的应用包路径。缺少归属时保守跳过。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkUninstallResidual {
    pub path: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub owner_paths: Vec<String>,
}

/// 扫描编号只在单次清单内有效，同一 Bundle ID 的多份安装按路径区分。
#[derive(Clone, Debug, Default)]
pub struct BulkAppSelection(HashMap<String, String>);

impl BulkAppSelection {
    pub fn matches(&self, path: &str, bundle_id: &str) -> bool {
        self.0.get(path).is_some_and(|id| id == bundle_id)
    }

    pub fn contains(&self, app: &AppEntry) -> bool {
        self.matches(&app.path, &app.bundle_id)
    }

    pub fn toggle(&mut self, app: &AppEntry) -> bool {
        if self.contains(app) {
            self.0.remove(&app.path);
            return false;
        }
        if !is_app_bulk_uninstallable(app) {
            return false;
        }
        self.0.insert(app.path.clone(), app.bundle_id.clone());
        true
    }

    pub fn select_all(&mut self, apps: &[AppEntry]) {
        for app in apps.iter().filter(|a| is_app_bulk_uninstallable(a)) {
            self.0.insert(app.path.clone(), app.bundle_id.clone());
        }
    }

    pub fn current_ids(&self, apps: &[AppEntry]) -> HashSet<usize> {
        let mut ids = HashSet::new();
        if self.0.is_empty() {
            return ids;
        }
        let mut seen = HashSet::new();
        for app in apps {
            // 异常缓存中的重复编号会让按编号规划的接口多选目标，整组跳过。
            if !seen.insert(app.id) {
                ids.remove(&app.id);
            } else if self.contains(app) && is_app_bulk_uninstallable(app) {
                ids.insert(app.id);
            }
        }
        ids
    }

    pub fn retain_apps(&mut self, apps: &[AppEntry]) {
        let ids = self.current_ids(apps);
        self.0 = apps
            .iter()
            .filter(|app| ids.contains(&app.id))
            .map(|app| (app.path.clone(), app.bundle_id.clone()))
            .collect();
    }

    pub fn forget(&mut self, removed: &Self) {
        self.0.retain(|path, id| !removed.matches(path, id));
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// 批量卸载计划中的单款应用条目。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkUninstallPlanItem {
    pub app_id: usize,
    pub name: String,
    pub bundle_id: String,
    pub path: String,
    pub running: bool,
    pub binary_size_bytes: u64,
    pub exclusive_residuals: Vec<BulkUninstallResidual>,
    pub residual_bytes: u64,
    pub shared_residual_preserved_count: usize,
}

/// 批量安全卸载规划结果（含共享残留保护与全局去重体积估算）。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkUninstallPlan {
    pub items: Vec<BulkUninstallPlanItem>,
    pub skipped_protected: usize,
    pub preserved_shared_residual_count: usize,
    pub total_app_bytes: u64,
    pub total_residual_bytes: u64,
}

impl BulkUninstallPlan {
    /// 忽略编号和枚举顺序，运行状态、体积和独享残留均参与确认。
    pub fn same_targets(&self, other: &Self) -> bool {
        if self == other {
            return true;
        }
        let normalized = |plan: &Self| {
            let mut plan = plan.clone();
            for item in &mut plan.items {
                item.app_id = 0;
                item.exclusive_residuals.sort_by(|a, b| a.path.cmp(&b.path));
            }
            plan.items.sort_by(|a, b| a.path.cmp(&b.path));
            plan
        };
        normalized(self) == normalized(other)
    }

    /// 用原计划还原成功目标，不能把后台返回的旧编号直接用于新清单。
    pub fn removed_selection(&self, summary: &BulkUninstallSummary) -> BulkAppSelection {
        let mut removed = BulkAppSelection::default();
        for (id, path) in summary.removed_app_ids.iter().zip(&summary.removed_paths) {
            if let Some(item) = self
                .items
                .iter()
                .find(|i| i.app_id == *id && i.path == *path)
            {
                removed.0.insert(path.clone(), item.bundle_id.clone());
            }
        }
        removed
    }

    pub fn total_bytes(&self) -> u64 {
        self.total_app_bytes
            .saturating_add(self.total_residual_bytes)
    }

    pub fn total_residual_count(&self) -> usize {
        self.items.iter().map(|i| i.exclusive_residuals.len()).sum()
    }

    pub fn running_count(&self) -> usize {
        self.items.iter().filter(|i| i.running).count()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// 单款应用批量卸载执行结果。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkUninstallItemOutcome {
    pub app_id: usize,
    pub name: String,
    pub path: String,
    pub removed: bool,
    pub freed_bytes: u64,
    pub removed_residuals: usize,
    pub error: Option<String>,
}

/// 批量卸载执行汇总。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkUninstallSummary {
    pub outcomes: Vec<BulkUninstallItemOutcome>,
    pub removed_app_ids: Vec<usize>,
    pub removed_names: Vec<String>,
    pub removed_paths: Vec<String>,
    pub failed_count: usize,
    pub total_freed_bytes: u64,
    pub total_removed_residuals: usize,
}

/// 判断应用是否允许加入批量卸载队列：
/// 严格拦截受保护应用、系统来源应用、非 `.app` 路径以及受保护路径树。
pub fn is_app_bulk_uninstallable(app: &AppEntry) -> bool {
    if app.protected || app.source == AppSource::System || app.bundle_id.trim().is_empty() {
        return false;
    }
    if app.path.trim().is_empty() || app.path.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return false;
    }
    let path = Path::new(&app.path);
    let is_app_ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("app"));
    path.is_absolute() && is_app_ext && !is_protected_path(path)
}

/// 收集切片内所有满足批量卸载安全条件的应用 ID。
pub fn collect_uninstallable_ids(apps: &[AppEntry]) -> HashSet<usize> {
    apps.iter()
        .filter(|app| is_app_bulk_uninstallable(app))
        .map(|app| app.id)
        .collect()
}

/// 基于当前全量应用列表与选中 ID 集合构建安全批量卸载计划：
/// 1. 自动拦截受保护/系统应用并统计 `skipped_protected`；
/// 2. 保留未选应用及受保护应用引用的残留，包括父子目录重叠的情形；
/// 3. 多个选中应用引用的同一路径仅计一次，执行时要求所有关联应用都成功卸载。
pub fn build_bulk_uninstall_plan(
    apps: &[AppEntry],
    selected_ids: &HashSet<usize>,
) -> BulkUninstallPlan {
    let mut plan = BulkUninstallPlan::default();
    if selected_ids.is_empty() {
        return plan;
    }

    let mut target_ids = HashSet::new();
    for app in apps {
        if !selected_ids.contains(&app.id) {
            continue;
        }
        if is_app_bulk_uninstallable(app) {
            target_ids.insert(app.id);
        } else {
            plan.skipped_protected += 1;
        }
    }

    if target_ids.is_empty() {
        return plan;
    }

    let owners = residuals::index(apps, &target_ids);
    let mut seen_selected_residuals = HashSet::new();
    let mut preserved_shared_paths = HashSet::new();

    for app in apps {
        if !target_ids.contains(&app.id) {
            continue;
        }

        let mut exclusive_residuals = Vec::new();
        let mut residual_bytes = 0u64;
        let mut shared_residual_preserved_count = 0usize;

        for residual in &app.residuals {
            let path = residual.path.as_str();
            let key = residuals::key(path);
            let Some(usage) = owners.get(&key) else {
                continue;
            };
            if usage.preserved {
                shared_residual_preserved_count += 1;
                preserved_shared_paths.insert(key);
                continue;
            }
            if usage.primary != Some((app.path.as_str(), path))
                || residuals::covered_by_parent(&owners, &key)
            {
                continue;
            }
            if seen_selected_residuals.insert(key) {
                residual_bytes = residual_bytes.saturating_add(residual.size_bytes);
                exclusive_residuals.push(BulkUninstallResidual {
                    path: residual.path.clone(),
                    size_bytes: residual.size_bytes,
                    owner_paths: usage.paths.iter().map(|p| (*p).to_string()).collect(),
                });
            }
        }

        plan.total_app_bytes = plan.total_app_bytes.saturating_add(app.binary_size_bytes);
        plan.total_residual_bytes = plan.total_residual_bytes.saturating_add(residual_bytes);
        plan.items.push(BulkUninstallPlanItem {
            app_id: app.id,
            name: app.name.clone(),
            bundle_id: app.bundle_id.clone(),
            path: app.path.clone(),
            running: app.running,
            binary_size_bytes: app.binary_size_bytes,
            exclusive_residuals,
            residual_bytes,
            shared_residual_preserved_count,
        });
    }

    plan.preserved_shared_residual_count = preserved_shared_paths.len();
    plan
}

fn matches_installed_bundle(path_str: &str, bundle_id: &str) -> bool {
    if bundle_id.trim().is_empty() || path_str.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return false;
    }
    let path_obj = Path::new(path_str);
    let is_app_ext = path_obj
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("app"));
    let contents = path_obj.join("Contents");
    if !path_obj.is_absolute()
        || !is_app_ext
        || is_protected_path(path_obj)
        || !std::fs::symlink_metadata(path_obj).is_ok_and(|m| m.is_dir())
        || !std::fs::symlink_metadata(&contents).is_ok_and(|m| m.is_dir())
    {
        return false;
    }
    let Some(dict) = crate::plist_safe::read_plist_dict_safe(&contents.join("Info.plist")) else {
        return false;
    };
    dict.get("CFBundleIdentifier")
        .and_then(plist::Value::as_string)
        == Some(bundle_id)
}

/// 按规划顺序逐项执行批量安全卸载：
/// - 逐项复验 `.app` 合法性与非受保护路径；
/// - 运行中的应用先调用 `quit_app` 温和退出并短暂等待；
/// - 调用 `remove_item` 遵循 `use_trash` 移除本体与去重后的独享安全残留；
/// - 单项失败仅记录错误并继续执行其余应用，绝不中断整批任务。
pub fn execute_bulk_uninstall_plan(
    plan: &BulkUninstallPlan,
    use_trash: bool,
) -> BulkUninstallSummary {
    let loc = current_locale();
    let mut summary = BulkUninstallSummary::default();

    for item in &plan.items {
        let verified = matches_installed_bundle(&item.path, &item.bundle_id);
        if verified && item.running {
            let _ = quit_app(&item.bundle_id, &item.name);
            std::thread::sleep(std::time::Duration::from_millis(350));
        }
        if !verified || (item.running && !matches_installed_bundle(&item.path, &item.bundle_id)) {
            summary.failed_count += 1;
            summary.outcomes.push(BulkUninstallItemOutcome {
                app_id: item.app_id,
                name: item.name.clone(),
                path: item.path.clone(),
                removed: false,
                freed_bytes: 0,
                removed_residuals: 0,
                error: Some(
                    pick_for(
                        loc,
                        "应用已更换、不可用或受保护，请重新扫描",
                        "The app changed, is unavailable, or is protected. Scan again.",
                    )
                    .to_string(),
                ),
            });
            continue;
        }

        if let Err(err) = remove_item(&item.path, use_trash) {
            summary.failed_count += 1;
            summary.outcomes.push(BulkUninstallItemOutcome {
                app_id: item.app_id,
                name: item.name.clone(),
                path: item.path.clone(),
                removed: false,
                freed_bytes: 0,
                removed_residuals: 0,
                error: Some(err),
            });
            continue;
        }

        summary.total_freed_bytes = summary
            .total_freed_bytes
            .saturating_add(item.binary_size_bytes);
        summary.removed_app_ids.push(item.app_id);
        summary.removed_names.push(item.name.clone());
        summary.removed_paths.push(item.path.clone());
        summary.outcomes.push(BulkUninstallItemOutcome {
            app_id: item.app_id,
            name: item.name.clone(),
            path: item.path.clone(),
            removed: true,
            freed_bytes: item.binary_size_bytes,
            removed_residuals: 0,
            error: None,
        });
    }

    residuals::apply_after_uninstall(plan, &mut summary, |path| {
        is_safe_residual_target(path)
            && std::fs::symlink_metadata(expand_home(path)).is_ok()
            && remove_item(path, use_trash).is_ok()
    });
    summary
}

/// 将多选模式下的选中应用渲染为双语 Markdown 资产清单（含去重体积统计与单元格安全转义）。
pub fn format_bulk_selection_markdown(apps: &[&AppEntry], locale: Locale) -> String {
    let ts = now_timestamp_label();
    let title = pick_for(
        locale,
        "# AppCycle 已选应用清单",
        "# AppCycle Selected Apps Inventory",
    );
    let total_size = format_size(deduped_total_bytes(apps));
    let uninstallable_count = apps.iter().filter(|a| is_app_bulk_uninstallable(a)).count();
    let arm_count = apps
        .iter()
        .filter(|a| !a.is_web_app() && a.arch == Arch::Arm64)
        .count();
    let universal_count = apps
        .iter()
        .filter(|a| !a.is_web_app() && a.arch == Arch::Universal)
        .count();
    let intel_count = apps
        .iter()
        .filter(|a| !a.is_web_app() && a.arch == Arch::Intel)
        .count();

    let mut out = format!("{title}\n\n");
    match locale {
        Locale::ZhHans => out.push_str(&format!(
            "> 生成时间：{} · 已选 {} 款应用（可卸载 {} 款）· 去重总占用 {} · 架构分布：Apple Silicon {} / Universal {} / Intel {}\n",
            ts, apps.len(), uninstallable_count, total_size, arm_count, universal_count, intel_count,
        )),
        Locale::En => out.push_str(&format!(
            "> Generated at: {} · {} selected {} ({} uninstallable) · Deduped Total {} · Arch: Apple Silicon {} / Universal {} / Intel {}\n",
            ts,
            apps.len(),
            if apps.len() == 1 { "app" } else { "apps" },
            uninstallable_count,
            total_size,
            arm_count,
            universal_count,
            intel_count,
        )),
    }

    if apps.is_empty() {
        out.push('\n');
        out.push_str(pick_for(
            locale,
            "当前未勾选任何应用。",
            "No applications are currently selected.",
        ));
        out.push('\n');
        return out;
    }

    out.push('\n');
    out.push_str(pick_for(
        locale,
        "| 名称 | 版本 | Bundle ID | 架构 | 来源 | 总大小 | 状态 | 路径 |\n",
        "| Name | Version | Bundle ID | Architecture | Source | Total Size | Status | Path |\n",
    ));
    out.push_str("| --- | --- | --- | --- | --- | --- | --- | --- |\n");

    for app in apps {
        let ver = match &app.new_version {
            Some(nv) => format!("{} → {}", app.version, nv),
            None => app.version.clone(),
        };
        let status = if !is_app_bulk_uninstallable(app) {
            pick_for(locale, "受保护", "Protected")
        } else if app.running {
            pick_for(locale, "运行中", "Running")
        } else {
            pick_for(locale, "可卸载", "Uninstallable")
        };
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            escape_markdown_cell(&app.name),
            escape_markdown_cell(&ver),
            escape_markdown_cell(&app.bundle_id),
            escape_markdown_cell(app.arch_short_label_for(locale)),
            escape_markdown_cell(app.source_label_for(locale)),
            format_size(app.total_size_bytes()),
            escape_markdown_cell(status),
            escape_markdown_cell(&app.path),
        ));
    }

    out
}

/// 生成批量卸载操作条摘要文案。
pub fn format_bulk_plan_summary(plan: &BulkUninstallPlan, loc: Locale) -> String {
    if plan.is_empty() {
        return pick_for(
            loc,
            "点击左侧列表勾选要批量清理的应用（受保护/系统应用已自动锁定）",
            "Click apps in the list to queue for batch uninstall (system & protected apps locked)",
        )
        .to_string();
    }
    let est = format_size(plan.total_bytes());
    let mut text = match loc {
        Locale::ZhHans => format!("预计释放 {est}"),
        Locale::En => format!("Est. {est} freed"),
    };
    let res_cnt = plan.total_residual_count();
    if res_cnt > 0 {
        text.push_str(&match loc {
            Locale::ZhHans => format!(" · 含 {res_cnt} 项关联残留"),
            Locale::En => format!(" · {res_cnt} related files"),
        });
    }
    let shared_cnt = plan.preserved_shared_residual_count;
    if shared_cnt > 0 {
        text.push_str(&match loc {
            Locale::ZhHans => format!(" · 自动保留 {shared_cnt} 项共享残留"),
            Locale::En => format!(" · {shared_cnt} shared preserved"),
        });
    }
    text
}

/// 生成批量卸载确认弹窗的标题、说明与确认按钮文案。
pub fn format_bulk_modal_copy(
    plan: &BulkUninstallPlan,
    use_trash: bool,
    running: bool,
    loc: Locale,
) -> (String, String, String) {
    let (n, app_sz) = (plan.items.len(), format_size(plan.total_app_bytes));
    let (res_cnt, res_sz, tot_sz) = (
        plan.total_residual_count(),
        format_size(plan.total_residual_bytes),
        format_size(plan.total_bytes()),
    );
    let title = match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("确认批量移入废纸篓（{n} 款应用）？"),
        (Locale::ZhHans, false) => format!("确认批量永久卸载（{n} 款应用）？"),
        (Locale::En, true) => format!("Move {n} Apps to Trash?"),
        (Locale::En, false) => format!("Permanently Uninstall {n} Apps?"),
    };
    let mut desc = match (loc, use_trash) {
        (Locale::ZhHans, true) => format!(
            "将把应用（{app_sz}）和 {res_cnt} 项关联残留（{res_sz}）移入废纸篓，共 {tot_sz}。"
        ),
        (Locale::ZhHans, false) => format!(
            "将永久删除应用（{app_sz}）和 {res_cnt} 项关联残留（{res_sz}），共 {tot_sz}，无法还原。"
        ),
        (Locale::En, true) => format!(
            "Move apps ({app_sz}) and related files ({res_cnt}, {res_sz}) to Trash, totaling {tot_sz}."
        ),
        (Locale::En, false) => format!(
            "Permanently delete apps ({app_sz}) and related files ({res_cnt}, {res_sz}), totaling {tot_sz}. This cannot be undone."
        ),
    };
    if plan
        .items
        .iter()
        .flat_map(|item| &item.exclusive_residuals)
        .any(|residual| residual.owner_paths.len() > 1)
    {
        desc.push_str(pick_for(
            loc,
            "共享资料仅在关联应用全部卸载后清理。",
            " Shared files are removed only if all apps using them are uninstalled.",
        ));
    }
    let confirm = if running {
        pick_for(loc, "正在卸载…", "Uninstalling…").to_string()
    } else if use_trash {
        match loc {
            Locale::ZhHans => format!("移入废纸篓 ({n})"),
            Locale::En => format!("Move to Trash ({n})"),
        }
    } else {
        match loc {
            Locale::ZhHans => format!("确认永久删除 ({n})"),
            Locale::En => format!("Delete Permanently ({n})"),
        }
    };
    (title, desc, confirm)
}

/// 生成双语批量卸载结果提示文案（完整覆盖全成功、部分失败与全失败）。
pub fn format_bulk_result_toast(
    loc: Locale,
    use_trash: bool,
    summary: &BulkUninstallSummary,
) -> String {
    let ok_cnt = summary.removed_app_ids.len();
    let fail_cnt = summary.failed_count;
    let freed = format_size(summary.total_freed_bytes);
    if ok_cnt == 0 && fail_cnt > 0 {
        let err = summary
            .outcomes
            .iter()
            .find_map(|o| o.error.as_deref())
            .unwrap_or("");
        return match loc {
            Locale::ZhHans => format!("批量卸载失败（{fail_cnt} 款未能移除）：{err}"),
            Locale::En => format!("Bulk uninstall failed ({fail_cnt} could not be removed): {err}"),
        };
    }
    if fail_cnt > 0 {
        return match (loc, use_trash) {
            (Locale::ZhHans, true) => {
                format!("已移入废纸篓 {ok_cnt} 款应用（释放 {freed}），{fail_cnt} 款失败")
            }
            (Locale::ZhHans, false) => {
                format!("已永久卸载 {ok_cnt} 款应用（释放 {freed}），{fail_cnt} 款失败")
            }
            (Locale::En, true) => {
                format!("Moved {ok_cnt} apps to Trash (freed {freed}), {fail_cnt} failed")
            }
            (Locale::En, false) => {
                format!("Permanently uninstalled {ok_cnt} apps (freed {freed}), {fail_cnt} failed")
            }
        };
    }
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("已将 {ok_cnt} 款应用及 {freed} 移入废纸篓"),
        (Locale::ZhHans, false) => format!("已永久卸载 {ok_cnt} 款应用（释放 {freed}）"),
        (Locale::En, true) => format!("Moved {ok_cnt} apps ({freed}) to Trash"),
        (Locale::En, false) => format!("Permanently uninstalled {ok_cnt} apps (freed {freed})"),
    }
}

/// 生成批量卸载历史记录的标题、详情与释放体积增量文案。
pub fn format_bulk_history_entry(
    loc: Locale,
    use_trash: bool,
    summary: &BulkUninstallSummary,
) -> (String, String, Option<String>) {
    let names = summary.removed_names.join(pick_for(loc, "、", ", "));
    let freed = format_size(summary.total_freed_bytes);
    let cnt = summary.removed_names.len();
    let title = match loc {
        Locale::ZhHans => format!("批量卸载 {cnt} 款应用（{names}）"),
        Locale::En => format!(
            "Bulk uninstalled {cnt} {} ({names})",
            if cnt == 1 { "app" } else { "apps" }
        ),
    };
    let detail = match (loc, use_trash) {
        (Locale::ZhHans, true) => format!(
            "已移入废纸篓 · 含 {} 项残留文件",
            summary.total_removed_residuals
        ),
        (Locale::ZhHans, false) => format!(
            "已永久删除 · 含 {} 项残留文件",
            summary.total_removed_residuals
        ),
        (Locale::En, true) => format!(
            "Moved to Trash · {} residuals",
            summary.total_removed_residuals
        ),
        (Locale::En, false) => format!(
            "Permanently deleted · {} residuals",
            summary.total_removed_residuals
        ),
    };
    (title, detail, Some(format!("-{freed}")))
}

#[cfg(test)]
#[path = "batch_uninstall_tests.rs"]
mod tests;
