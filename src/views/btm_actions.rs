use std::collections::BTreeMap;
use std::path::PathBuf;

use appcycle_core::HistoryKind;
use appcycle_core::admin_session::{admin_session_remaining_secs, session_reset_btm};
use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::fs_utils::shorten_home;
use appcycle_core::security_profile::btm_report::{
    BtmCleanableZombie, collect_cleanable_user_zombies, export_btm_audit_json_to_downloads,
    format_btm_audit_markdown, summarize_btm_entries,
};
use appcycle_core::security_profile::{BtmEntry, scan_btm_entries_via_session};
use appcycle_core::startup::{remove_startup_item, scan_startup_items, toggle_startup_item};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for, startup as i18n};
use crate::views::roadmap_state::BtmFilter;

pub(crate) fn format_btm_scope_label(filter: BtmFilter, query: &str, loc: Locale) -> String {
    let base = match (filter, loc) {
        (BtmFilter::All, Locale::ZhHans) => "全部",
        (BtmFilter::Allowed, Locale::ZhHans) => "已允许后台",
        (BtmFilter::Disabled, Locale::ZhHans) => "未启用",
        (BtmFilter::Zombies, Locale::ZhHans) => "僵尸残留",
        (BtmFilter::All, Locale::En) => "All",
        (BtmFilter::Allowed, Locale::En) => "Allowed",
        (BtmFilter::Disabled, Locale::En) => "Disabled",
        (BtmFilter::Zombies, Locale::En) => "Zombies",
    };
    let trimmed = query.trim();
    if trimmed.is_empty() {
        base.to_string()
    } else {
        match loc {
            Locale::ZhHans => format!("{base} · 搜索「{trimmed}」"),
            Locale::En => format!("{base} · Search \"{trimmed}\""),
        }
    }
}

pub(crate) struct BtmGroup {
    pub(crate) key: String,
    pub(crate) title: String,
    pub(crate) host_app_id: Option<usize>,
    pub(crate) host_icon: Option<PathBuf>,
    pub(crate) fallback_text: String,
    pub(crate) fallback_color: u32,
    pub(crate) allowed_count: usize,
    pub(crate) zombie_count: usize,
    pub(crate) items: Vec<BtmEntry>,
}

pub(crate) fn btm_fallback_icon(name: &str, is_zombie: bool, is_enabled: bool) -> (String, u32) {
    let color = if is_zombie {
        0xdc2626
    } else if is_enabled {
        0x059669
    } else {
        0x475569
    };
    let mut chars = name
        .chars()
        .filter(|c| c.is_alphanumeric() || !c.is_ascii());
    let text = match (chars.next(), chars.next()) {
        (Some(a), Some(b)) if a.is_ascii() && b.is_ascii() => {
            format!("{}{}", a.to_ascii_uppercase(), b.to_ascii_uppercase())
        }
        (Some(a), _) => a.to_uppercase().to_string(),
        _ => "BT".into(),
    };
    (text, color)
}

