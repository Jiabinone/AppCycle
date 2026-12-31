use std::cell::RefCell;
use std::path::Path;

use appcycle_core::fs_utils::{root_volume_space, shorten_home};
use appcycle_core::i18n_refresh::relocalize_timestamp_label;
use appcycle_core::residuals::backup_vault::{
    ResetBackupSnapshot, ResetRestoreReport, delete_reset_backup, list_reset_backups,
    reset_backups_root_dir, restore_reset_backup, summarize_reset_backup_vault,
};
use appcycle_core::trash::reveal_in_finder;
use appcycle_core::{HistoryKind, format_size};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    Stateful, StatefulInteractiveElement, Styled, div, px,
};

use super::{hstack, row_btn, stat_tile, toolbar_btn, txt, vstack};
use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::{badge, card};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum VaultViewMode {
    #[default]
    AppRollbacks,
    ResetBackups,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ResetBackupVaultUiState {
    pub(crate) active_mode: VaultViewMode,
    pub(crate) backups: Vec<ResetBackupSnapshot>,
    pub(crate) loaded_once: bool,
    pub(crate) loading: bool,
    pub(crate) busy: bool,
    pub(crate) pending_restore: Option<ResetBackupSnapshot>,
    pub(crate) pending_delete: Option<ResetBackupSnapshot>,
}

impl ResetBackupVaultUiState {
    pub(crate) fn set_mode(&mut self, mode: VaultViewMode) {
        if self.active_mode != mode {
            self.active_mode = mode;
            self.clear_pending();
        }
    }
    pub(crate) fn request_restore(&mut self, snap: ResetBackupSnapshot) {
        (self.pending_delete, self.pending_restore) = (None, Some(snap));
    }
    pub(crate) fn request_delete(&mut self, snap: ResetBackupSnapshot) {
        (self.pending_restore, self.pending_delete) = (None, Some(snap));
    }
    pub(crate) fn clear_pending(&mut self) {
        (self.pending_restore, self.pending_delete) = (None, None);
    }
    pub(crate) fn finish_load(&mut self, fresh: Vec<ResetBackupSnapshot>) {
        (self.loading, self.busy, self.loaded_once, self.backups) = (false, false, true, fresh);
    }
}

thread_local! {
    static RESET_VAULT_STATE: RefCell<ResetBackupVaultUiState> =
        RefCell::new(ResetBackupVaultUiState::default());
}
fn read_state<R>(f: impl FnOnce(&ResetBackupVaultUiState) -> R) -> R {
    RESET_VAULT_STATE.with_borrow(f)
}
fn mutate_state<R>(f: impl FnOnce(&mut ResetBackupVaultUiState) -> R) -> R {
    RESET_VAULT_STATE.with_borrow_mut(f)
}
pub(crate) fn is_reset_backups_mode() -> bool {
    read_state(|s| s.active_mode == VaultViewMode::ResetBackups)
}
fn noun(n: usize, s: &'static str, p: &'static str) -> &'static str {
    if n == 1 { s } else { p }
}
fn framed_box(bg: Rgba, border: Rgba, radius: f32) -> Div {
    div()
        .rounded(px(radius))
        .bg(bg)
        .border_1()
        .border_color(border)
}
fn framed_row(bg: Rgba, border: Rgba, radius: f32) -> Div {
    framed_box(bg, border, radius)
        .p(px(12.0))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
}
fn mode_switcher_labels(loc: Locale, app_cnt: usize, reset_cnt: usize) -> (String, String) {
    (
        format!(
            "{} ({app_cnt})",
            pick_for(loc, "应用版本快照", "App Version Snapshots")
        ),
        format!(
            "{} ({reset_cnt})",
            pick_for(loc, "重置配置备份", "Reset Config Backups")
        ),
    )
}
fn backup_meta_line(loc: Locale, snap: &ResetBackupSnapshot) -> String {
    let (ts, sz, n, path) = (
        relocalize_timestamp_label(&snap.created_at, loc),
        format_size(snap.total_bytes),
        snap.items.len(),
        shorten_home(Path::new(&snap.backup_dir)),
    );
    match loc {
        Locale::ZhHans => format!("{ts} · {n} 项 · {sz} · {path}"),
        Locale::En => format!("{ts} · {n} {} · {sz} · {path}", noun(n, "item", "items")),
    }
}
fn confirm_copy(
    loc: Locale,
    snap: &ResetBackupSnapshot,
    del: bool,
) -> (String, String, &'static str) {
    let (sz, ts, n, name) = (
        format_size(snap.total_bytes),
        relocalize_timestamp_label(&snap.created_at, loc),
        snap.items.len(),
        &snap.app_name,
    );
    let w = noun(n, "item", "items");
    match (loc, del) {
        (Locale::ZhHans, false) => (
            format!("确认还原「{name}」的配置备份？"),
            format!("将尝试退出 {name} 并用 {ts} 的备份（{n} 项，{sz}）原子覆盖当前配置。"),
            "确认还原",
        ),
        (Locale::En, false) => (
            format!("Restore config backup for \"{name}\"?"),
            format!(
                "Will quit {name} and overwrite current config with {ts} backup ({n} {w}, {sz})."
            ),
            "Confirm Restore",
        ),
        (Locale::ZhHans, true) => (
            format!("确认永久删除「{name}」的配置备份？"),
            format!("将永久移除 {ts} 的配置备份（{sz}），删除后无法恢复。"),
            "确认删除",
        ),
        (Locale::En, true) => (
            format!("Delete backup for \"{name}\" permanently?"),
            format!("Will permanently remove {ts} config backup ({sz}). Cannot be undone."),
            "Confirm Delete",
        ),
    }
}
fn restore_outcome_copy(
    loc: Locale,
    snap: &ResetBackupSnapshot,
    rep: &ResetRestoreReport,
) -> (String, String, String) {
    let (sz, ok, fail, name, ts) = (
        format_size(rep.restored_bytes),
        rep.restored_count,
        rep.failed_count,
        &snap.app_name,
        &snap.created_at,
    );
    let w = noun(ok, "item", "items");
    match (loc, fail == 0) {
        (Locale::ZhHans, true) => (
            format!("还原应用配置 {name}"),
            format!("已从备份 {ts} 原子还原 {ok} 项配置（{sz}）"),
            format!("已还原 {name} 的 {ok} 项配置（{sz}）"),
        ),
        (Locale::ZhHans, false) => (
            format!("还原应用配置 {name}"),
            format!("已还原 {ok} 项配置（{sz}），另有 {fail} 项跳过或失败"),
            format!("已还原 {name} 的 {ok} 项配置（{fail} 项未通过校验）"),
        ),
        (Locale::En, true) => (
            format!("Restored config for {name}"),
            format!("Atomically restored {ok} {w} ({sz}) from {ts}"),
            format!("Restored {ok} config {w} for {name} ({sz})"),
        ),
        (Locale::En, false) => (
            format!("Restored config for {name}"),
            format!("Restored {ok} {w} ({sz}); {fail} skipped or failed"),
            format!("Restored {ok} {w} for {name} ({fail} failed)"),
        ),
    }
}
fn delete_outcome_copy(
    loc: Locale,
    snap: &ResetBackupSnapshot,
    freed: u64,
) -> (String, String, String) {
    let (sz, name, ts) = (format_size(freed), &snap.app_name, &snap.created_at);
    match loc {
        Locale::ZhHans => (
            format!("删除配置备份 {name}"),
            format!("已删除 {ts} 的配置备份（释放 {sz}）"),
            format!("已删除 {name} 配置备份，释放 {sz}"),
        ),
        Locale::En => (
            format!("Deleted config backup for {name}"),
            format!("Removed {ts} config backup (freed {sz})"),
            format!("Deleted {name} config backup, freed {sz}"),
        ),
    }
}
fn apply_restore_outcome(
    view: &mut AppCycleView,
    loc: Locale,
    snap: &ResetBackupSnapshot,
    rep: &ResetRestoreReport,
    cx: &mut Context<AppCycleView>,
) {
    if rep.restored_count > 0 {
        let (title, detail, toast) = restore_outcome_copy(loc, snap, rep);
        view.push_history(HistoryKind::Config, title, detail, None);
        view.set_toast(toast, cx);
        view.trigger_scan(cx);
        return;
    }
    let msg = if rep.failed_count > 0 {
        let err = rep.last_error.as_deref().unwrap_or("unknown");
        match loc {
            Locale::ZhHans => format!("还原 {} 配置失败：{err}", snap.app_name),
            Locale::En => format!("Failed to restore config for {}: {err}", snap.app_name),
        }
    } else {
        pick_for(
            loc,
            "该备份清单为空，未还原任何配置项",
            "Backup manifest is empty; nothing to restore",
        )
        .into()
    };
    view.set_toast(msg, cx);
}
fn run_busy_task<T: Send + 'static>(
    cx: &mut Context<AppCycleView>,
    bg: impl FnOnce() -> Result<T, String> + Send + 'static,
    on_ok: impl FnOnce(&mut AppCycleView, T, &mut Context<AppCycleView>) + 'static,
) {
    if read_state(|s| s.busy || s.loading) {
        return;
    }
    mutate_state(|s| {
        s.busy = true;
        s.clear_pending();
    });
    cx.notify();
    cx.spawn(async move |this, cx| {
        let res = cx.background_executor().spawn(async move { bg() }).await;
        let _ = this.update(cx, |v, cx| match res {
            Ok(val) => on_ok(v, val, cx),
            Err(e) => {
                mutate_state(|st| st.busy = false);
                v.set_toast(e, cx);
            }
        });
    })
    .detach();
}
fn render_inline_confirm_bar(
    st: &ResetBackupVaultUiState,
    loc: Locale,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Option<Div> {
    let (snap, is_del) = match (&st.pending_restore, &st.pending_delete) {
        (Some(s), _) => (s.clone(), false),
        (_, Some(s)) => (s.clone(), true),
        _ => return None,
    };
    let (title, detail, lbl) = confirm_copy(loc, &snap, is_del);
    let (bg, tone, id) = if is_del {
        (p.danger_soft, p.danger, "btn-reset-vault-confirm-delete")
    } else {
        (p.warning_soft, p.warning, "btn-reset-vault-confirm-restore")
    };
    let cancel = toolbar_btn(
        "btn-reset-vault-confirm-cancel",
        pick_for(loc, "取消", "Cancel").into(),
        !st.busy,
        false,
        p,
    )
    .when(!st.busy, |el| {
        el.on_click(cx.listener(|_, _, _, cx| {
            mutate_state(|s| s.clear_pending());
            cx.notify();
        }))
    });
    let confirm = toolbar_btn(id, lbl.into(), !st.busy, true, p).when(!st.busy, |el| {
        el.bg(tone).on_click(cx.listener(move |t, _, _, cx| {
            if is_del {
                t.execute_delete_reset_backup(snap.clone(), cx);
            } else {
                t.execute_restore_reset_backup(snap.clone(), cx);
            }
        }))
    });
    let body = vstack(4.0)
        .flex_1()
        .min_w(px(0.0))
        .child(txt(title, 13.0, tone).font_weight(FontWeight::SEMIBOLD))
        .child(txt(detail, 12.0, p.text));
    Some(
        framed_row(bg, tone, 10.0)
            .child(body)
            .child(hstack(8.0).flex_shrink_0().child(cancel).child(confirm)),
    )
}
fn render_kpi_row(loc: Locale, st: &ResetBackupVaultUiState, p: Palette) -> Div {
    let sum = summarize_reset_backup_vault(&st.backups);
    let s1 = match loc {
        Locale::ZhHans => format!("涉及 {} 款应用", sum.unique_apps),
        Locale::En => format!(
            "Across {} {}",
            sum.unique_apps,
            noun(sum.unique_apps, "app", "apps")
        ),
    };
    let s2 = pick_for(
        loc,
        "存于 ~/Library/Application Support/AppCycle/reset-backups/",
        "Stored in ~/Library/Application Support/AppCycle/reset-backups/",
    );
    let s3 = pick_for(
        loc,
        "支持一键原子覆盖还原并跳过符号链接",
        "Supports atomic restore with symlink guard",
    );
    let c3 = if sum.unique_apps > 0 {
        p.success
    } else {
        p.text_muted
    };
    hstack(10.0)
        .child(stat_tile(
            pick_for(loc, "备份总数", "Total Backups"),
            sum.total_count.to_string(),
            s1,
            p.accent_text,
            p,
        ))
        .child(stat_tile(
            pick_for(loc, "备份总占用", "Backup Space"),
            format_size(sum.total_bytes),
            s2.into(),
            p.text,
            p,
        ))
        .child(stat_tile(
            pick_for(loc, "覆盖应用数", "Covered Apps"),
            sum.unique_apps.to_string(),
            s3.into(),
            c3,
            p,
        ))
}
fn render_vault_toolbar(
    loc: Locale,
    st: &ResetBackupVaultUiState,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Div {
    let can_act = !st.loading && !st.busy;
    let r_lbl = if st.loading {
        pick_for(loc, "刷新中…", "Refreshing…")
    } else {
        pick_for(loc, "刷新", "Refresh")
    };
    let hint = pick_for(
        loc,
        "重置配置备份仅包含勾选重置前自动保存的 Preferences / Application Support 等目录，还原前将尝试关闭运行中的应用",
        "Reset config backups hold Preferences & App Support archived before app reset; restores quit running target apps first",
    );
    let b1 = toolbar_btn("btn-reset-vault-refresh", r_lbl.into(), can_act, false, p)
        .when(can_act, |el| {
            el.on_click(cx.listener(|t, _, _, cx| t.trigger_load_reset_backups(cx)))
        });
    let b2 = toolbar_btn(
        "btn-reset-vault-reveal-root",
        pick_for(loc, "打开备份目录", "Reveal Folder").into(),
        true,
        false,
        p,
    )
    .on_click(cx.listener(|t, _, _, cx| t.reveal_reset_backups_root(cx)));
    framed_row(p.surface, p.border, 12.0)
        .px(px(14.0))
        .py(px(10.0))
        .child(txt(hint, 12.0, p.text_muted).flex_1().min_w(px(0.0)))
        .child(hstack(8.0).flex_shrink_0().child(b1).child(b2))
}
impl AppCycleView {
    pub(crate) fn render_vault_mode_switcher(&self, app_cnt: usize, cx: &mut Context<Self>) -> Div {
        let (loc, p) = (current_locale(), self.p());
        let (mode, reset_cnt) = read_state(|s| (s.active_mode, s.backups.len()));
        let (app_lbl, reset_lbl) = mode_switcher_labels(loc, app_cnt, reset_cnt);
        let pill = |id: &'static str, target: VaultViewMode, label: String| {
            let on = mode == target;
            let (bg, bc, fg, fw) = if on {
                (p.accent_soft, p.accent, p.accent_text, FontWeight::MEDIUM)
            } else {
                (p.surface, p.border, p.text_muted, FontWeight::NORMAL)
            };
            framed_box(bg, bc, 7.0)
                .id(id)
                .cursor_pointer()
                .whitespace_nowrap()
                .px(px(12.0))
                .py(px(6.0))
                .text_size(px(12.0))
                .font_weight(fw)
                .text_color(fg)
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let load = mutate_state(|s| {
                        s.set_mode(target);
                        target == VaultViewMode::ResetBackups && !s.loaded_once && !s.loading
                    });
                    if load {
                        this.trigger_load_reset_backups(cx);
                    } else {
                        cx.notify();
                    }
                }))
        };
        hstack(8.0)
            .child(pill("vault-mode-app", VaultViewMode::AppRollbacks, app_lbl))
            .child(pill(
                "vault-mode-reset",
                VaultViewMode::ResetBackups,
                reset_lbl,
            ))
    }
    pub(crate) fn trigger_load_reset_backups(&mut self, cx: &mut Context<Self>) {
        if read_state(|s| s.loading || s.busy) {
            return;
        }
        mutate_state(|s| {
            s.loading = true;
            s.clear_pending();
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let snaps = cx
                .background_executor()
                .spawn(async { list_reset_backups() })
                .await;
            let _ = this.update(cx, |_, cx| {
                mutate_state(|s| s.finish_load(snaps));
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn execute_restore_reset_backup(
        &mut self,
        snap: ResetBackupSnapshot,
        cx: &mut Context<Self>,
    ) {
        let s = snap.clone();
        run_busy_task(
            cx,
            move || Ok((restore_reset_backup(&s, true)?, list_reset_backups())),
            move |v, (rep, fresh), cx| {
                mutate_state(|st| st.finish_load(fresh));
                apply_restore_outcome(v, current_locale(), &snap, &rep, cx);
            },
        );
    }
    pub(crate) fn execute_delete_reset_backup(
        &mut self,
        snap: ResetBackupSnapshot,
        cx: &mut Context<Self>,
    ) {
        let s = snap.clone();
        run_busy_task(
            cx,
            move || {
                Ok((
                    delete_reset_backup(&s)?,
                    list_reset_backups(),
                    root_volume_space(),
                ))
            },
            move |v, (freed, fresh, vol), cx| {
                mutate_state(|st| st.finish_load(fresh));
                v.volume_space = vol;
                v.reclaimed_total_bytes = v.reclaimed_total_bytes.saturating_add(freed);
                let (title, detail, toast) = delete_outcome_copy(current_locale(), &snap, freed);
                v.push_history(
                    HistoryKind::Clean,
                    title,
                    detail,
                    Some(format!("-{}", format_size(freed))),
                );
                v.set_toast(toast, cx);
            },
        );
    }
    fn reveal_reset_backups_root(&mut self, cx: &mut Context<Self>) {
        let loc = current_locale();
        let res = match reset_backups_root_dir() {
            None => Err(pick_for(
                loc,
                "无法定位重置备份目录",
                "Unable to locate reset backups directory",
            )
            .into()),
            Some(r) if !r.exists() => Err(pick_for(
                loc,
                "尚未生成任何重置备份目录",
                "Reset backups folder has not been created yet",
            )
            .into()),
            Some(r) => reveal_in_finder(&r.to_string_lossy()),
        };
        if let Err(err) = res {
            self.set_toast(err, cx);
        }
    }
    pub(crate) fn render_reset_backups_vault_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let (loc, p, st) = (current_locale(), self.p(), read_state(|s| s.clone()));
        let busy_msg = pick_for(
            loc,
            "正在执行配置还原或备份清理，请稍候…",
            "Processing config restore or backup cleanup…",
        );
        let busy_banner = st.busy.then(|| {
            framed_box(p.accent_soft, p.accent, 9.0)
                .px(px(12.0))
                .py(px(8.0))
                .child(txt(busy_msg, 12.0, p.accent_text))
        });
        let scan_msg = pick_for(
            loc,
            "正在扫描重置配置备份…",
            "Scanning reset config backups…",
        );
        let empty = render_empty_reset_backups_guide(loc, p);
        let scroll = vstack(8.0)
            .id("reset-backups-vault-scroll")
            .flex_1()
            .overflow_y_scroll()
            .p(px(14.0))
            .children(render_inline_confirm_bar(&st, loc, p, cx))
            .when(st.loading && st.backups.is_empty(), |d| {
                d.child(div().py(px(48.0)).flex().justify_center().child(txt(
                    scan_msg,
                    13.0,
                    p.text_subtle,
                )))
            })
            .when(!st.loading && st.backups.is_empty(), |d| d.child(empty))
            .children(
                st.backups
                    .iter()
                    .cloned()
                    .enumerate()
                    .map(|(i, snap)| render_reset_backup_row(i, snap, st.busy, loc, p, cx)),
            );
        let list = card(p)
            .flex_1()
            .min_h(px(0.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(scroll);
        vstack(12.0)
            .flex_1()
            .min_h(px(0.0))
            .child(render_kpi_row(loc, &st, p))
            .child(render_vault_toolbar(loc, &st, p, cx))
            .children(busy_banner)
            .child(list)
            .into_any_element()
    }
}
fn row_action(
    id: (&'static str, usize),
    label: &'static str,
    hover: Option<Rgba>,
    busy: bool,
    p: Palette,
    on_click: impl Fn(&mut AppCycleView, &mut Context<AppCycleView>) + 'static,
    cx: &mut Context<AppCycleView>,
) -> Stateful<Div> {
    let (bg, fg) = if hover.is_some() {
        (p.surface, p.text_muted)
    } else {
        (p.warning_soft, p.warning)
    };
    let base = row_btn(id, label, bg, fg, busy, p);
    let styled = match hover {
        Some(hc) => base.border_1().border_color(p.border).when(!busy, |el| {
            el.hover(move |s| s.border_color(hc).text_color(hc))
        }),
        None => base,
    };
    styled.when(!busy, |el| {
        el.cursor_pointer()
            .on_click(cx.listener(move |v, _, _, cx| on_click(v, cx)))
    })
}
fn render_reset_backup_row(
    idx: usize,
    snap: ResetBackupSnapshot,
    busy: bool,
    loc: Locale,
    p: Palette,
    cx: &mut Context<AppCycleView>,
) -> Stateful<Div> {
    let meta = backup_meta_line(loc, &snap);
    let (sr, sd, dir) = (snap.clone(), snap.clone(), snap.backup_dir.clone());
    let skip_lbl = match loc {
        Locale::ZhHans => format!("跳过 {} 个超大项", snap.skipped_large_count),
        Locale::En => format!("Skipped {} large", snap.skipped_large_count),
    };
    let rev = row_action(
        ("btn-reset-vault-reveal", idx),
        pick_for(loc, "定位", "Reveal"),
        Some(p.accent),
        busy,
        p,
        move |t, cx| {
            if let Err(e) = reveal_in_finder(&dir) {
                t.set_toast(e, cx);
            }
        },
        cx,
    );
    let rst = row_action(
        ("btn-reset-vault-restore", idx),
        pick_for(loc, "还原配置", "Restore"),
        None,
        busy,
        p,
        move |_, cx| {
            mutate_state(|s| s.request_restore(sr.clone()));
            cx.notify();
        },
        cx,
    );
    let del = row_action(
        ("btn-reset-vault-delete", idx),
        pick_for(loc, "删除", "Delete"),
        Some(p.danger),
        busy,
        p,
        move |_, cx| {
            mutate_state(|s| s.request_delete(sd.clone()));
            cx.notify();
        },
        cx,
    );
    let tags = hstack(6.0)
        .flex_wrap()
        .child(txt(snap.app_name, 13.0, p.text).font_weight(FontWeight::SEMIBOLD))
        .when(!snap.bundle_id.trim().is_empty(), |d| {
            d.child(badge(snap.bundle_id, p.surface, p.text_muted))
        })
        .children(
            snap.categories
                .iter()
                .map(|c| badge(c.label_for(loc), p.accent_soft, p.accent_text)),
        )
        .when(snap.skipped_large_count > 0, |d| {
            d.child(badge(skip_lbl, p.warning_soft, p.warning))
        });
    let info = vstack(5.0)
        .flex_1()
        .min_w(px(0.0))
        .child(tags)
        .child(txt(meta, 11.0, p.text_subtle).min_w(px(0.0)).truncate());
    framed_row(p.surface_elevated, p.border, 9.0)
        .id(("reset-backup-row", idx))
        .child(info)
        .child(hstack(6.0).flex_shrink_0().child(rev).child(rst).child(del))
}
fn render_empty_reset_backups_guide(loc: Locale, p: Palette) -> Div {
    let title = pick_for(loc, "暂无重置配置备份", "No Reset Config Backups Yet");
    let body = pick_for(
        loc,
        "在应用详情中点击「重置应用」并勾选「重置前备份配置与数据」后，系统会将 Preferences、Application Support 等配置自动归档至此保险箱，支持随时一键原子还原或删除释放空间。",
        "When resetting an app with \"Back up config & data before reset\" checked, Preferences and Application Support files are archived here for one-click atomic restore or cleanup.",
    );
    vstack(8.0)
        .py(px(40.0))
        .px(px(24.0))
        .rounded(px(10.0))
        .bg(p.surface_elevated)
        .border_1()
        .border_color(p.border)
        .items_center()
        .child(txt(title, 14.0, p.text).font_weight(FontWeight::SEMIBOLD))
        .child(txt(body, 12.0, p.text_muted).max_w(px(500.0)))
}
#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::residuals::reset::{ResetBackupManifestItem, ResetCategory};
    fn mk_backup(count: usize, total_bytes: u64) -> ResetBackupSnapshot {
        let items = (0..count)
            .map(|i| ResetBackupManifestItem {
                category: ResetCategory::Preferences,
                original_path: format!("~/Library/Preferences/com.demo.{i}.plist"),
                backup_rel_path: format!("items/{i:03}_plist"),
                bytes: 512,
            })
            .collect();
        ResetBackupSnapshot {
            id: "com.demo.app-20261231-210000".into(),
            backup_dir: "/tmp/rb/com.demo.app-20261231-210000".into(),
            app_name: "Demo".into(),
            bundle_id: "com.demo.app".into(),
            created_at: "2026-12-31 21:00".into(),
            created_ts: 1_700_000_000,
            total_bytes,
            skipped_large_count: 1,
            categories: vec![ResetCategory::Preferences],
            items,
        }
    }
    #[test]
    fn bilingual_labels_outcomes_and_state_work_cleanly() {
        assert_eq!(
            mode_switcher_labels(Locale::ZhHans, 3, 2),
            ("应用版本快照 (3)".into(), "重置配置备份 (2)".into())
        );
        assert_eq!(
            mode_switcher_labels(Locale::En, 3, 2),
            (
                "App Version Snapshots (3)".into(),
                "Reset Config Backups (2)".into()
            )
        );
        let (s1, s3) = (mk_backup(1, 1024), mk_backup(3, 2048));
        assert!(
            backup_meta_line(Locale::En, &s1).contains("1 item")
                && backup_meta_line(Locale::ZhHans, &s1).contains("1 项")
                && backup_meta_line(Locale::En, &s3).contains("3 items")
        );
        assert_eq!(
            (
                confirm_copy(Locale::ZhHans, &s3, false).2,
                confirm_copy(Locale::En, &s3, false).2,
                confirm_copy(Locale::ZhHans, &s1, true).2,
                confirm_copy(Locale::En, &s1, true).2
            ),
            ("确认还原", "Confirm Restore", "确认删除", "Confirm Delete")
        );
        assert!(confirm_copy(Locale::En, &s3, false).1.contains("3 items"));
        let rep = |ok, fail| ResetRestoreReport {
            restored_count: ok,
            restored_bytes: 1024 * ok as u64,
            failed_count: fail,
            last_error: None,
            quit_attempted: true,
        };
        assert!(
            restore_outcome_copy(Locale::En, &s3, &rep(2, 0))
                .2
                .contains("2 config items")
        );
        assert!(
            restore_outcome_copy(Locale::ZhHans, &s3, &rep(1, 1))
                .1
                .contains("另有 1 项")
        );
        let (dt, _, dto) = delete_outcome_copy(Locale::En, &s3, 4096);
        assert!(dt.contains("Demo") && dto.contains("4 KB"));
        let mut st = ResetBackupVaultUiState::default();
        st.request_restore(s1.clone());
        assert!(st.pending_restore.is_some() && st.pending_delete.is_none());
        st.request_delete(s1.clone());
        assert!(st.pending_delete.is_some() && st.pending_restore.is_none());
        st.set_mode(VaultViewMode::ResetBackups);
        assert!(
            st.active_mode == VaultViewMode::ResetBackups
                && st.pending_delete.is_none()
                && st.pending_restore.is_none()
        );
        (st.loading, st.busy) = (true, true);
        st.finish_load(vec![s1]);
        assert!(st.loaded_once && !st.loading && !st.busy && st.backups.len() == 1);
    }
}
