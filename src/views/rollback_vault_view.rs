#[path = "rollback_vault_view/reset_backups.rs"]
mod reset_backups;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use appcycle_core::fs_utils::{VolumeSpace, root_volume_space, shorten_home};
use appcycle_core::i18n_refresh::relocalize_timestamp_label;
use appcycle_core::rollback::{
    RollbackPruneReport, RollbackSnapshot, delete_rollback_snapshot, is_orphan_rollback,
    list_all_rollbacks, prune_rollback_snapshots, restore_rollback_snapshot,
    summarize_rollback_vault,
};
use appcycle_core::{AppEntry, HistoryKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    Stateful, StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::startup::rollback_plan_changed;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};
use crate::views::roadmap_state::{PendingRoadmapConfirm, RollbackPruneSelection};

fn txt(s: impl Into<String>, sz: f32, c: Rgba) -> Div {
    div().text_size(px(sz)).text_color(c).child(s.into())
}

fn hstack(g: f32) -> Div {
    div().flex().items_center().gap(px(g))
}

fn vstack(g: f32) -> Div {
    div().flex().flex_col().gap(px(g))
}

fn snap_word(n: usize) -> &'static str {
    if n == 1 { "snapshot" } else { "snapshots" }
}

fn vault_inventory(apps: &[AppEntry], scanning: bool) -> HashSet<String> {
    if scanning {
        return HashSet::new();
    }
    apps.iter()
        .map(|a| a.bundle_id.trim().to_ascii_lowercase())
        .filter(|id| !id.is_empty())
        .collect()
}

fn inventory_hint(loc: Locale, scanning: bool) -> &'static str {
    if scanning {
        pick_for(loc, "正在扫描应用…", "Scanning apps…")
    } else {
        pick_for(loc, "请先扫描应用", "Scan apps first")
    }
}

pub(crate) fn sync_cached_rollbacks_map(
    cache: &mut HashMap<String, Vec<RollbackSnapshot>>,
    fresh: &[RollbackSnapshot],
) {
    let mut grouped: HashMap<String, Vec<RollbackSnapshot>> = HashMap::new();
    for snap in fresh {
        grouped
            .entry(snap.bundle_id.trim().to_ascii_lowercase())
            .or_default()
            .push(snap.clone());
    }
    for list in grouped.values_mut() {
        list.sort_by_key(|s| Reverse(s.created_ts));
    }
    for (bundle_id, entry_list) in cache.iter_mut() {
        let key = bundle_id.trim().to_ascii_lowercase();
        *entry_list = grouped.get(&key).cloned().unwrap_or_default();
    }
}

pub(crate) fn sorted_snapshots_desc(snapshots: &[RollbackSnapshot]) -> Vec<RollbackSnapshot> {
    let mut out = snapshots.to_vec();
    out.sort_by(|a, b| {
        Reverse(a.created_ts)
            .cmp(&Reverse(b.created_ts))
            .then_with(|| b.id.cmp(&a.id))
    });
    out
}

fn cdhash_badge(loc: Locale, cdhash: Option<&str>, p: Palette) -> Div {
    match cdhash.map(str::trim).filter(|s| !s.is_empty()) {
        Some(hash) => {
            let prefix: String = hash.chars().take(8).collect();
            badge(format!("CDHash {prefix}"), p.success_soft, p.success)
        }
        None => badge(
            pick_for(loc, "缺少 CDHash", "No CDHash"),
            p.warning_soft,
            p.warning,
        ),
    }
}

fn stat_tile(lbl: &'static str, val: String, sub: String, color: Rgba, p: Palette) -> Div {
    card(p).flex_1().p(px(12.0)).child(
        vstack(4.0)
            .child(txt(lbl, 11.0, p.text_subtle))
            .child(txt(val, 20.0, color).font_weight(FontWeight::BOLD))
            .child(txt(sub, 11.0, p.text_muted)),
    )
}

