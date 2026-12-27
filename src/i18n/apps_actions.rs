//! 应用操作进度、批量升级、清理与快捷键录制提示文案（Ticket 02）。

use appcycle_core::i18n::{Locale, pick_for};

macro_rules! tr {
    ($name:ident, $zh:literal, $en:literal) => {
        pub fn $name(loc: Locale) -> &'static str {
            pick_for(loc, $zh, $en)
        }
    };
}

pub fn scan_complete_toast(
    loc: Locale,
    app_count: usize,
    visible_count: usize,
    ignored_count: usize,
) -> String {
    match loc {
        Locale::ZhHans => {
            if visible_count > 0 && ignored_count > 0 {
                format!(
                    "扫描完成 · {} 款应用，发现 {} 项更新（另已忽略 {} 项）",
                    app_count, visible_count, ignored_count
                )
            } else if visible_count > 0 {
                format!(
                    "扫描完成 · {} 款应用，发现 {} 项更新",
                    app_count, visible_count
                )
            } else if ignored_count > 0 {
                format!(
                    "扫描完成 · {} 款应用，暂无新更新（已忽略 {} 项）",
                    app_count, ignored_count
                )
            } else {
                format!("扫描完成 · 共 {} 款应用，已是最新", app_count)
            }
        }
        Locale::En => {
            let app_n = if app_count == 1 { "app" } else { "apps" };
            let upd_n = if visible_count == 1 {
                "update"
            } else {
                "updates"
            };
            if visible_count > 0 && ignored_count > 0 {
                format!(
                    "Scan complete · {} {}, {} {} ({} ignored)",
                    app_count, app_n, visible_count, upd_n, ignored_count
                )
            } else if visible_count > 0 {
                format!(
                    "Scan complete · {} {}, {} {} available",
                    app_count, app_n, visible_count, upd_n
                )
            } else if ignored_count > 0 {
                format!(
                    "Scan complete · {} {}, no new updates ({} ignored)",
                    app_count, app_n, ignored_count
                )
            } else {
                format!("Scan complete · {} {}, all up to date", app_count, app_n)
            }
        }
    }
}

pub fn pkg_update_history_title(loc: Locale, name: &str, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("完成更新 {} → {}", name, ver),
        Locale::En => format!("Updated {} → {}", name, ver),
    }
}

pub fn pkg_update_toast(loc: Locale, name: &str, ver: &str) -> String {
    match loc {
        Locale::ZhHans => format!("{} 已更新至 {}，列表已自动刷新", name, ver),
        Locale::En => format!("{} updated to {}, list refreshed", name, ver),
    }
}

pub fn batch_brew_queued(loc: Locale, idx_1: usize, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("排队中（第 {}/{} 项）…", idx_1, total),
        Locale::En => format!("Queued ({}/{})…", idx_1, total),
    }
}

pub fn batch_brew_first_progress(loc: Locale, name: &str, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("正在升级 {} (1/{}) · 准备执行 brew upgrade…", name, total),
        Locale::En => format!("Upgrading {} (1/{}) · Preparing brew upgrade…", name, total),
    }
}

pub fn batch_brew_start_toast(loc: Locale, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("开始批量升级 {} 项 Homebrew 软件…", total),
        Locale::En => format!(
            "Starting batch upgrade for {} Homebrew {}…",
            total,
            if total == 1 { "package" } else { "packages" }
        ),
    }
}

pub fn batch_brew_item_preparing(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("准备升级 {}…", name),
        Locale::En => format!("Preparing to upgrade {}…", name),
    }
}

pub fn batch_brew_item_upgrading(loc: Locale, name: &str, idx_1: usize, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("正在升级 {} ({}/{})…", name, idx_1, total),
        Locale::En => format!("Upgrading {} ({}/{})…", name, idx_1, total),
    }
}

pub fn batch_brew_item_progress(
    loc: Locale,
    name: &str,
    idx_1: usize,
    total: usize,
    msg: &str,
) -> String {
    match loc {
        Locale::ZhHans => format!("正在升级 {} ({}/{}) · {}", name, idx_1, total, msg),
        Locale::En => format!("Upgrading {} ({}/{}) · {}", name, idx_1, total, msg),
    }
}

pub fn batch_brew_step_done(loc: Locale, done: usize, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已完成 {}/{} 项", done, total),
        Locale::En => format!("Completed {}/{}", done, total),
    }
}

pub fn batch_brew_history_title(loc: Locale, ok: usize, total: usize) -> String {
    match loc {
        Locale::ZhHans => format!("批量升级 Homebrew ({}/{})", ok, total),
        Locale::En => format!("Batch Upgrade Homebrew ({}/{})", ok, total),
    }
}

