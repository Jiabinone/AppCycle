//! Homebrew 中心、控制台、接管、自定义源与换机迁移文案（Ticket 03）。

use appcycle_core::brew_manage::BrewServiceAction;
use appcycle_core::i18n::{Locale, pick_for};

use crate::views::roadmap_state::BrewHubFilter;

// --- 发现子标签与 Homebrew 控制台 ---

pub fn tab_brew_console(loc: Locale) -> &'static str {
    pick_for(loc, "Homebrew 控制台", "Homebrew Hub")
}

pub fn toast_autoremove_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("autoremove 失败：{}", err),
        Locale::En => format!("autoremove failed: {}", err),
    }
}

pub fn toast_cleanup_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("cleanup 失败：{}", err),
        Locale::En => format!("cleanup failed: {}", err),
    }
}

pub fn busy_service(loc: Locale, action: BrewServiceAction, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在{} Homebrew 服务 {}…", action.label(), name),
        Locale::En => {
            let verb = match action {
                BrewServiceAction::Start => "Starting",
                BrewServiceAction::Stop => "Stopping",
                BrewServiceAction::Restart => "Restarting",
            };
            format!("{} Homebrew service {}…", verb, name)
        }
    }
}

pub fn toast_service_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("服务操作失败：{}", err),
        Locale::En => format!("Service action failed: {}", err),
    }
}

pub fn busy_uninstall(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在卸载 {}…", name),
        Locale::En => format!("Uninstalling {}…", name),
    }
}

pub fn toast_uninstall_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("卸载失败：{}", err),
        Locale::En => format!("Uninstall failed: {}", err),
    }
}

pub fn toast_task_busy(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "已有 Homebrew 任务正在执行，请稍候",
        "A Homebrew task is already running, please wait",
    )
}

pub fn badge_running(loc: Locale) -> &'static str {
    pick_for(loc, "运行中", "Running")
}

pub fn hub_filter_label(loc: Locale, f: BrewHubFilter) -> &'static str {
    match f {
        BrewHubFilter::Leaves => pick_for(loc, "主动安装 Formula", "Leaves"),
        BrewHubFilter::AutoDeps => pick_for(loc, "自动依赖", "Dependencies"),
        BrewHubFilter::Casks => pick_for(loc, "已装 Cask", "Casks"),
        BrewHubFilter::Services => pick_for(loc, "后台服务", "Services"),
        BrewHubFilter::Taps => pick_for(loc, "Tap 源", "Taps"),
    }
}

pub fn hub_summary_title(
    loc: Locale,
    leaves: usize,
    deps: usize,
    casks: usize,
    taps: usize,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "Homebrew 控制台 · {} 主动包 · {} 依赖 · {} Cask · {} Taps",
            leaves, deps, casks, taps
        ),
        Locale::En => format!(
            "Homebrew Hub · {} Leaves · {} Deps · {} Casks · {} Taps",
            leaves, deps, casks, taps
        ),
    }
}

pub fn hub_summary_subtitle(
    loc: Locale,
    cache_str: &str,
    cache_dir: &str,
    ar_count: usize,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "缓存占用 {}（{}）· 可自动清理孤儿依赖 {} 个",
            cache_str, cache_dir, ar_count
        ),
        Locale::En => {
            let noun = if ar_count == 1 { "orphan" } else { "orphans" };
            format!(
                "Cache {} ({}) · {} removable {}",
                cache_str, cache_dir, ar_count, noun
            )
        }
    }
}

pub fn btn_clean_orphans(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("清理孤儿依赖 ({})", count),
        Locale::En => format!("Remove Orphans ({})", count),
    }
}

pub fn btn_clean_cache(loc: Locale, cache_str: &str) -> String {
    match loc {
        Locale::ZhHans => format!("预览清理 ({})", cache_str),
        Locale::En => format!("Preview Cleanup ({})", cache_str),
    }
}

// --- Homebrew Taps 与空态 ---

pub fn busy_untap(loc: Locale, tap: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在移出 Tap {}…", tap),
        Locale::En => format!("Untapping {}…", tap),
    }
}