fn toolbar_btn(
    id: &'static str,
    label: String,
    on: bool,
    accent: bool,
    p: Palette,
) -> Stateful<Div> {
    let b = div()
        .id(id)
        .whitespace_nowrap()
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(8.0))
        .text_size(px(12.0));
    let styled = if !on {
        b.bg(p.track)
            .text_color(p.text_subtle)
            .border_1()
            .border_color(p.border)
    } else if accent {
        b.cursor_pointer()
            .bg(p.accent)
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(0xffffff))
            .hover(|s| s.opacity(0.9))
    } else {
        b.cursor_pointer()
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border_strong)
            .text_color(p.text)
            .hover(|s| s.bg(p.surface_hover))
    };
    styled.child(label)
}

fn row_btn(
    id: (&'static str, usize),
    label: &'static str,
    bg: Rgba,
    fg: Rgba,
    busy: bool,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .whitespace_nowrap()
        .px(px(9.0))
        .py(px(4.0))
        .rounded(px(7.0))
        .bg(if busy { p.track } else { bg })
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if busy { p.text_subtle } else { fg })
        .child(label)
}

fn prune_toast(loc: Locale, r: &RollbackPruneReport) -> String {
    let sz = format_size(r.reclaimed_bytes);
    if r.errors.is_empty() {
        return match loc {
            Locale::ZhHans => format!("已清理 {} 份冗余快照，释放 {sz}", r.deleted_count),
            Locale::En => format!(
                "Pruned {} redundant {}, reclaimed {sz}",
                r.deleted_count,
                snap_word(r.deleted_count)
            ),
        };
    }
    let (err_cnt, first) = (r.errors.len(), &r.errors[0]);
    match loc {
        Locale::ZhHans => format!("已清理 {} 份，{err_cnt} 份失败：{first}", r.deleted_count),
        Locale::En => format!("Pruned {}, {err_cnt} failed: {first}", r.deleted_count),
    }
}

fn prune_history_copy(loc: Locale, cnt: usize, sz: &str) -> (String, String) {
    match loc {
        Locale::ZhHans => (
            format!("清理冗余回滚快照 ({cnt} 份)"),
            format!("释放 {sz}（每款在机应用保留最新 1 份，已清理旧版与孤儿快照）"),
        ),
        Locale::En => (
            format!("Pruned {cnt} rollback {}", snap_word(cnt)),
            format!(
                "Reclaimed {sz} (kept latest 1 per installed app; removed older & orphan snapshots)"
            ),
        ),
    }
}

fn delete_copy(loc: Locale, snap: &RollbackSnapshot, sz: &str) -> (String, String, String) {
    match loc {
        Locale::ZhHans => (
            format!("删除回滚快照 {} v{}", snap.app_name, snap.version),
            format!("已清理快照 {}（释放 {sz}）", snap.original_path),
            format!("已删除 {} v{} 快照，释放 {sz}", snap.app_name, snap.version),
        ),
        Locale::En => (
            format!(
                "Deleted rollback snapshot {} v{}",
                snap.app_name, snap.version
            ),
            format!("Removed snapshot for {} (freed {sz})", snap.original_path),
            format!(
                "Deleted {} v{} snapshot, freed {sz}",
                snap.app_name, snap.version
            ),
        ),
    }
}

impl AppCycleView {
    fn finish_vault_sync(&mut self, fresh: Vec<RollbackSnapshot>, vol: Option<VolumeSpace>) {
        self.roadmap.rollback_vault.busy = false;
        self.roadmap.rollback_vault.loaded_once = true;
        sync_cached_rollbacks_map(&mut self.roadmap.rollbacks, &fresh);
        self.roadmap.rollback_vault.snapshots = fresh;
        self.volume_space = vol;
    }