pub fn batch_brew_history_detail(
    loc: Locale,
    succeeded: &[String],
    failed: &[(String, String)],
) -> String {
    let sep = pick_for(loc, "、", ", ");
    if failed.is_empty() {
        match loc {
            Locale::ZhHans => format!("已升级：{}", succeeded.join(sep)),
            Locale::En => format!("Upgraded: {}", succeeded.join(sep)),
        }
    } else {
        let fail_names: Vec<&str> = failed.iter().map(|(n, _)| n.as_str()).collect();
        match loc {
            Locale::ZhHans => format!(
                "成功 {} 项（{}）· 失败 {} 项（{}）",
                succeeded.len(),
                succeeded.join(sep),
                failed.len(),
                fail_names.join(sep)
            ),
            Locale::En => format!(
                "{} succeeded ({}) · {} failed ({})",
                succeeded.len(),
                succeeded.join(sep),
                failed.len(),
                fail_names.join(sep)
            ),
        }
    }
}

pub fn batch_brew_finish_toast(loc: Locale, ok_cnt: usize, failed: &[(String, String)]) -> String {
    let fail_cnt = failed.len();
    if fail_cnt == 0 {
        match loc {
            Locale::ZhHans => format!("批量升级完成：全部 {} 项 Homebrew 软件已更新", ok_cnt),
            Locale::En => format!(
                "Batch upgrade complete: {} Homebrew {} updated",
                ok_cnt,
                if ok_cnt == 1 { "package" } else { "packages" }
            ),
        }
    } else if ok_cnt > 0 {
        let (n, e) = &failed[0];
        match loc {
            Locale::ZhHans => format!(
                "批量升级完成：成功 {} 项，失败 {} 项（{}：{}）",
                ok_cnt, fail_cnt, n, e
            ),
            Locale::En => format!(
                "Batch upgrade complete: {} succeeded, {} failed ({}: {})",
                ok_cnt, fail_cnt, n, e
            ),
        }
    } else {
        let (n, e) = &failed[0];
        match loc {
            Locale::ZhHans => format!("批量升级失败（{}）：{}", n, e),
            Locale::En => format!("Batch upgrade failed ({}): {}", n, e),
        }
    }
}

// --- app_actions_clean.rs ---
tr!(
    cleanup_none_selected_toast,
    "请先勾选要清理的项目",
    "Select items to clean first"
);
tr!(
    cleanup_failed_generic_toast,
    "清理失败：请检查权限或文件是否被占用",
    "Cleanup failed: check permissions or whether files are in use"
);

pub fn cache_empty_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("{} 暂无可清理缓存", name),
        Locale::En => format!("No cleanable cache found for {}", name),
    }
}

pub fn cache_clean_history_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("清理 {} 缓存", name),
        Locale::En => format!("Cleaned {} cache", name),
    }
}

pub fn cache_clean_history_detail(loc: Locale, use_trash: bool, count: usize) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("已将 {} 个缓存目录移入废纸篓", count),
        (Locale::ZhHans, false) => format!("已永久删除 {} 个缓存目录", count),
        (Locale::En, true) => format!(
            "Moved {} cache {} to Trash",
            count,
            if count == 1 {
                "directory"
            } else {
                "directories"
            }
        ),
        (Locale::En, false) => format!(
            "Permanently deleted {} cache {}",
            count,
            if count == 1 {
                "directory"
            } else {
                "directories"
            }
        ),
    }
}

pub fn cache_clean_toast(loc: Locale, use_trash: bool, name: &str, size: &str) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("已将 {} 的 {} 缓存移入废纸篓", name, size),
        (Locale::ZhHans, false) => format!("已永久删除 {} 的 {} 缓存", name, size),
        (Locale::En, true) => format!("Moved {} of {} cache to Trash", size, name),
        (Locale::En, false) => format!("Permanently deleted {} of {} cache", size, name),
    }
}

pub fn cache_clean_failed_toast(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("未能清理 {} 缓存（可能被进程占用或无权限）", name),
        Locale::En => format!(
            "Failed to clean {} cache (in use or insufficient permissions)",
            name
        ),
    }
}

pub fn cleanup_history_title(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("深度清理 {} 项文件", count),
        Locale::En => format!(
            "Deep cleaned {} {}",
            count,
            if count == 1 { "item" } else { "items" }
        ),
    }
}

pub fn cleanup_history_detail(loc: Locale, use_trash: bool) -> String {
    if use_trash {
        pick_for(
            loc,
            "已移入废纸篓 · 可随时还原",
            "Moved to Trash · Restorable anytime",
        )
        .into()
    } else {
        pick_for(
            loc,
            "已直接永久删除 · 不可还原",
            "Permanently deleted · Cannot be undone",
        )
        .into()
    }
}