pub fn toast_untap_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("移出 Tap 失败：{}", err),
        Locale::En => format!("Untap failed: {}", err),
    }
}

pub fn hub_empty_msg(loc: Locale, kw: &str) -> String {
    if !kw.is_empty() {
        match loc {
            Locale::ZhHans => format!("当前分组未找到包含「{}」的条目", kw),
            Locale::En => format!("No entries matching \"{}\" in this group", kw),
        }
    } else {
        pick_for(loc, "当前分组暂无条目", "No entries in this group").to_string()
    }
}

pub fn btn_jump_group(loc: Locale, label: &str, cnt: usize) -> String {
    match loc {
        Locale::ZhHans => format!("去「{}」查看 ({})", label, cnt),
        Locale::En => format!("View in {} ({})", label, cnt),
    }
}

// --- 实时控制台抽屉 ---

pub fn progress_upgrading_tool(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在升级 {}…", name),
        Locale::En => format!("Upgrading {}…", name),
    }
}

pub fn history_upgrade_toolchain(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("升级工具链 {}", name),
        Locale::En => format!("Upgraded toolchain {}", name),
    }
}

pub fn console_count(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("最近 {} 条（倒序最新在上）", count),
        Locale::En => format!("{} recent (newest first)", count),
    }
}

pub fn btn_clear(loc: Locale) -> &'static str {
    pick_for(loc, "清空", "Clear")
}

// --- 应用接管（Adopt）弹窗与操作 ---

pub fn adopt_in_progress_pct(loc: Locale, pct: u32) -> String {
    match loc {
        Locale::ZhHans => format!("接管中 {}%", pct),
        Locale::En => format!("Adopting {}%", pct),
    }
}

pub fn btn_adopt_to_brew(loc: Locale, token: &str) -> String {
    match loc {
        Locale::ZhHans => format!("接管到 Homebrew ({})", token),
        Locale::En => format!("Adopt to Homebrew ({})", token),
    }
}

pub fn btn_stop_queue(loc: Locale, stopping: bool) -> &'static str {
    if stopping {
        pick_for(loc, "当前项后停止", "Stopping…")
    } else {
        pick_for(loc, "停止后续", "Stop Queue")
    }
}

pub fn adopt_banner_title(loc: Locale, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!(
            "发现 {} 款手动安装应用可接管到 Homebrew（已通过 Bundle ID 与 .app 双重校验）",
            total
        ),
        Locale::En => {
            let noun = if total == 1 { "app" } else { "apps" };
            format!(
                "{} manual {} can be adopted into Homebrew (verified by Bundle ID & .app)",
                total, noun
            )
        }
    }
}

pub fn adopt_banner_subtitle(loc: Locale, safe_cnt: usize) -> String {
    match loc {
        Locale::ZhHans => format!(
            "接管后可参与一键批量升级与 Brewfile 导出，用户配置与数据保留在 ~/Library 中 · 推荐接管 {} 款",
            safe_cnt
        ),
        Locale::En => format!(
            "Enables batch upgrades & Brewfile export while keeping data in ~/Library · {} recommended",
            safe_cnt
        ),
    }
}

pub fn adopt_single_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("将「{}」接管到 Homebrew？", name),
        Locale::En => format!("Adopt \"{}\" into Homebrew?", name),
    }
}

pub fn adopt_local_path(loc: Locale, path: &str, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("本机路径：{}（v{}）", path, ver),
        Locale::En => format!("Local path: {} (v{})", path, ver),
    }
}

pub fn adopt_target_cask(loc: Locale, token: &str, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("目标 Cask：{} · 远端版本 v{}", token, ver),
        Locale::En => format!("Target Cask: {} · Remote v{}", token, ver),
    }
}

pub fn adopt_homepage(loc: Locale, hp: &str) -> String {
    match loc {
        Locale::ZhHans => format!("官方主页：{}", hp),
        Locale::En => format!("Homepage: {}", hp),
    }
}

