//! 空间清理、项目产物清理与空间透镜文案（Ticket 04）。

use crate::i18n::{Locale, pick_for};

fn plural_en(count: usize, singular: &'static str, plural: &'static str) -> &'static str {
    if count == 1 { singular } else { plural }
}

// ── Cleanup Page ──

pub fn page_title(loc: Locale) -> &'static str {
    pick_for(loc, "深度清理", "Deep Cleanup")
}

pub fn page_subtitle_alt(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "系统开发缓存、AI/Xcode/Docker 专项清理、项目产物 Purge 与空间透视",
        "Dev caches, AI/Xcode/Docker cleanup, Project Purge, and Space Lens",
    )
}

pub fn page_subtitle_system(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "分类折叠管理开发缓存、AI/Xcode/Docker 专项、孤儿残留与项目构建产物",
        "Manage dev caches, AI/Xcode/Docker data, orphan residuals, and build artifacts by group",
    )
}

pub fn subtab_system(loc: Locale) -> &'static str {
    pick_for(loc, "系统与专项清理", "System & Specialized")
}

pub fn subtab_purge(loc: Locale) -> &'static str {
    pick_for(loc, "项目构建产物 (Purge)", "Project Purge")
}

pub fn subtab_space_lens(loc: Locale) -> &'static str {
    pick_for(loc, "空间透视 (Space Lens)", "Space Lens")
}

pub fn subtab_large_files(loc: Locale) -> &'static str {
    pick_for(loc, "大文件雷达", "Large Files")
}

pub fn subtab_apfs_snapshots(loc: Locale) -> &'static str {
    pick_for(loc, "APFS 快照", "APFS Snapshots")
}

pub fn filter_all(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("全部 ({count})"),
        Locale::En => format!("All ({count})"),
    }
}

pub fn filter_cache(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("应用缓存 ({count})"),
        Locale::En => format!("App Caches ({count})"),
    }
}

pub fn filter_orphan(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("孤儿残留 ({count})"),
        Locale::En => format!("Orphans ({count})"),
    }
}

pub fn filter_installer(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("安装包 ({count})"),
        Locale::En => format!("Installers ({count})"),
    }
}

pub fn filter_ai(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("AI 模型 ({count})"),
        Locale::En => format!("AI Models ({count})"),
    }
}

pub fn filter_xcode(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("Xcode ({count})"),
        Locale::En => format!("Xcode ({count})"),
    }
}

pub fn filter_container(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("容器 ({count})"),
        Locale::En => format!("Containers ({count})"),
    }
}

pub fn selected_reclaimable(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("已选 {count} 项可释放空间"),
        Locale::En => format!(
            "{count} {} selected to reclaim",
            plural_en(count, "item", "items")
        ),
    }
}

pub fn hidden_selected_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("含其他分类 {count} 项"),
        Locale::En => format!("+{count} in other tabs"),
    }
}

pub fn btn_select_safe_caches(loc: Locale) -> &'static str {
    pick_for(loc, "仅选安全缓存", "Safe Caches")
}

pub fn toast_selected_safe_caches(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => {
            if count > 0 {
                format!("已勾选当前视图下 {count} 项安全缓存")
            } else {
                "当前视图下暂无可自动勾选的安全缓存".into()
            }
        }
        Locale::En => {
            if count > 0 {
                format!(
                    "Selected {count} safe {} in this view",
                    plural_en(count, "cache", "caches")
                )
            } else {
                "No safe caches available to auto-select in this view".into()
            }
        }
    }
}

pub fn btn_select_visible(loc: Locale) -> &'static str {
    pick_for(loc, "全选当前", "Select Visible")
}

pub fn toast_skipped_special(loc: Locale, skipped: usize) -> String {
    match loc {
        Locale::ZhHans => {
            format!("已跳过 {skipped} 项高危专项（AI 模型/Xcode/容器），请逐项手动勾选")
        }
        Locale::En => format!(
            "Skipped {skipped} high-risk {} (AI Models/Xcode/Containers) — select manually",
            plural_en(skipped, "item", "items")
        ),
    }
}

pub fn btn_clear_selection(loc: Locale) -> &'static str {
    pick_for(loc, "清空", "Clear")
}

pub fn toast_select_items_first(loc: Locale) -> &'static str {
    pick_for(loc, "请先勾选要清理的项目", "Select items to clean first")
}