    pub(crate) fn trigger_load_rollback_vault(&mut self, cx: &mut Context<Self>) {
        self.trigger_preload_reset_backups(cx);
        if self.roadmap.rollback_vault.loading {
            return;
        }
        self.roadmap.rollback_vault.loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let snaps = cx
                .background_executor()
                .spawn(async { list_all_rollbacks() })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.roadmap.rollback_vault.loading = false;
                view.roadmap.rollback_vault.loaded_once = true;
                view.roadmap.rollback_vault.snapshots = snaps;
                cx.notify();
            });
        })
        .detach();
    }

    fn request_rollback_prune(&mut self, cx: &mut Context<Self>) {
        let st = &self.roadmap.rollback_vault;
        let installed = vault_inventory(&self.apps, self.loading || self.scanning);
        if !st.busy
            && !st.loading
            && self.roadmap.rollback_busy.is_none()
            && let Some(plan) = RollbackPruneSelection::new(&st.snapshots, &installed)
        {
            self.roadmap.pending_confirm = Some(PendingRoadmapConfirm::PruneRollbacks(plan));
            cx.notify();
        }
    }

    pub(crate) fn execute_prune_rollback_vault(
        &mut self,
        plan: RollbackPruneSelection,
        cx: &mut Context<Self>,
    ) {
        let st = &self.roadmap.rollback_vault;
        if st.busy || st.loading || self.roadmap.rollback_busy.is_some() {
            cx.notify();
            return;
        }
        let loc = current_locale();
        // 确认弹窗打开后可能又开始了扫描，执行前重新判断。
        let scanning = self.loading || self.scanning;
        let installed = vault_inventory(&self.apps, scanning);
        if installed.is_empty() {
            self.set_toast(inventory_hint(loc, scanning), cx);
            return;
        }
        if !plan.matches(&st.snapshots, &installed) {
            self.set_toast(rollback_plan_changed(loc), cx);
            return;
        }
        self.roadmap.rollback_vault.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (report, fresh, vol) = cx
                .background_executor()
                .spawn(async move {
                    let current = list_all_rollbacks();
                    if !plan.matches(&current, &installed) {
                        return (None, current, root_volume_space());
                    }
                    let result = prune_rollback_snapshots(plan.targets());
                    (Some(result), list_all_rollbacks(), root_volume_space())
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                view.finish_vault_sync(fresh, vol);
                let Some(report) = report else {
                    view.set_toast(rollback_plan_changed(loc), cx);
                    return;
                };
                view.reclaimed_total_bytes = view
                    .reclaimed_total_bytes
                    .saturating_add(report.reclaimed_bytes);
                if report.deleted_count > 0 {
                    let sz = format_size(report.reclaimed_bytes);
                    let (title, detail) = prune_history_copy(loc, report.deleted_count, &sz);
                    view.push_history(HistoryKind::Clean, title, detail, Some(format!("-{sz}")));
                }
                view.set_toast(prune_toast(loc, &report), cx);
            });
        })
        .detach();
    }

    pub(crate) fn execute_restore_rollback_vault(
        &mut self,
        snap: RollbackSnapshot,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.rollback_vault.busy || self.roadmap.rollback_busy.is_some() {
            return;
        }
        self.roadmap.rollback_vault.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let s = snap.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    Ok::<_, String>((
                        restore_rollback_snapshot(&s)?,
                        list_all_rollbacks(),
                        root_volume_space(),
                    ))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok((msg, fresh, vol)) => {
                        view.finish_vault_sync(fresh, vol);
                        let title = match loc {
                            Locale::ZhHans => format!("回滚恢复 {}", snap.app_name),
                            Locale::En => format!("Restored {} via rollback", snap.app_name),
                        };
                        view.push_history(HistoryKind::Update, title, msg.clone(), None);
                        view.set_toast(msg, cx);
                        view.trigger_scan(cx);
                    }
                    Err(err) => {
                        view.roadmap.rollback_vault.busy = false;
                        view.set_toast(err, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn execute_delete_single_rollback_vault(
        &mut self,
        snap: RollbackSnapshot,
        cx: &mut Context<Self>,
    ) {
        if self.roadmap.rollback_vault.busy || self.roadmap.rollback_busy.is_some() {
            return;
        }
        self.roadmap.rollback_vault.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let s = snap.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    delete_rollback_snapshot(&s)?;
                    Ok::<_, String>((list_all_rollbacks(), root_volume_space()))
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                match res {
                    Ok((fresh, vol)) => {
                        view.finish_vault_sync(fresh, vol);
                        view.reclaimed_total_bytes =
                            view.reclaimed_total_bytes.saturating_add(snap.size_bytes);
                        let sz = format_size(snap.size_bytes);
                        let (title, detail, toast) = delete_copy(loc, &snap, &sz);
                        view.push_history(
                            HistoryKind::Clean,
                            title,
                            detail,
                            Some(format!("-{sz}")),
                        );
                        view.set_toast(toast, cx);
                    }
                    Err(err) => {
                        view.roadmap.rollback_vault.busy = false;
                        view.set_toast(err, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub(crate) fn render_rollback_vault_view(&self, cx: &mut Context<Self>) -> AnyElement {
        let (loc, p, st) = (current_locale(), self.p(), &self.roadmap.rollback_vault);
        let switcher = self.render_vault_mode_switcher(st.snapshots.len(), cx);
        if reset_backups::is_reset_backups_mode() {
            return vstack(12.0)
                .flex_1()
                .min_h(px(0.0))
                .child(switcher)
                .child(self.render_reset_backups_vault_body(cx))
                .into_any_element();
        }
        let scanning = self.loading || self.scanning;
        let installed = vault_inventory(&self.apps, scanning);
        let summary = summarize_rollback_vault(&st.snapshots, &installed);
        let ordered = sorted_snapshots_desc(&st.snapshots);
        let can_refresh = !st.loading && !st.busy;
        let can_prune =
            can_refresh && self.roadmap.rollback_busy.is_none() && summary.prunable_count > 0;
        let app_sub = match loc {
            Locale::ZhHans => format!("涉及 {} 款应用", summary.app_count),
            Locale::En => format!(
                "Across {} {}",
                summary.app_count,
                if summary.app_count == 1 {
                    "app"
                } else {
                    "apps"
                }
            ),
        };
        let (prunable_value, prunable_sub, color) = if installed.is_empty() {
            let hint = inventory_hint(loc, scanning);
            ("—".to_string(), hint.to_string(), p.text_muted)
        } else {
            let (count, orphans) = (summary.prunable_count, summary.orphan_count);
            let sub = match loc {
                Locale::ZhHans => format!("可清理 {count} · 孤儿快照 {orphans}"),
                Locale::En => format!("{count} prunable · {orphans} orphan"),
            };
            let color = if count > 0 { p.warning } else { p.success };
            (format_size(summary.prunable_bytes), sub, color)
        };
        let refresh_lbl = if st.loading {
            pick_for(loc, "刷新中…", "Refreshing…")
        } else {
            pick_for(loc, "刷新", "Refresh")
        };
        let prune_lbl = pick_for(loc, "批量清理", "Prune").to_string();

        let stats = hstack(10.0)
            .child(stat_tile(
                pick_for(loc, "快照总数", "Total Snapshots"),
                summary.total_snapshots.to_string(),
                app_sub,
                p.accent_text,
                p,
            ))
            .child(stat_tile(
                pick_for(loc, "占用总空间", "Total Space"),
                format_size(summary.total_bytes),
                pick_for(
                    loc,
                    "每款应用最多自动保留 3 份 APFS CoW 快照",
                    "Up to 3 APFS CoW snapshots kept per app",
                )
                .into(),
                p.text,
                p,
            ))
            .child(stat_tile(
                pick_for(loc, "可清理冗余空间", "Prunable Space"),
                prunable_value,
                prunable_sub,
                color,
                p,
            ));

        let policy = pick_for(
            loc,
            "仅保留已装应用的最新快照",
            "Keep only the newest snapshot per installed app.",
        );
        let refresh = toolbar_btn(
            "btn-vault-refresh",
            refresh_lbl.into(),
            can_refresh,
            false,
            p,
        )
        .when(can_refresh, |el| {
            el.on_click(cx.listener(|this, _, _, cx| this.trigger_load_rollback_vault(cx)))
        });
        let prune = toolbar_btn("btn-vault-prune", prune_lbl, can_prune, true, p)
            .when(can_prune, |el| {
                el.on_click(cx.listener(|this, _, _, cx| this.request_rollback_prune(cx)))
            });
        let bar = card(p)
            .px(px(14.0))
            .py(px(10.0))
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(txt(policy, 12.0, p.text_muted).flex_1().min_w(px(0.0)))
            .child(hstack(8.0).flex_shrink_0().child(refresh).child(prune));

        let busy_banner = st.busy.then(|| {
            div()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(9.0))
                .bg(p.accent_soft)
                .border_1()
                .border_color(p.accent)
                .child(txt(
                    pick_for(
                        loc,
                        "正在执行快照恢复或清理，请稍候…",
                        "Processing snapshot restore or cleanup…",
                    ),
                    12.0,
                    p.accent_text,
                ))
        });

        let list = card(p)
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("rollback-vault-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .when(st.loading && ordered.is_empty(), |d| {
                        d.child(div().py(px(48.0)).flex().justify_center().child(txt(
                            pick_for(loc, "正在扫描全机回滚快照…", "Scanning rollback snapshots…"),
                            13.0,
                            p.text_subtle,
                        )))
                    })
                    .when(!st.loading && ordered.is_empty(), |d| {
                        d.child(render_empty_vault_guide(loc, p))
                    })
                    .children(ordered.into_iter().enumerate().map(|(i, snap)| {
                        self.render_vault_row(i, snap, &installed, st.busy, loc, p, cx)
                    })),
            );

        vstack(12.0)
            .flex_1()
            .min_h(px(0.0))
            .child(switcher)
            .child(stats)
            .child(bar)
            .children(busy_banner)
            .child(list)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_vault_row(
        &self,
        idx: usize,
        snap: RollbackSnapshot,
        installed: &HashSet<String>,
        busy: bool,
        loc: Locale,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let is_orphan = is_orphan_rollback(&snap, installed);
        let meta = format!(
            "{} · {} · {}",
            relocalize_timestamp_label(&snap.created_label, loc),
            format_size(snap.size_bytes),
            shorten_home(std::path::Path::new(&snap.original_path))
        );
        let (snap_r, snap_d) = (snap.clone(), snap.clone());

        div()
            .id(("vault-snap-row", idx))
            .p(px(12.0))
            .rounded(px(9.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(if is_orphan { p.danger } else { p.border })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                vstack(5.0)
                    .flex_1()
                    .min_w(px(0.0))
                    .child(
                        hstack(6.0)
                            .flex_wrap()
                            .child(
                                txt(snap.app_name, 13.0, p.text).font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(badge(
                                format!("v{}", snap.version),
                                p.accent_soft,
                                p.accent_text,
                            ))
                            .child(cdhash_badge(loc, snap.cdhash.as_deref(), p))
                            .when(is_orphan, |d| {
                                d.child(badge(
                                    pick_for(loc, "原应用已卸载", "App Uninstalled"),
                                    p.danger_soft,
                                    p.danger,
                                ))
                            }),
                    )
                    .child(txt(meta, 11.0, p.text_subtle).min_w(px(0.0)).truncate()),
            )
            .child(
                hstack(6.0)
                    .flex_shrink_0()
                    .child(
                        row_btn(
                            ("btn-vault-restore", idx),
                            pick_for(loc, "恢复此版本", "Restore"),
                            p.warning_soft,
                            p.warning,
                            busy,
                            p,
                        )
                        .when(!busy, |el| {
                            el.cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.roadmap.pending_confirm = Some(
                                        PendingRoadmapConfirm::RestoreRollbackVault(snap_r.clone()),
                                    );
                                    cx.notify();
                                }))
                        }),
                    )
                    .child(
                        row_btn(
                            ("btn-vault-delete", idx),
                            pick_for(loc, "删除", "Delete"),
                            p.surface,
                            p.text_muted,
                            busy,
                            p,
                        )
                        .border_1()
                        .border_color(p.border)
                        .when(!busy, |el| {
                            el.cursor_pointer()
                                .hover(|s| s.border_color(p.danger).text_color(p.danger))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.execute_delete_single_rollback_vault(snap_d.clone(), cx)
                                }))
                        }),
                    ),
            )
    }
}