pub fn btn_adopt_confirm(loc: Locale, is_downgrade: bool, is_same_ver: bool) -> &'static str {
    if is_downgrade {
        pick_for(loc, "仍要降级接管", "Adopt Anyway")
    } else if is_same_ver {
        pick_for(loc, "无损接管", "Adopt Losslessly")
    } else {
        pick_for(loc, "确认接管", "Adopt")
    }
}

pub fn batch_adopt_selected(loc: Locale, sel: usize, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已选 {} / {} 款", sel, total),
        Locale::En => format!("Selected {} / {}", sel, total),
    }
}

pub fn btn_select_lossless(loc: Locale, cnt: usize) -> String {
    match loc {
        Locale::ZhHans => format!("仅选无损 ({})", cnt),
        Locale::En => format!("Lossless Only ({})", cnt),
    }
}

pub fn btn_select_recommended(loc: Locale, cnt: usize) -> String {
    match loc {
        Locale::ZhHans => format!("全选推荐 ({})", cnt),
        Locale::En => format!("Recommended ({})", cnt),
    }
}

pub fn adopt_tag(loc: Locale, same: bool, upgrade: bool, downgrade: bool) -> &'static str {
    if same {
        pick_for(loc, "无损接管", "Lossless")
    } else if upgrade {
        pick_for(loc, "升级接管", "Upgrade")
    } else if downgrade {
        pick_for(loc, "会降级", "Downgrade")
    } else {
        pick_for(loc, "覆盖接管", "Overwrite")
    }
}

pub fn btn_start_batch_adopt(loc: Locale, cnt: usize) -> String {
    match loc {
        Locale::ZhHans => format!("开始批量接管 ({})", cnt),
        Locale::En => format!("Start Batch Adopt ({})", cnt),
    }
}

pub fn progress_prepare_adopt(loc: Locale, token: &str) -> String {
    match loc {
        Locale::ZhHans => format!("准备接管 {}…", token),
        Locale::En => format!("Preparing to adopt {}…", token),
    }
}

pub fn toast_adopting_single(loc: Locale, name: &str, token: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在将 {} 接管到 Homebrew ({})…", name, token),
        Locale::En => format!("Adopting {} into Homebrew ({})…", name, token),
    }
}

pub fn history_adopt_single(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("接管 {} 至 Homebrew", name),
        Locale::En => format!("Adopted {} into Homebrew", name),
    }
}

pub fn toast_adopt_success(loc: Locale, name: &str, token: &str) -> String {
    match loc {
        Locale::ZhHans => format!("{} 已成功接入 Homebrew ({})！", name, token),
        Locale::En => format!("{} adopted into Homebrew ({})", name, token),
    }
}

pub fn toast_adopt_failed(loc: Locale, name: &str, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("接管 {} 失败：{}", name, err),
        Locale::En => format!("Failed to adopt {}: {}", name, err),
    }
}

pub fn progress_queued(loc: Locale, pos: usize, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("排队中（第 {}/{} 项）…", pos, total),
        Locale::En => format!("Queued ({}/{})…", pos, total),
    }
}

pub fn progress_batch_adopting(
    loc: Locale,
    name: &str,
    pos: usize,
    total: usize,
    detail: Option<&str>,
) -> String {
    match (loc, detail) {
        (Locale::ZhHans, None) => format!("正在接管 {} ({}/{})…", name, pos, total),
        (Locale::En, None) => format!("Adopting {} ({}/{})…", name, pos, total),
        (Locale::ZhHans, Some(m)) => format!("正在接管 {} ({}/{}) · {}", name, pos, total, m),
        (Locale::En, Some(m)) => format!("Adopting {} ({}/{}) · {}", name, pos, total, m),
    }
}

pub fn toast_batch_adopt_start(loc: Locale, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("开始批量接管 {} 款应用至 Homebrew…", total),
        Locale::En => {
            let noun = if total == 1 { "app" } else { "apps" };
            format!("Starting batch adopt for {} {}…", total, noun)
        }
    }
}