pub fn btn_run_clean(loc: Locale, use_trash: bool, count: usize) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("移入废纸篓 ({count} 项)"),
        (Locale::ZhHans, false) => format!("永久删除 ({count} 项)"),
        (Locale::En, true) => format!("Move to Trash ({count})"),
        (Locale::En, false) => format!("Delete Permanently ({count})"),
    }
}

pub fn top_apps_summary(loc: Locale, name: &str, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("最高：{name} · {size}"),
        Locale::En => format!("Largest: {name} · {size}"),
    }
}

pub fn top_apps_title(loc: Locale, expanded: bool) -> &'static str {
    if expanded {
        pick_for(
            loc,
            "空间占用 Top 5 应用（点击直达详情）",
            "Top 5 Largest Apps (Click for Details)",
        )
    } else {
        pick_for(loc, "空间占用 Top 5 应用", "Top 5 Largest Apps")
    }
}

pub fn collapse_toggle(loc: Locale, expanded: bool) -> &'static str {
    if expanded {
        pick_for(loc, "收起", "Collapse")
    } else {
        pick_for(loc, "展开", "Expand")
    }
}

pub fn empty_category(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "当前分类暂无可清理项目",
        "No cleanable items in this category",
    )
}

pub fn item_count_badge(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("{count} 项"),
        Locale::En => format!("{count} {}", plural_en(count, "item", "items")),
    }
}

pub fn group_select_toggle(loc: Locale, all_selected: bool) -> &'static str {
    if all_selected {
        pick_for(loc, "取消本组", "Deselect Group")
    } else {
        pick_for(loc, "全选本组", "Select Group")
    }
}

pub fn badge_running_protected(loc: Locale) -> &'static str {
    pick_for(loc, "运行中保护", "Running")
}

pub fn badge_messaging_cache(loc: Locale) -> &'static str {
    pick_for(loc, "通讯缓存", "Messaging")
}

pub fn toast_reveal_failed(loc: Locale, err: &str) -> String {
    match loc {
        Locale::ZhHans => format!("打开 Finder 失败：{err}"),
        Locale::En => format!("Failed to reveal in Finder: {err}"),
    }
}

pub fn btn_reveal(loc: Locale) -> &'static str {
    pick_for(loc, "定位", "Reveal")
}

// ── Cleanup Modal ──

pub fn modal_summary_parts(
    loc: Locale,
    cache_cnt: usize,
    orphan_cnt: usize,
    inst_cnt: usize,
    ai_cnt: usize,
    xcode_cnt: usize,
    container_cnt: usize,
) -> String {
    let mut parts = Vec::new();
    match loc {
        Locale::ZhHans => {
            if cache_cnt > 0 {
                parts.push(format!("缓存 {cache_cnt} 项"));
            }
            if orphan_cnt > 0 {
                parts.push(format!("孤儿残留 {orphan_cnt} 项"));
            }
            if inst_cnt > 0 {
                parts.push(format!("安装包 {inst_cnt} 项"));
            }
            if ai_cnt > 0 {
                parts.push(format!("AI 模型 {ai_cnt} 项"));
            }
            if xcode_cnt > 0 {
                parts.push(format!("Xcode/模拟器 {xcode_cnt} 项"));
            }
            if container_cnt > 0 {
                parts.push(format!("Docker/容器 {container_cnt} 项"));
            }
        }
        Locale::En => {
            if cache_cnt > 0 {
                parts.push(format!(
                    "{cache_cnt} {}",
                    plural_en(cache_cnt, "cache", "caches")
                ));
            }
            if orphan_cnt > 0 {
                parts.push(format!(
                    "{orphan_cnt} {}",
                    plural_en(orphan_cnt, "orphan", "orphans")
                ));
            }
            if inst_cnt > 0 {
                parts.push(format!(
                    "{inst_cnt} {}",
                    plural_en(inst_cnt, "installer", "installers")
                ));
            }
            if ai_cnt > 0 {
                parts.push(format!(
                    "{ai_cnt} {}",
                    plural_en(ai_cnt, "AI model", "AI models")
                ));
            }
            if xcode_cnt > 0 {
                parts.push(format!(
                    "{xcode_cnt} Xcode/Simulator {}",
                    plural_en(xcode_cnt, "item", "items")
                ));
            }
            if container_cnt > 0 {
                parts.push(format!(
                    "{container_cnt} Docker/Container {}",
                    plural_en(container_cnt, "item", "items")
                ));
            }
        }
    }
    parts.join(" · ")
}

