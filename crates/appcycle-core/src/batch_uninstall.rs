use std::collections::HashSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::cleanup::is_safe_residual_target;
use crate::fs_utils::{escape_markdown_cell, expand_home, now_timestamp_label};
use crate::i18n::{Locale, current_locale, pick_for};
use crate::models::{AppEntry, AppSource, Arch, deduped_total_bytes, format_size};
use crate::process::quit_app;
use crate::trash::{is_protected_path, remove_item};

/// 计划移除的单条独享安全残留。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkUninstallResidual {
    pub path: String,
    pub size_bytes: u64,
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
    if app.protected || app.source == AppSource::System {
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
    is_app_ext && !is_protected_path(path)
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
/// 2. 计算所有仍保留应用（含未选中或被拦截的受保护应用）引用的残留集合 `remaining_paths`，
///    凡被保留应用引用的路径均视为共享残留予以保留，防止误删同套件数据；
/// 3. 对多个选中应用之间重复出现的独享安全残留做全局去重，仅计入与清理一次。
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

    let remaining_paths: HashSet<&str> = apps
        .iter()
        .filter(|app| !target_ids.contains(&app.id))
        .flat_map(|app| app.residuals.iter().map(|r| r.path.as_str()))
        .collect();

    let mut seen_selected_residuals: HashSet<&str> = HashSet::new();
    let mut preserved_shared_paths: HashSet<&str> = HashSet::new();

    for app in apps {
        if !target_ids.contains(&app.id) {
            continue;
        }

        let mut exclusive_residuals = Vec::new();
        let mut residual_bytes = 0u64;
        let mut shared_residual_preserved_count = 0usize;

        for residual in &app.residuals {
            let path = residual.path.as_str();
            if remaining_paths.contains(path) {
                shared_residual_preserved_count += 1;
                preserved_shared_paths.insert(path);
                continue;
            }
            if !is_safe_residual_target(path) {
                continue;
            }
            if seen_selected_residuals.insert(path) {
                residual_bytes = residual_bytes.saturating_add(residual.size_bytes);
                exclusive_residuals.push(BulkUninstallResidual {
                    path: residual.path.clone(),
                    size_bytes: residual.size_bytes,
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

fn is_valid_removable_bundle_path(path_str: &str) -> bool {
    if path_str.trim().is_empty() || path_str.chars().any(|c| matches!(c, '\0' | '\r' | '\n')) {
        return false;
    }
    let path_obj = Path::new(path_str);
    let is_app_ext = path_obj
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("app"));
    is_app_ext
        && !is_protected_path(path_obj)
        && std::fs::symlink_metadata(path_obj)
            .is_ok_and(|m| m.is_dir() || m.file_type().is_symlink())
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
    let mut removed_res_paths = HashSet::new();

    for item in &plan.items {
        if !is_valid_removable_bundle_path(&item.path) {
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
                        "目标应用路径无效、不存在或受系统保护",
                        "Target app path is invalid, missing, or system-protected",
                    )
                    .to_string(),
                ),
            });
            continue;
        }

        if item.running {
            let _ = quit_app(&item.bundle_id, &item.name);
            std::thread::sleep(std::time::Duration::from_millis(350));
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

        let mut item_freed = item.binary_size_bytes;
        let mut item_removed_res = 0usize;

        for res in &item.exclusive_residuals {
            if !is_safe_residual_target(&res.path) || !removed_res_paths.insert(res.path.clone()) {
                continue;
            }
            if std::fs::symlink_metadata(expand_home(&res.path)).is_err() {
                continue;
            }
            if remove_item(&res.path, use_trash).is_ok() {
                item_freed = item_freed.saturating_add(res.size_bytes);
                item_removed_res += 1;
            }
        }

        summary.total_freed_bytes = summary.total_freed_bytes.saturating_add(item_freed);
        summary.total_removed_residuals += item_removed_res;
        summary.removed_app_ids.push(item.app_id);
        summary.removed_names.push(item.name.clone());
        summary.removed_paths.push(item.path.clone());
        summary.outcomes.push(BulkUninstallItemOutcome {
            app_id: item.app_id,
            name: item.name.clone(),
            path: item.path.clone(),
            removed: true,
            freed_bytes: item_freed,
            removed_residuals: item_removed_res,
            error: None,
        });
    }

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
            Locale::ZhHans => format!(" · 含 {res_cnt} 项独享残留"),
            Locale::En => format!(" · {res_cnt} exclusive residuals"),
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
    let desc = match (loc, use_trash) {
        (Locale::ZhHans, true) => format!(
            "将通过 macOS 废纸篓安全移除应用本体（{app_sz}）及 {res_cnt} 项独享残留（{res_sz}），预计释放 {tot_sz}（可随时从废纸篓还原）。"
        ),
        (Locale::ZhHans, false) => format!(
            "将直接永久删除应用本体（{app_sz}）及 {res_cnt} 项独享残留（{res_sz}），预计释放 {tot_sz}（无法还原）。"
        ),
        (Locale::En, true) => format!(
            "Safely moves {n} app bundles ({app_sz}) and {res_cnt} exclusive residuals ({res_sz}) to Trash — est. {tot_sz} freed (restorable anytime)."
        ),
        (Locale::En, false) => format!(
            "Permanently deletes {n} app bundles ({app_sz}) and {res_cnt} exclusive residuals ({res_sz}) — est. {tot_sz} freed (cannot be undone)."
        ),
    };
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