pub fn history_batch_adopt_title(loc: Locale, ok: usize, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("批量接管至 Homebrew ({}/{})", ok, total),
        Locale::En => format!("Batch Adopted into Homebrew ({}/{})", ok, total),
    }
}

pub fn history_batch_adopt_detail(
    loc: Locale,
    ok_names: &[String],
    fail_names: &[&str],
    cancelled: usize,
) -> String {
    let mut detail = if fail_names.is_empty() {
        match loc {
            Locale::ZhHans => format!("已接管：{}", ok_names.join("、")),
            Locale::En => format!("Adopted: {}", ok_names.join(", ")),
        }
    } else {
        match loc {
            Locale::ZhHans => format!(
                "成功 {} 款（{}）· 失败 {} 款（{}）",
                ok_names.len(),
                ok_names.join("、"),
                fail_names.len(),
                fail_names.join("、")
            ),
            Locale::En => format!(
                "{} succeeded ({}) · {} failed ({})",
                ok_names.len(),
                ok_names.join(", "),
                fail_names.len(),
                fail_names.join(", ")
            ),
        }
    };
    if cancelled > 0 {
        match loc {
            Locale::ZhHans => detail.push_str(&format!(" · 已手动跳过剩余 {} 款", cancelled)),
            Locale::En => detail.push_str(&format!(" · {} skipped", cancelled)),
        }
    }
    detail
}

pub fn toast_batch_adopt_result(
    loc: Locale,
    ok_cnt: usize,
    fail_cnt: usize,
    cancelled_cnt: usize,
    first_fail: Option<(&str, &str)>,
) -> String {
    if cancelled_cnt > 0 {
        match loc {
            Locale::ZhHans => format!(
                "已停止剩余 {} 款接管（已完成 {} 款{}）",
                cancelled_cnt,
                ok_cnt,
                if fail_cnt > 0 {
                    format!("，失败 {} 款", fail_cnt)
                } else {
                    String::new()
                }
            ),
            Locale::En => format!(
                "Stopped {} remaining ({} adopted{})",
                cancelled_cnt,
                ok_cnt,
                if fail_cnt > 0 {
                    format!(", {} failed", fail_cnt)
                } else {
                    String::new()
                }
            ),
        }
    } else if fail_cnt == 0 {
        match loc {
            Locale::ZhHans => format!("批量接管完成：全部 {} 款应用已纳入 Homebrew", ok_cnt),
            Locale::En => {
                let noun = if ok_cnt == 1 { "app" } else { "apps" };
                format!("Batch adopt complete: all {} {} adopted", ok_cnt, noun)
            }
        }
    } else if let Some((fnm, ferr)) = first_fail {
        if ok_cnt > 0 {
            match loc {
                Locale::ZhHans => format!(
                    "批量接管完成：成功 {} 款，失败 {} 款（{}：{}）",
                    ok_cnt, fail_cnt, fnm, ferr
                ),
                Locale::En => format!(
                    "Batch adopt finished: {} succeeded, {} failed ({}: {})",
                    ok_cnt, fail_cnt, fnm, ferr
                ),
            }
        } else {
            match loc {
                Locale::ZhHans => format!("批量接管失败（{}）：{}", fnm, ferr),
                Locale::En => format!("Batch adopt failed ({}): {}", fnm, ferr),
            }
        }
    } else {
        pick_for(loc, "批量接管失败", "Batch adopt failed").to_string()
    }
}

// --- 自定义源弹窗与表单 ---

pub fn toast_cs_deleted(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已删除自定义源 {}", name),
        Locale::En => format!("Deleted custom source {}", name),
    }
}

pub fn toast_cs_imported(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已成功导入 {} 条自定义源", count),
        Locale::En => {
            let noun = if count == 1 { "source" } else { "sources" };
            format!("Imported {} custom {}", count, noun)
        }
    }
}

pub fn toast_cs_exported(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已导出 {} 条自定义源到 JSON", count),
        Locale::En => {
            let noun = if count == 1 { "source" } else { "sources" };
            format!("Exported {} custom {} to JSON", count, noun)
        }
    }
}