pub fn modal_title(loc: Locale, use_trash: bool, count: usize) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("确认将 {count} 项移入废纸篓？"),
        (Locale::ZhHans, false) => format!("确认永久删除 {count} 项？"),
        (Locale::En, true) => format!(
            "Move {count} {} to Trash?",
            plural_en(count, "item", "items")
        ),
        (Locale::En, false) => format!(
            "Permanently delete {count} {}?",
            plural_en(count, "item", "items")
        ),
    }
}

pub fn modal_desc(loc: Locale, summary: &str, use_trash: bool) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => {
            format!("包含：{summary}。所有文件均通过 macOS 废纸篓移除，可随时还原。")
        }
        (Locale::ZhHans, false) => {
            format!("包含：{summary}。当前已关闭废纸篓保护，文件将被直接永久删除，无法还原！")
        }
        (Locale::En, true) => {
            format!(
                "Includes: {summary}. Files will be moved to macOS Trash and can be restored anytime."
            )
        }
        (Locale::En, false) => {
            format!(
                "Includes: {summary}. Trash protection is off — files will be permanently deleted and cannot be recovered!"
            )
        }
    }
}

pub fn modal_special_warning(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!(
            "高危专项提醒：已勾选 {count} 项 AI 本地模型 / Xcode 模拟器 / 容器数据，删除后可能需要重新下载数十 GB 镜像或丢失未提交容器卷，请先退出 Docker / OrbStack / Xcode 并确认无误！"
        ),
        Locale::En => format!(
            "High-Risk Warning: {count} AI model, Xcode Simulator, or container {} selected. Deleting may require re-downloading tens of GB or losing uncommitted container volumes. Quit Docker, OrbStack, or Xcode before proceeding!",
            plural_en(count, "item is", "items are")
        ),
    }
}

pub fn modal_protection_notice(loc: Locale, running_skip: usize, msg_cnt: usize) -> String {
    let mut parts = Vec::new();
    match loc {
        Locale::ZhHans => {
            if running_skip > 0 {
                parts.push(format!(
                    "自动保护：{running_skip} 项运行中的应用缓存将被跳过。"
                ));
            }
            if msg_cnt > 0 {
                parts.push(format!(
                    "提示：含 {msg_cnt} 项通讯缓存，建议清理后重启对应应用。"
                ));
            }
        }
        Locale::En => {
            if running_skip > 0 {
                parts.push(format!(
                    "Auto-protected: {running_skip} running app {} will be skipped.",
                    plural_en(running_skip, "cache", "caches")
                ));
            }
            if msg_cnt > 0 {
                parts.push(format!(
                    "Note: includes {msg_cnt} messaging {} — restart the app after cleaning.",
                    plural_en(msg_cnt, "cache", "caches")
                ));
            }
        }
    }
    parts.join(" ")
}

pub fn modal_overflow(loc: Locale, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("…… 另有 {count} 项已勾选内容"),
        Locale::En => format!(
            "... and {count} more selected {}",
            plural_en(count, "item", "items")
        ),
    }
}

pub fn btn_cancel(loc: Locale) -> &'static str {
    pick_for(loc, "取消", "Cancel")
}

pub fn btn_confirm_clean(loc: Locale, use_trash: bool) -> &'static str {
    if use_trash {
        pick_for(loc, "确认移入废纸篓", "Move to Trash")
    } else {
        pick_for(loc, "确认永久删除", "Delete Permanently")
    }
}

// ── Project Purge ──

pub fn purge_pick_dir_prompt(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "选择要扫描构建产物的代码根目录",
        "Choose a code root folder to scan for build artifacts",
    )
}

pub fn purge_toast_added_root(loc: Locale, path: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已添加代码目录 {path}"),
        Locale::En => format!("Added code directory {path}"),
    }
}

pub fn purge_toast_select_first(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "请先勾选要清理的构建产物目录",
        "Select build artifact directories to clean first",
    )
}

pub fn purge_history_title(loc: Locale, cleaned: usize) -> String {
    match loc {
        Locale::ZhHans => format!("项目构建产物清理 ({cleaned} 项)"),
        Locale::En => format!(
            "Project Purge ({cleaned} {})",
            plural_en(cleaned, "item", "items")
        ),
    }
}