impl AppCycleView {
    pub(crate) fn execute_btm_toggle_launchd(
        &mut self,
        path: String,
        label: String,
        enable: bool,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.btm_busy {
            return;
        }
        let apps = self.apps.clone();
        self.roadmap.btm_busy = true;
        cx.notify();

        let path_bg = path.clone();
        let label_bg = label.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    toggle_startup_item(&path_bg, &label_bg, enable)?;
                    let fresh_startups = scan_startup_items();
                    // 仅在 5 分钟管理员会话活跃时自动重扫 BTM，避免操作用户级 Agent 后强弹密码框或吞掉成功结果
                    let fresh_btm = if admin_session_remaining_secs().is_some() {
                        scan_btm_entries_via_session(&apps, &fresh_startups).ok()
                    } else {
                        None
                    };
                    Ok::<(Vec<appcycle_core::StartupItem>, Option<Vec<BtmEntry>>), String>((
                        fresh_startups,
                        fresh_btm,
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.btm_busy = false;
                match res {
                    Ok((fresh_startups, fresh_btm_opt)) => {
                        let loc = current_locale();
                        view.startup_items = fresh_startups;
                        let synced = fresh_btm_opt.is_some();
                        if let Some(fresh_btm) = fresh_btm_opt {
                            view.roadmap.btm_entries = fresh_btm;
                            view.roadmap.btm_scanned_once = true;
                        } else {
                            for item in &mut view.roadmap.btm_entries {
                                if item.linked_startup_path.as_deref() == Some(path.as_str()) {
                                    item.linked_startup_enabled = Some(enable);
                                }
                            }
                        }
                        view.set_toast(i18n::btm_toast_toggled(loc, enable, &label, synced), cx);
                        view.push_history(
                            HistoryKind::Config,
                            i18n::btm_history_toggle_title(loc, enable, &label),
                            i18n::btm_history_toggle_detail(loc, &path),
                            None,
                        );
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn execute_btm_remove_launchd(
        &mut self,
        name: String,
        path: String,
        label: String,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.btm_busy {
            return;
        }
        let use_trash = self.settings.use_trash;
        let apps = self.apps.clone();
        self.roadmap.btm_busy = true;
        cx.notify();

        let path_bg = path.clone();
        let label_bg = label.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    remove_startup_item(&path_bg, &label_bg, use_trash)?;
                    let fresh_startups = scan_startup_items();
                    let fresh_btm = if admin_session_remaining_secs().is_some() {
                        scan_btm_entries_via_session(&apps, &fresh_startups).ok()
                    } else {
                        None
                    };
                    Ok::<(Vec<appcycle_core::StartupItem>, Option<Vec<BtmEntry>>), String>((
                        fresh_startups,
                        fresh_btm,
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.btm_busy = false;
                match res {
                    Ok((fresh_startups, fresh_btm_opt)) => {
                        let loc = current_locale();
                        view.startup_items = fresh_startups;
                        let synced = fresh_btm_opt.is_some();
                        if let Some(fresh_btm) = fresh_btm_opt {
                            view.roadmap.btm_entries = fresh_btm;
                            view.roadmap.btm_scanned_once = true;
                        } else {
                            for item in &mut view.roadmap.btm_entries {
                                if item.linked_startup_path.as_deref() == Some(path.as_str()) {
                                    item.linked_startup_path = None;
                                    item.linked_launchd = None;
                                    item.linked_startup_enabled = None;
                                }
                            }
                        }
                        view.set_toast(i18n::btm_toast_removed(loc, &name, synced), cx);
                        view.push_history(
                            HistoryKind::Clean,
                            i18n::btm_history_remove_title(loc, &name),
                            i18n::btm_history_remove_detail(loc, &path),
                            None,
                        );
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn execute_btm_reset(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.btm_busy {
            return;
        }
        let apps = self.apps.clone();
        self.roadmap.btm_busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    session_reset_btm()?;
                    let fresh_startups = scan_startup_items();
                    let fresh_btm_res = scan_btm_entries_via_session(&apps, &fresh_startups);
                    Ok::<
                        (
                            Vec<appcycle_core::StartupItem>,
                            Result<Vec<BtmEntry>, String>,
                        ),
                        String,
                    >((fresh_startups, fresh_btm_res))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.btm_busy = false;
                match res {
                    Ok((fresh_startups, fresh_btm_res)) => {
                        let loc = current_locale();
                        view.startup_items = fresh_startups;
                        view.push_history(
                            HistoryKind::Clean,
                            pick_for(
                                loc,
                                "重置 macOS BTM 后台许可数据库",
                                "Reset macOS BTM Database",
                            )
                            .into(),
                            pick_for(
                                loc,
                                "已执行 sfltool resetbtm 清理幽灵残留记录",
                                "Ran sfltool resetbtm to clear ghost background entries",
                            )
                            .into(),
                            None,
                        );
                        match fresh_btm_res {
                            Ok(fresh) => {
                                view.roadmap.btm_entries = fresh;
                                view.roadmap.btm_scanned_once = true;
                                view.set_toast(
                                    pick_for(
                                        loc,
                                        "已重置 BTM 数据库（建议稍后重启 Mac 使登录项完全重建）",
                                        "BTM database reset (restart your Mac to fully rebuild login items)",
                                    ),
                                    cx,
                                );
                            }
                            Err(err) => {
                                view.set_toast(i18n::btm_toast_reset_rescan_err(loc, &err), cx);
                            }
                        }
                    }
                    Err(e) => view.set_toast(e, cx),
                }
            });
        })
        .detach();
    }

    pub(crate) fn find_btm_host_app(&self, e: &BtmEntry) -> Option<(usize, Option<PathBuf>)> {
        if let Some(ref bid) = e.host_bundle_id
            && let Some(app) = self
                .apps
                .iter()
                .find(|a| a.bundle_id.eq_ignore_ascii_case(bid))
        {
            return Some((app.id, app.icon_png_path.clone()));
        }
        if let Some(ref host_name) = e.host_app
            && let Some(app) = self
                .apps
                .iter()
                .find(|a| a.name.eq_ignore_ascii_case(host_name))
        {
            return Some((app.id, app.icon_png_path.clone()));
        }
        None
    }

    pub(crate) fn build_btm_groups(&self, items: &[BtmEntry]) -> Vec<BtmGroup> {
        let mut map: BTreeMap<String, Vec<BtmEntry>> = BTreeMap::new();
        for item in items {
            let key = item
                .host_app
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    let dev = item.developer_name.trim();
                    if !dev.is_empty() {
                        Some(dev.to_string())
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| "__other__".into());
            map.entry(key).or_default().push(item.clone());
        }

        let mut groups: Vec<BtmGroup> = map
            .into_iter()
            .map(|(key, group_items)| {
                let is_other = key == "__other__";
                let title = if is_other {
                    pick_for(
                        current_locale(),
                        "其他与未归属后台项",
                        "Other & Unassigned Items",
                    )
                    .into()
                } else {
                    key.clone()
                };
                let host_info = group_items.iter().find_map(|e| self.find_btm_host_app(e));
                let host_app_id = host_info.as_ref().map(|(id, _)| *id);
                let host_icon = host_info
                    .and_then(|(_, icon)| icon)
                    .or_else(|| group_items.iter().find_map(|e| e.icon_png_path.clone()));
                let allowed_count = group_items.iter().filter(|e| e.is_enabled).count();
                let zombie_count = group_items.iter().filter(|e| e.is_zombie).count();
                let (fallback_text, fallback_color) =
                    btm_fallback_icon(&title, zombie_count > 0, allowed_count > 0);
                BtmGroup {
                    key,
                    title,
                    host_app_id,
                    host_icon,
                    fallback_text,
                    fallback_color,
                    allowed_count,
                    zombie_count,
                    items: group_items,
                }
            })
            .collect();

        groups.sort_by(|a, b| {
            let a_other = a.key == "__other__";
            let b_other = b.key == "__other__";
            b.zombie_count
                .cmp(&a.zombie_count)
                .then_with(|| a_other.cmp(&b_other))
                .then_with(|| (b.allowed_count > 0).cmp(&(a.allowed_count > 0)))
                .then_with(|| b.items.len().cmp(&a.items.len()))
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
        groups
    }

    pub(crate) fn copy_btm_audit_markdown(
        &mut self,
        filtered: Vec<BtmEntry>,
        scope_label: String,
        cx: &mut Context<Self>,
    ) {
        if filtered.is_empty() {
            return;
        }
        let loc = current_locale();
        let count = filtered.len();
        let md = format_btm_audit_markdown(&filtered, &scope_label, loc);
        match copy_text_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                match loc {
                    Locale::ZhHans => {
                        format!("已复制 {count} 条 BTM 审计报告 (Markdown) 到剪贴板")
                    }
                    Locale::En => format!("Copied {count} BTM entries (Markdown) to clipboard"),
                },
                cx,
            ),
            Err(err) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("复制 BTM 审计报告失败：{err}"),
                    Locale::En => format!("Failed to copy BTM audit report: {err}"),
                },
                cx,
            ),
        }
    }

    pub(crate) fn export_btm_audit_json(
        &mut self,
        filtered: Vec<BtmEntry>,
        scope_label: String,
        cx: &mut Context<Self>,
    ) {
        if filtered.is_empty() {
            return;
        }
        let loc = current_locale();
        let count = filtered.len();
        cx.spawn(async move |this, cx| {
            let scope_bg = scope_label.clone();
            let res = cx
                .background_executor()
                .spawn(async move { export_btm_audit_json_to_downloads(&filtered, &scope_bg, loc) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let cur_loc = current_locale();
                match res {
                    Ok(path) => {
                        let short = shorten_home(&path);
                        let title = pick_for(
                            cur_loc,
                            "导出 macOS BTM 后台任务审计 JSON",
                            "Export macOS BTM Audit JSON",
                        )
                        .to_string();
                        let detail = match cur_loc {
                            Locale::ZhHans => format!("{count} 条记录（{scope_label}）-> {short}"),
                            Locale::En => format!("{count} entries ({scope_label}) -> {short}"),
                        };
                        view.push_history(HistoryKind::Config, title, detail, None);
                        view.set_toast(
                            match cur_loc {
                                Locale::ZhHans => format!("已导出 BTM 审计 JSON 至 {short}"),
                                Locale::En => format!("Exported BTM audit JSON to {short}"),
                            },
                            cx,
                        );
                    }
                    Err(err) => view.set_toast(
                        match cur_loc {
                            Locale::ZhHans => format!("导出 BTM 审计 JSON 失败：{err}"),
                            Locale::En => format!("Failed to export BTM audit JSON: {err}"),
                        },
                        cx,
                    ),
                }
            });
        })
        .detach();
    }

    pub(crate) fn execute_clean_user_btm_zombies(&mut self, cx: &mut Context<Self>) {
        if self.roadmap.btm_busy {
            return;
        }
        let targets = collect_cleanable_user_zombies(&self.roadmap.btm_entries);
        if targets.is_empty() {
            return;
        }
        let priv_before = summarize_btm_entries(&self.roadmap.btm_entries).privileged_zombie_count;
        let use_trash = self.settings.use_trash;
        let apps = self.apps.clone();
        self.roadmap.btm_busy = true;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let mut removed: Vec<BtmCleanableZombie> = Vec::new();
                    let mut errors: Vec<String> = Vec::new();
                    for target in targets {
                        match remove_startup_item(&target.plist_path, &target.label, use_trash) {
                            Ok(()) => removed.push(target),
                            Err(err) => errors.push(format!("{}: {err}", target.name)),
                        }
                    }
                    if removed.is_empty() {
                        return (removed, errors, None, None);
                    }
                    let fresh_startups = scan_startup_items();
                    let fresh_btm = if admin_session_remaining_secs().is_some() {
                        scan_btm_entries_via_session(&apps, &fresh_startups).ok()
                    } else {
                        None
                    };
                    (removed, errors, Some(fresh_startups), fresh_btm)
                })
                .await;

            let _ = this.update(cx, |view, cx| {
                view.roadmap.btm_busy = false;
                let (removed, errors, fresh_startups_opt, fresh_btm_opt) = outcome;
                let loc = current_locale();
                if let Some(fresh_startups) = fresh_startups_opt {
                    view.startup_items = fresh_startups;
                }
                let synced = fresh_btm_opt.is_some();
                if let Some(fresh_btm) = fresh_btm_opt {
                    view.roadmap.btm_entries = fresh_btm;
                    view.roadmap.btm_scanned_once = true;
                } else if !removed.is_empty() {
                    for item in &mut view.roadmap.btm_entries {
                        let matched = item.linked_startup_path.as_deref().is_some_and(|p| {
                            removed.iter().any(|r| r.plist_path == p)
                        });
                        if matched {
                            item.linked_startup_path = None;
                            item.linked_launchd = None;
                            item.linked_startup_enabled = None;
                        }
                    }
                }

                let cleaned_n = removed.len();
                let failed_n = errors.len();
                if cleaned_n > 0 {
                    let priv_remaining = if synced {
                        summarize_btm_entries(&view.roadmap.btm_entries).privileged_zombie_count
                    } else {
                        priv_before
                    };
                    let labels: Vec<&str> = removed.iter().map(|r| r.label.as_str()).collect();
                    let title = match loc {
                        Locale::ZhHans => {
                            format!("批量清理 {cleaned_n} 项 BTM 用户级僵尸配置")
                        }
                        Locale::En => {
                            format!("Batch cleaned {cleaned_n} user-level BTM zombie config(s)")
                        }
                    };
                    let detail = labels.join(", ");
                    view.push_history(HistoryKind::Clean, title, detail, None);

                    let msg = match (loc, failed_n > 0, priv_remaining > 0) {
                        (Locale::ZhHans, true, _) => format!(
                            "已清理 {cleaned_n} 项用户级僵尸项，{failed_n} 项失败（{}）",
                            errors.first().map(String::as_str).unwrap_or("")
                        ),
                        (Locale::En, true, _) => format!(
                            "Cleaned {cleaned_n} user-level zombie(s), {failed_n} failed ({})",
                            errors.first().map(String::as_str).unwrap_or("")
                        ),
                        (Locale::ZhHans, false, true) => format!(
                            "已清理 {cleaned_n} 项用户级僵尸项；另有 {priv_remaining} 项系统级/受保护僵尸项需逐项处理或使用「重置 BTM」"
                        ),
                        (Locale::En, false, true) => format!(
                            "Cleaned {cleaned_n} user-level zombie(s); {priv_remaining} system/protected zombie(s) require per-item action or Reset BTM"
                        ),
                        (Locale::ZhHans, false, false) => {
                            if synced {
                                format!("已清理 {cleaned_n} 项用户级僵尸后台配置")
                            } else {
                                format!(
                                    "已清理 {cleaned_n} 项用户级僵尸后台配置（点「刷新 BTM」可同步最新系统库）"
                                )
                            }
                        }
                        (Locale::En, false, false) => {
                            if synced {
                                format!("Cleaned {cleaned_n} user-level zombie background config(s)")
                            } else {
                                format!(
                                    "Cleaned {cleaned_n} user-level zombie background config(s) (click Refresh BTM to sync)"
                                )
                            }
                        }
                    };
                    view.set_toast(msg, cx);
                } else if let Some(first_err) = errors.first() {
                    let msg = match loc {
                        Locale::ZhHans => format!("清理用户级僵尸项失败：{first_err}"),
                        Locale::En => format!("Failed to clean user-level zombies: {first_err}"),
                    };
                    view.set_toast(msg, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn render_btm_audit_toolbar_buttons(
        &self,
        filtered: &[BtmEntry],
        scope_label: String,
        cleanable_zombie_count: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let has_items = !filtered.is_empty();
        let busy = self.roadmap.btm_busy;
        let filtered_owned: Vec<BtmEntry> = filtered.to_vec();
        let filtered_for_json = filtered_owned.clone();
        let scope_for_json = scope_label.clone();

        div()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .when(cleanable_zombie_count > 0, |d| {
                let clean_label = match loc {
                    Locale::ZhHans => format!("清理僵尸 ({cleanable_zombie_count})"),
                    Locale::En => format!("Clean Zombies ({cleanable_zombie_count})"),
                };
                d.child(
                    div()
                        .id("btn-btm-clean-zombies")
                        .flex_shrink_0()
                        .whitespace_nowrap()
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(8.0))
                        .bg(p.warning_soft)
                        .border_1()
                        .border_color(p.warning)
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.warning)
                        .when(busy, |b| b.opacity(0.55))
                        .when(!busy, |b| {
                            b.cursor_pointer()
                                .hover(|s| s.bg(p.warning).text_color(gpui::rgb(0x111216)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.execute_clean_user_btm_zombies(cx);
                                }))
                        })
                        .child(clean_label),
                )
            })
            .child(
                div()
                    .id("btn-btm-copy-audit")
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(8.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if has_items { p.border_strong } else { p.border })
                    .text_size(px(11.0))
                    .text_color(if has_items {
                        p.text_muted
                    } else {
                        p.text_subtle
                    })
                    .when(!has_items, |d| d.opacity(0.45))
                    .when(has_items, |d| {
                        d.cursor_pointer()
                            .hover(|s| {
                                s.bg(p.surface_hover)
                                    .border_color(p.accent)
                                    .text_color(p.text)
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.copy_btm_audit_markdown(
                                    filtered_owned.clone(),
                                    scope_label.clone(),
                                    cx,
                                );
                            }))
                    })
                    .child(pick_for(loc, "复制审计", "Copy Audit")),
            )
            .child(
                div()
                    .id("btn-btm-export-json")
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(8.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if has_items { p.border_strong } else { p.border })
                    .text_size(px(11.0))
                    .text_color(if has_items {
                        p.text_muted
                    } else {
                        p.text_subtle
                    })
                    .when(!has_items, |d| d.opacity(0.45))
                    .when(has_items, |d| {
                        d.cursor_pointer()
                            .hover(|s| {
                                s.bg(p.surface_hover)
                                    .border_color(p.accent)
                                    .text_color(p.text)
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.export_btm_audit_json(
                                    filtered_for_json.clone(),
                                    scope_for_json.clone(),
                                    cx,
                                );
                            }))
                    })
                    .child(pick_for(loc, "导出 JSON", "Export JSON")),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_btm_scope_label_handles_filters_and_search_bilingually() {
        assert_eq!(
            format_btm_scope_label(BtmFilter::All, "", Locale::ZhHans),
            "全部"
        );
        assert_eq!(
            format_btm_scope_label(BtmFilter::Allowed, "  ", Locale::En),
            "Allowed"
        );
        assert_eq!(
            format_btm_scope_label(BtmFilter::Disabled, "adobe", Locale::ZhHans),
            "未启用 · 搜索「adobe」"
        );
        assert_eq!(
            format_btm_scope_label(BtmFilter::Zombies, "  helper  ", Locale::En),
            "Zombies · Search \"helper\""
        );
    }
}