fn render_empty_vault_guide(loc: Locale, p: Palette) -> Div {
    vstack(8.0).py(px(40.0)).px(px(24.0)).rounded(px(10.0)).bg(p.surface_elevated).border_1().border_color(p.border).items_center()
        .child(txt(pick_for(loc, "暂无全机回滚快照", "No Rollback Snapshots Yet"), 14.0, p.text).font_weight(FontWeight::SEMIBOLD))
        .child(txt(pick_for(loc, "当你通过 AppCycle 升级 Sparkle 或 Homebrew Cask 应用时，系统会在替换前自动创建 APFS CoW 秒级无损快照（每款应用最多保留 3 份），方便随时回滚或在此集中清理。", "When you update Sparkle or Homebrew Cask apps via AppCycle, an instant APFS CoW snapshot is automatically saved beforehand (up to 3 per app) for one-click rollback or batch cleanup here."), 12.0, p.text_muted).max_w(px(480.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::{AppSource, Arch};

    fn mk_app(bundle_id: &str) -> AppEntry {
        AppEntry {
            id: 1,
            name: "Demo".into(),
            icon_text: "D".into(),
            icon_color: 0,
            icon_png_path: None,
            bundle_id: bundle_id.into(),
            version: "1.0".into(),
            build_version: None,
            new_version: None,
            sparkle_feed: None,
            source: AppSource::Manual,
            arch: Arch::Arm64,
            signed_by: String::new(),
            path: "/Applications/Demo.app".into(),
            binary_size_bytes: 0,
            last_opened_days: 0,
            last_opened_label: String::new(),
            running: false,
            protected: false,
            web_app_url: None,
            residuals: Vec::new(),
        }
    }

    fn mk_snap(id: &str, bundle_id: &str, created_ts: u64) -> RollbackSnapshot {
        RollbackSnapshot {
            id: id.into(),
            app_name: "Demo".into(),
            bundle_id: bundle_id.into(),
            version: "1.0".into(),
            original_path: "/Applications/Demo.app".into(),
            snapshot_app_path: format!("/tmp/{id}/Demo.app"),
            created_ts,
            created_label: "2026-12-31 12:00".into(),
            size_bytes: 1024,
            cdhash: Some("abcdef123456".into()),
        }
    }

    #[test]
    fn installed_bundle_ids_normalizes_and_skips_empty() {
        let apps = [
            mk_app(" Com.Example.Alpha "),
            mk_app(""),
            mk_app("   "),
            mk_app("com.example.beta"),
        ];
        assert!(vault_inventory(&apps, true).is_empty());
        let ids = vault_inventory(&apps, false);
        assert_eq!(ids.len(), 2);
        assert!(ids.contains("com.example.alpha") && ids.contains("com.example.beta"));
    }

    #[test]
    fn cached_apps_cannot_enable_pruning_during_a_scan() {
        let apps = [mk_app("com.installed")];
        let snaps = [mk_snap("old", "com.missing", 10)];
        let pending = vault_inventory(&apps, true);
        assert_eq!(summarize_rollback_vault(&snaps, &pending).prunable_count, 0);
        assert!(RollbackPruneSelection::new(&snaps, &pending).is_none());
        let ready = vault_inventory(&apps, false);
        assert!(RollbackPruneSelection::new(&snaps, &ready).is_some());
    }

    #[test]
    fn sync_cached_rollbacks_updates_only_cached_bundles() {
        let mut cache = HashMap::from([
            (
                "com.example.alpha".into(),
                vec![mk_snap("old", "com.example.alpha", 100)],
            ),
            (
                "com.example.removed".into(),
                vec![mk_snap("gone", "com.example.removed", 50)],
            ),
        ]);
        let fresh = vec![
            mk_snap("new", "COM.EXAMPLE.ALPHA", 200),
            mk_snap("uncached", "com.example.gamma", 300),
        ];
        sync_cached_rollbacks_map(&mut cache, &fresh);
        assert_eq!(cache["com.example.alpha"][0].id, "new");
        assert!(
            cache["com.example.removed"].is_empty() && !cache.contains_key("com.example.gamma")
        );
    }

    #[test]
    fn sorted_snapshots_desc_orders_newest_first() {
        let ids: Vec<_> = sorted_snapshots_desc(&[
            mk_snap("s1", "com.a", 10),
            mk_snap("s3", "com.a", 30),
            mk_snap("s2", "com.a", 20),
        ])
        .into_iter()
        .map(|s| s.id)
        .collect();
        assert_eq!(ids, vec!["s3", "s2", "s1"]);
    }
}