pub fn cs_field_labels(loc: Locale) -> [(&'static str, &'static str); 5] {
    match loc {
        Locale::ZhHans => [
            ("名称 *", "例如：AppCycle"),
            ("简介", "简短描述该软件的用途"),
            ("版本", "例如：0.1.0 或 latest"),
            ("主页 / 下载链接", "https://github.com/owner/repo"),
            (
                "Homebrew Cask（可选）",
                "例如：ghostty（填写后优先 brew install --cask）",
            ),
        ],
        Locale::En => [
            ("Name *", "e.g. AppCycle"),
            ("Description", "Short description of this software"),
            ("Version", "e.g. 0.1.0 or latest"),
            ("Homepage / Download URL", "https://github.com/owner/repo"),
            (
                "Homebrew Cask (Optional)",
                "e.g. ghostty (prefers brew install --cask)",
            ),
        ],
    }
}

// --- 换机迁移弹窗与操作 ---

pub fn mig_preview_summary(
    loc: Locale,
    tap: usize,
    formula: usize,
    cask: usize,
    appstore: usize,
    manual: usize,
) -> String {
    match loc {
        Locale::ZhHans => format!(
            "Tap {} · CLI Formula {} · 桌面 Cask {} · App Store {} · 手动安装 {}",
            tap, formula, cask, appstore, manual
        ),
        Locale::En => format!(
            "Taps {} · Formulas {} · Casks {} · App Store {} · Manual {}",
            tap, formula, cask, appstore, manual
        ),
    }
}

pub fn mig_progress(loc: Locale, cur: usize, total: usize, label: &str) -> String {
    match loc {
        Locale::ZhHans => format!("进度 {}/{} · {}", cur, total, label),
        Locale::En => format!("Progress {}/{} · {}", cur, total, label),
    }
}

pub fn mig_preview_header(loc: Locale, total_lines: usize) -> String {
    if total_lines > 0 {
        match loc {
            Locale::ZhHans => format!(
                "完整 Brewfile 预览（共 {} 行，上下滚动查看全部）",
                total_lines
            ),
            Locale::En => format!(
                "Full Brewfile Preview ({} lines, scroll to view all)",
                total_lines
            ),
        }
    } else {
        pick_for(
            loc,
            "正在生成 Brewfile 预览…",
            "Generating Brewfile preview…",
        )
        .to_string()
    }
}

pub fn mig_preview_truncated(loc: Locale, n: usize) -> String {
    match loc {
        Locale::ZhHans => format!("… 预览已省略末尾 {} 行（导出与复制仍包含全部内容）", n),
        Locale::En => {
            let noun = if n == 1 { "line" } else { "lines" };
            format!(
                "… {} trailing {} omitted in preview (export & copy include all)",
                n, noun
            )
        }
    }
}

pub fn mig_import_summary(loc: Locale, total: usize, missing: usize, selected: usize) -> String {
    match loc {
        Locale::ZhHans => format!(
            "共解析 {} 项（缺失 {} 项，已选 {} 项）",
            total, missing, selected
        ),
        Locale::En => {
            let noun = if total == 1 { "item" } else { "items" };
            format!("Parsed {total} {noun} ({missing} missing, {selected} selected)")
        }
    }
}

pub fn btn_mig_run_install(loc: Locale, installing: bool, selected: usize) -> String {
    if installing {
        pick_for(loc, "批量安装中…", "Installing…").to_string()
    } else {
        match loc {
            Locale::ZhHans => format!("批量安装已选 ({} 项)", selected),
            Locale::En => format!("Install Selected ({})", selected),
        }
    }
}

pub fn toast_exported_brewfile(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已导出 Brewfile 至 {}", path),
        Locale::En => format!("Exported Brewfile to {}", path),
    }
}

pub fn toast_export_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("导出失败：{}", err),
        Locale::En => format!("Export failed: {}", err),
    }
}

pub fn toast_exported_json(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已导出 JSON 清单至 {}", path),
        Locale::En => format!("Exported JSON list to {}", path),
    }
}