pub fn cleanup_result_toast(
    loc: Locale,
    use_trash: bool,
    freed: &str,
    skipped_running: usize,
    skipped_failed: usize,
    messaging_warn: usize,
) -> String {
    match loc {
        Locale::ZhHans => {
            let mut msg = format!(
                "{}，预计释放 {}",
                if use_trash {
                    "已移入废纸篓"
                } else {
                    "已永久删除"
                },
                freed
            );
            if skipped_running > 0 {
                msg.push_str(&format!("（已保护跳过 {} 项运行中应用）", skipped_running));
            }
            if skipped_failed > 0 {
                msg.push_str(&format!(
                    "（跳过 {} 项正在使用或无权限项目）",
                    skipped_failed
                ));
            }
            if messaging_warn > 0 {
                msg.push_str(&format!(
                    "（含 {} 项通讯缓存，建议重启对应应用）",
                    messaging_warn
                ));
            }
            msg
        }
        Locale::En => {
            let mut msg = format!(
                "{}, freed {}",
                if use_trash {
                    "Moved to Trash"
                } else {
                    "Permanently deleted"
                },
                freed
            );
            if skipped_running > 0 {
                msg.push_str(&format!(" ({} running skipped)", skipped_running));
            }
            if skipped_failed > 0 {
                msg.push_str(&format!(" ({} in use/denied skipped)", skipped_failed));
            }
            if messaging_warn > 0 {
                msg.push_str(&format!(
                    " ({} messaging cache cleaned; restart app recommended)",
                    messaging_warn
                ));
            }
            msg
        }
    }
}

pub fn cleanup_skipped_running_toast(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!(
            "已保护跳过 {} 项正在运行的应用缓存，请先退出对应应用",
            count
        ),
        Locale::En => format!(
            "Skipped {} running app {} for safety; quit the app first",
            count,
            if count == 1 { "cache" } else { "caches" }
        ),
    }
}

pub fn cleanup_skipped_unsafe_toast(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已拦截 {} 项超出安全白名单的路径", count),
        Locale::En => format!(
            "Blocked {} {} outside the safety allowlist",
            count,
            if count == 1 { "path" } else { "paths" }
        ),
    }
}

pub fn cleanup_failed_err_toast(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("清理失败：{}", err),
        Locale::En => format!("Cleanup failed: {}", err),
    }
}

pub fn smart_delete_history_title(loc: Locale, name: &str) -> String {
    match loc {
        Locale::ZhHans => format!("SmartDelete 清理 {} 残留", name),
        Locale::En => format!("SmartDelete cleaned {} residuals", name),
    }
}

pub fn smart_delete_history_detail(loc: Locale, use_trash: bool, count: usize) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("移入废纸篓 · {} 项", count),
        (Locale::ZhHans, false) => format!("永久删除 · {} 项", count),
        (Locale::En, true) => format!(
            "Moved to Trash · {} {}",
            count,
            if count == 1 { "item" } else { "items" }
        ),
        (Locale::En, false) => format!(
            "Permanently deleted · {} {}",
            count,
            if count == 1 { "item" } else { "items" }
        ),
    }
}

pub fn smart_delete_toast(loc: Locale, use_trash: bool, name: &str, size: &str) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("已移入废纸篓 {} 残留 {}", name, size),
        (Locale::ZhHans, false) => format!("已永久删除 {} 残留 {}", name, size),
        (Locale::En, true) => format!("Moved {} residuals ({}) to Trash", name, size),
        (Locale::En, false) => format!("Permanently deleted {} residuals ({})", name, size),
    }
}

// --- search_input.rs ---
tr!(
    shortcut_record_cancelled,
    "已取消快捷键录制",
    "Shortcut recording cancelled"
);

pub fn shortcut_reserved_toast(loc: Locale, key_upper: &str) -> String {
    match loc {
        Locale::ZhHans => format!("⌘{} 为系统/保留键位，请换一个键", key_upper),
        Locale::En => format!("⌘{} is reserved; choose another key", key_upper),
    }
}

pub fn shortcut_conflict_toast(loc: Locale, key_upper: &str) -> String {
    match loc {
        Locale::ZhHans => format!("⌘{} 已被其他动作占用", key_upper),
        Locale::En => format!("⌘{} is already assigned to another action", key_upper),
    }
}

pub fn shortcut_updated_toast(loc: Locale, key_upper: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已更新快捷键为 ⌘{}", key_upper),
        Locale::En => format!("Updated shortcut to ⌘{}", key_upper),
    }
}