pub fn purge_history_detail(loc: Locale, use_trash: bool, size: &str) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("移入废纸篓，共释放 {size}"),
        (Locale::ZhHans, false) => format!("永久删除，共释放 {size}"),
        (Locale::En, true) => format!("Moved to Trash, reclaimed {size}"),
        (Locale::En, false) => format!("Permanently deleted, reclaimed {size}"),
    }
}

pub fn purge_toast_cleaned(loc: Locale, cleaned: usize, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("已清理 {cleaned} 个构建目录，释放 {size}"),
        Locale::En => format!(
            "Cleaned {cleaned} build {}, reclaimed {size}",
            plural_en(cleaned, "directory", "directories")
        ),
    }
}

pub fn purge_toast_partial(
    loc: Locale,
    cleaned: usize,
    size: &str,
    err_count: usize,
    first_err: &str,
) -> String {
    match loc {
        Locale::ZhHans => {
            format!("已清理 {cleaned} 项（释放 {size}），{err_count} 项失败：{first_err}")
        }
        Locale::En => {
            format!("Cleaned {cleaned} ({size} reclaimed), {err_count} failed: {first_err}")
        }
    }
}

pub fn purge_header_title(loc: Locale, count: usize, size: &str) -> String {
    match loc {
        Locale::ZhHans => format!("Project Purge · 发现 {count} 处构建产物（共 {size}）"),
        Locale::En => format!(
            "Project Purge · {count} build {} found ({size} total)",
            plural_en(count, "artifact", "artifacts")
        ),
    }
}

pub fn purge_header_desc(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "精准识别 target / node_modules / .venv / .next / .gradle / Pods / dist / build（仅含项目标记文件防误删）",
        "Detects target, node_modules, .venv, .next, .gradle, Pods, dist, and build (verified by project markers)",
    )
}

pub fn purge_btn_scan(loc: Locale, loading: bool) -> &'static str {
    if loading {
        pick_for(loc, "扫描中…", "Scanning…")
    } else {
        pick_for(loc, "扫描项目产物", "Scan Projects")
    }
}

pub fn purge_btn_clean(
    loc: Locale,
    cleaning: bool,
    use_trash: bool,
    count: usize,
    size: &str,
) -> String {
    if cleaning {
        return pick_for(loc, "清理中…", "Cleaning…").to_string();
    }
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("移入废纸篓 ({count} · {size})"),
        (Locale::ZhHans, false) => format!("永久删除 ({count} · {size})"),
        (Locale::En, true) => format!("Move to Trash ({count} · {size})"),
        (Locale::En, false) => format!("Delete Permanently ({count} · {size})"),
    }
}

pub fn purge_roots_label(loc: Locale) -> &'static str {
    pick_for(loc, "扫描目录：", "Scan roots:")
}

pub fn purge_btn_add_root(loc: Locale) -> &'static str {
    pick_for(loc, "+ 添加代码目录", "+ Add Folder")
}

pub fn purge_day_pill(loc: Locale, days: u32) -> &'static str {
    match days {
        0 => pick_for(loc, "全部项目", "All Projects"),
        7 => pick_for(loc, "静置 ≥7天", "Idle ≥7d"),
        14 => pick_for(loc, "静置 ≥14天", "Idle ≥14d"),
        _ => pick_for(loc, "静置 ≥30天", "Idle ≥30d"),
    }
}

pub fn purge_loading(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "正在并发统计代码目录中的构建产物真实磁盘占用…",
        "Calculating actual disk usage of build artifacts across code directories…",
    )
}

pub fn purge_empty(loc: Locale, scanned_once: bool) -> &'static str {
    if scanned_once {
        pick_for(
            loc,
            "当前筛选条件下未发现可清理的大型项目构建产物（可尝试切到「全部项目」或添加代码目录）。",
            "No large build artifacts match the current filter. Try switching to All Projects or adding a code folder.",
        )
    } else {
        pick_for(
            loc,
            "点击右上角「扫描项目产物」开始排查 node_modules / target / .venv 等构建黑洞。",
            "Click \"Scan Projects\" above to find heavy node_modules, target, .venv, and other build folders.",
        )
    }
}

pub fn toast_revealed_in_finder(loc: Locale) -> &'static str {
    pick_for(loc, "已在 Finder 中显示", "Revealed in Finder")
}

// ── Space Lens ──