pub fn toast_mig_loaded(
    loc: Locale,
    is_json: bool,
    total: usize,
    missing: usize,
    installable_missing: usize,
    sel: usize,
    skipped_tp: usize,
) -> String {
    let installed = total.saturating_sub(missing);
    if is_json {
        if installable_missing > 0 {
            let noun = if installable_missing == 1 {
                "Cask"
            } else {
                "Casks"
            };
            match loc {
                Locale::ZhHans => format!(
                    "已载入 JSON 清单，共 {total} 款，已装 {installed} 款，缺失 {missing} 款。请先核对 {installable_missing} 款推断的 Cask。"
                ),
                Locale::En => format!(
                    "Loaded JSON list ({total} total, {installed} installed, {missing} missing). Review {installable_missing} inferred {noun} before selecting."
                ),
            }
        } else {
            match loc {
                Locale::ZhHans => format!(
                    "已载入 JSON 清单（共 {} 款，本机已装 {} 款，缺失 {} 款）",
                    total, installed, missing
                ),
                Locale::En => format!(
                    "Loaded JSON list ({} total, {} installed, {} missing)",
                    total, installed, missing
                ),
            }
        }
    } else {
        let mut message = match loc {
            Locale::ZhHans => format!("已载入 Brewfile，自动勾选 {sel} 项缺失软件"),
            Locale::En => format!("Loaded Brewfile · {sel} selected automatically"),
        };
        if skipped_tp > 0 {
            let noun = if skipped_tp == 1 { "entry" } else { "entries" };
            match loc {
                Locale::ZhHans => message.push_str(&format!("，{skipped_tp} 项第三方条目未勾选")),
                Locale::En => {
                    message.push_str(&format!(" · {skipped_tp} third-party {noun} unchecked"))
                }
            }
        }
        message
    }
}

pub fn toast_import_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("导入失败：{}", err),
        Locale::En => format!("Import failed: {}", err),
    }
}

pub fn progress_mig_installing(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("正在安装 {}…", name),
        Locale::En => format!("Installing {}…", name),
    }
}

pub fn mig_install_summary(
    loc: Locale,
    stopped: bool,
    ok: usize,
    fail: usize,
    first_err: Option<&str>,
) -> String {
    let mut summary = match (loc, stopped, fail) {
        (Locale::ZhHans, true, 0) => format!("已停止导入：已完成 {} 项", ok),
        (Locale::ZhHans, true, f) => format!("已停止导入：完成 {} 项，失败 {} 项", ok, f),
        (Locale::ZhHans, false, 0) => format!("换机导入完成：成功 {} 项", ok),
        (Locale::ZhHans, false, f) => format!("换机导入完成：成功 {} 项，失败 {} 项", ok, f),
        (Locale::En, true, 0) => format!("Import stopped: {} installed", ok),
        (Locale::En, true, f) => format!("Import stopped: {} installed, {} failed", ok, f),
        (Locale::En, false, 0) => format!("Migration complete: {} installed", ok),
        (Locale::En, false, f) => format!("Migration complete: {} installed, {} failed", ok, f),
    };
    if let Some(err) = first_err {
        match loc {
            Locale::ZhHans => summary.push_str(&format!("（首条失败：{}）", err)),
            Locale::En => summary.push_str(&format!(" (first error: {})", err)),
        }
    }
    summary
}

pub fn history_mig_badge(loc: Locale, ok: usize) -> String {
    match loc {
        Locale::ZhHans => format!("+{} 项", ok),
        Locale::En => format!("+{}", ok),
    }
}

#[cfg(test)]
mod migration_copy_tests {
    use super::*;

    #[test]
    fn one_external_package_is_not_necessarily_a_tap() {
        let text = |loc| toast_mig_loaded(loc, false, 2, 2, 2, 1, 1);
        let en = text(Locale::En);
        assert!(en.contains("1 third-party") && !en.contains("taps"));
        assert!(!en.contains("1 items"));
        assert!(text(Locale::ZhHans).contains("1 项第三方"));
        assert!(mig_import_summary(Locale::En, 1, 0, 0).contains("1 item ("));
    }
}