pub fn space_history_title(loc: Locale) -> &'static str {
    pick_for(loc, "空间透视清理", "Space Lens Cleanup")
}

pub fn space_toast_deleted(loc: Locale, use_trash: bool, path: &str, size: &str) -> String {
    match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("已移入废纸篓 {path}（释放 {size}）"),
        (Locale::ZhHans, false) => format!("已永久删除 {path}（释放 {size}）"),
        (Locale::En, true) => format!("Moved {path} to Trash ({size} reclaimed)"),
        (Locale::En, false) => format!("Permanently deleted {path} ({size} reclaimed)"),
    }
}

pub fn space_btn_refresh(loc: Locale, loading: bool) -> &'static str {
    if loading {
        pick_for(loc, "分析中…", "Analyzing…")
    } else {
        pick_for(loc, "重新分析", "Re-analyze")
    }
}

pub fn space_total_summary(loc: Locale, size: &str, count: usize) -> String {
    match loc {
        Locale::ZhHans => format!("当前目录总计：{size}（{count} 项）"),
        Locale::En => format!(
            "Folder total: {size} ({count} {})",
            plural_en(count, "item", "items")
        ),
    }
}

pub fn space_loading(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "正在并行计算目录真实物理空间占比…",
        "Calculating physical disk usage across directories…",
    )
}

pub fn space_badge_protected(loc: Locale) -> &'static str {
    pick_for(loc, "系统保护", "Protected")
}

pub fn space_btn_delete(loc: Locale, use_trash: bool) -> &'static str {
    if use_trash {
        pick_for(loc, "移入废纸篓", "Trash")
    } else {
        pick_for(loc, "永久删除", "Delete")
    }
}

pub fn space_empty_hint(loc: Locale) -> &'static str {
    pick_for(
        loc,
        "点击上方任意目录胶囊开始空间透视分析，点击色块或文件夹可逐层下钻。",
        "Choose a folder preset above to analyze disk usage. Click any block or folder to drill down.",
    )
}

pub fn confirm_purge_clean(
    loc: Locale,
    count: usize,
    size: &str,
    use_trash: bool,
) -> (String, String, &'static str, bool) {
    let title = match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("确认将 {count} 处项目构建产物移入废纸篓？"),
        (Locale::ZhHans, false) => format!("确认永久删除 {count} 处项目构建产物？"),
        (Locale::En, true) => format!(
            "Move {count} build {} to Trash?",
            plural_en(count, "artifact", "artifacts")
        ),
        (Locale::En, false) => format!(
            "Permanently delete {count} build {}?",
            plural_en(count, "artifact", "artifacts")
        ),
    };
    let desc = match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("预计释放 {size}。清理后可从废纸篓还原或随时重新构建。"),
        (Locale::ZhHans, false) => {
            format!("预计释放 {size}。当前处于永久删除模式，目录树将被直接不可逆移除！")
        }
        (Locale::En, true) => format!(
            "Estimated space to reclaim: {size}. You can restore from Trash or rebuild anytime."
        ),
        (Locale::En, false) => format!(
            "Estimated space to reclaim: {size}. Permanent deletion is enabled — folders will be irreversibly removed!"
        ),
    };
    (title, desc, btn_confirm_clean(loc, use_trash), !use_trash)
}

pub fn confirm_space_delete(
    loc: Locale,
    path: &str,
    size: &str,
    use_trash: bool,
) -> (String, String, &'static str, bool) {
    let title = if use_trash {
        pick_for(
            loc,
            "确认将此目录/文件移入废纸篓？",
            "Move this item to Trash?",
        )
        .to_string()
    } else {
        pick_for(
            loc,
            "确认永久删除此目录/文件？",
            "Permanently delete this item?",
        )
        .to_string()
    };
    let desc = match (loc, use_trash) {
        (Locale::ZhHans, true) => format!("目标：{path}（占用 {size}）。可通过废纸篓还原。"),
        (Locale::ZhHans, false) => {
            format!("目标：{path}（占用 {size}）。当前处于永久删除模式，操作不可撤销！")
        }
        (Locale::En, true) => format!("Target: {path} ({size}). Can be restored from Trash."),
        (Locale::En, false) => format!(
            "Target: {path} ({size}). Permanent deletion is enabled — this cannot be undone!"
        ),
    };
    (title, desc, btn_confirm_clean(loc, use_trash), true)
}
