use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use appcycle_core::console_log::copy_text_to_clipboard;
use appcycle_core::format_size;
use appcycle_core::startup::logs::{
    DEFAULT_LOG_TAIL_LINES, LaunchdLogTail, LogTailStatus, StartupDetailSnapshot,
    format_startup_detail_markdown, inspect_startup_item_with_logs,
};
use appcycle_core::trash::reveal_in_finder;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, ElementId, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Rgba, SharedString, Stateful, StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::badge;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum LogStreamTab {
    #[default]
    Stdout,
    Stderr,
}

#[derive(Default)]
struct InspectorState {
    expanded: HashSet<String>,
    loading: HashSet<String>,
    cache: HashMap<String, Result<StartupDetailSnapshot, String>>,
    tabs: HashMap<String, LogStreamTab>,
}

static INSPECTOR_STATE: LazyLock<Mutex<InspectorState>> =
    LazyLock::new(|| Mutex::new(InspectorState::default()));

fn with_state<R>(f: impl FnOnce(&mut InspectorState) -> R) -> R {
    let mut guard = INSPECTOR_STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

fn has_log_lines(tail: Option<&LaunchdLogTail>) -> bool {
    tail.is_some_and(|t| t.status == LogTailStatus::Ok && !t.lines.is_empty())
}

pub(super) fn is_inspector_expanded(path: &str) -> bool {
    with_state(|s| s.expanded.contains(path))
}

pub(super) fn toggle_inspector_expanded(path: &str) -> bool {
    with_state(|s| {
        if s.expanded.remove(path) {
            false
        } else {
            s.expanded.insert(path.into());
            true
        }
    })
}

pub(super) fn is_inspector_loading(path: &str) -> bool {
    with_state(|s| s.loading.contains(path))
}

pub(super) fn inspector_cached_result(path: &str) -> Option<Result<StartupDetailSnapshot, String>> {
    with_state(|s| s.cache.get(path).cloned())
}

pub(super) fn active_log_tab(path: &str) -> LogStreamTab {
    with_state(|s| s.tabs.get(path).copied().unwrap_or_default())
}

pub(super) fn set_active_log_tab(path: &str, tab: LogStreamTab) {
    with_state(|s| {
        s.tabs.insert(path.into(), tab);
    });
}

pub(super) fn begin_inspect_load(path: &str, force_refresh: bool) -> bool {
    with_state(|s| {
        if s.loading.contains(path) || (!force_refresh && s.cache.contains_key(path)) {
            return false;
        }
        s.loading.insert(path.into());
        true
    })
}

pub(super) fn finish_inspect_load(path: &str, res: Result<StartupDetailSnapshot, String>) {
    with_state(|s| {
        s.loading.remove(path);
        if let Ok(ref snap) = res
            && !s.tabs.contains_key(path)
        {
            let tab = if !has_log_lines(snap.stdout_tail.as_ref())
                && has_log_lines(snap.stderr_tail.as_ref())
            {
                LogStreamTab::Stderr
            } else {
                LogStreamTab::Stdout
            };
            s.tabs.insert(path.into(), tab);
        }
        s.cache.insert(path.into(), res);
    });
}

fn log_tab_chip_suffix(tail: Option<&LaunchdLogTail>, loc: Locale) -> String {
    let Some(t) = tail else {
        return pick_for(loc, "未配置", "Unset").into();
    };
    let (zh, en) = match &t.status {
        LogTailStatus::Ok if t.lines.is_empty() => ("空", "Empty"),
        LogTailStatus::Ok => return format_size(t.file_size_bytes),
        LogTailStatus::NotConfigured => ("未配置", "Unset"),
        LogTailStatus::NotFound => ("缺失", "Missing"),
        LogTailStatus::PermissionDenied => ("无权限", "Denied"),
        LogTailStatus::UnsafePath => ("已拦截", "Blocked"),
        LogTailStatus::ReadError(_) => ("错误", "Error"),
    };
    pick_for(loc, zh, en).into()
}

fn log_status_message(tail: Option<&LaunchdLogTail>, stream: LogStreamTab, loc: Locale) -> String {
    let key = if stream == LogStreamTab::Stdout {
        "StandardOutPath"
    } else {
        "StandardErrorPath"
    };
    let unconfigured = || match loc {
        Locale::ZhHans => format!("plist 未配置 {key} 日志路径。"),
        Locale::En => format!("{key} is not configured in this plist."),
    };
    let Some(t) = tail else { return unconfigured() };
    match &t.status {
        LogTailStatus::Ok if t.lines.is_empty() => pick_for(loc, "日志文件当前为空（0 字节或暂无可显示日志行）。", "Log file is currently empty.").into(),
        LogTailStatus::Ok => String::new(),
        LogTailStatus::NotConfigured => unconfigured(),
        LogTailStatus::NotFound => pick_for(loc, "日志文件尚未生成或已被移除。", "Log file does not exist yet.").into(),
        LogTailStatus::PermissionDenied => pick_for(loc, "权限不足，无法读取该日志文件（可能为系统级守护进程日志）。", "Permission denied reading this log file.").into(),
        LogTailStatus::UnsafePath => pick_for(loc, "出于安全策略已拦截：拒绝符号链接、相对路径、路径穿越或非常规文件。", "Blocked by safety policy: symlinks, relative paths, traversal, or non-regular files are refused.").into(),
        LogTailStatus::ReadError(err) => match loc {
            Locale::ZhHans => format!("读取日志失败：{err}"),
            Locale::En => format!("Failed to read log: {err}"),
        },
    }
}

fn log_meta_caption(tail: Option<&LaunchdLogTail>, loc: Locale) -> Option<String> {
    let t = tail?;
    if t.path.is_empty() {
        return None;
    }
    let sz = format_size(t.file_size_bytes);
    match (&t.status, loc) {
        (LogTailStatus::Ok, Locale::ZhHans) if t.truncated => Some(format!(
            "{} · {sz} · 仅显示末尾 {} 行",
            t.path, DEFAULT_LOG_TAIL_LINES
        )),
        (LogTailStatus::Ok, Locale::En) if t.truncated => Some(format!(
            "{} · {sz} · showing last {} lines",
            t.path, DEFAULT_LOG_TAIL_LINES
        )),
        (LogTailStatus::Ok, _) => Some(format!("{} · {sz}", t.path)),
        _ => Some(t.path.clone()),
    }
}

fn revealable_log_path(tail: Option<&LaunchdLogTail>) -> Option<String> {
    let t = tail?;
    (!t.path.is_empty()
        && matches!(
            t.status,
            LogTailStatus::Ok | LogTailStatus::PermissionDenied
        ))
    .then(|| t.path.clone())
}

fn row_between() -> Div {
    div().flex().items_center().justify_between().gap(px(8.0))
}
fn row_gap(gap: f32) -> Div {
    div().flex().items_center().gap(px(gap))
}
fn mono_box(p: Palette) -> Div {
    div()
        .w_full()
        .rounded(px(6.0))
        .border_1()
        .border_color(p.border)
        .font_family("Menlo")
}

fn txt(sz: f32, fg: Rgba, s: impl Into<String>) -> Div {
    div().text_size(px(sz)).text_color(fg).child(s.into())
}

#[derive(Clone, Copy)]
enum BtnKind {
    Flat,
    Active,
    Disabled,
    TabActive,
    TabIdle,
}

fn btn(
    id: impl Into<ElementId>,
    label: impl Into<String>,
    kind: BtnKind,
    p: Palette,
) -> Stateful<Div> {
    let active = matches!(kind, BtnKind::Active | BtnKind::TabActive);
    let disabled = matches!(kind, BtnKind::Disabled);
    let fg = if active {
        p.accent_text
    } else if disabled {
        p.text_subtle
    } else {
        p.text_muted
    };
    let weight = if active {
        FontWeight::MEDIUM
    } else {
        FontWeight::NORMAL
    };
    let el = div()
        .id(id.into())
        .flex_shrink_0()
        .whitespace_nowrap()
        .px(px(8.5))
        .py(px(3.5))
        .border_1()
        .border_color(if active { p.accent } else { p.border })
        .bg(if active { p.accent_soft } else { p.surface })
        .text_size(px(11.0))
        .font_weight(weight)
        .text_color(fg)
        .when(!disabled, |d| {
            d.cursor_pointer().hover(move |s| {
                if active {
                    s
                } else {
                    s.border_color(p.accent).text_color(p.text)
                }
            })
        })
        .child(label.into());
    if matches!(kind, BtnKind::TabActive | BtnKind::TabIdle) {
        el.rounded_full()
    } else {
        el.rounded(px(6.0))
    }
}

fn insp_btn(tag: &str, path: &str, label: &str, kind: BtnKind, p: Palette) -> Stateful<Div> {
    btn(
        SharedString::from(format!("startup-insp-{tag}-{path}")),
        label,
        kind,
        p,
    )
}

fn copy_and_toast(
    view: &mut AppCycleView,
    text: &str,
    ok_msg: String,
    cx: &mut Context<AppCycleView>,
) {
    match copy_text_to_clipboard(text) {
        Ok(()) => view.set_toast(ok_msg, cx),
        Err(err) => view.set_toast(err, cx),
    }
}

fn render_trigger_capsules(
    snap: &StartupDetailSnapshot,
    p: Palette,
    loc: Locale,
) -> impl IntoElement {
    let info = &snap.inspection;
    let mut items: Vec<(String, Rgba, Rgba)> = vec![match info.run_at_load {
        Some(true) => ("RunAtLoad: true".into(), p.success_soft, p.success),
        Some(false) => ("RunAtLoad: false".into(), p.track, p.text_muted),
        None => (
            pick_for(loc, "RunAtLoad: 未配置", "RunAtLoad: Unset").into(),
            p.track,
            p.text_subtle,
        ),
    }];
    if let Some(ka) = info.keep_alive.as_ref() {
        items.push((format!("KeepAlive: {ka}"), p.accent_soft, p.accent_text));
    }
    if let Some(secs) = info.start_interval_secs {
        items.push((
            format!("StartInterval: {secs}{}", pick_for(loc, " 秒", "s")),
            p.warning_soft,
            p.warning,
        ));
    }
    if let Some(cal) = info.start_calendar_interval.as_ref() {
        items.push((
            format!("{}: {cal}", pick_for(loc, "定时触发", "Calendar")),
            p.warning_soft,
            p.warning,
        ));
    }
    if let Some(wd) = info.working_directory.as_ref() {
        items.push((
            format!("{}: {wd}", pick_for(loc, "工作目录", "Cwd")),
            p.surface,
            p.text_muted,
        ));
    }
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0))
        .children(items.into_iter().map(|(l, bg, fg)| badge(l, bg, fg)))
}

impl AppCycleView {
    pub(super) fn trigger_startup_inspect(
        &self,
        plist_path: String,
        force_refresh: bool,
        cx: &mut Context<Self>,
    ) {
        if !begin_inspect_load(&plist_path, force_refresh) {
            return;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            let path_bg = plist_path.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    inspect_startup_item_with_logs(&PathBuf::from(path_bg), DEFAULT_LOG_TAIL_LINES)
                })
                .await;
            finish_inspect_load(&plist_path, res);
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    pub(super) fn render_startup_inspect_btn(
        &self,
        id: usize,
        plist_path: &str,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let loc = current_locale();
        let expanded = is_inspector_expanded(plist_path);
        let path_owned = plist_path.to_string();
        let label = if expanded {
            pick_for(loc, "收起", "Hide")
        } else {
            pick_for(loc, "检视", "Inspect")
        };
        let kind = if expanded {
            BtnKind::Active
        } else {
            BtnKind::Flat
        };
        btn(("startup-inspect", id), label, kind, p)
            .when(!expanded, |d| d.bg(p.surface_elevated))
            .on_click(cx.listener(move |this, _, _, cx| {
                if toggle_inspector_expanded(&path_owned) {
                    this.trigger_startup_inspect(path_owned.clone(), false, cx);
                }
                cx.notify();
            }))
    }

    pub(super) fn render_startup_inspector_drawer(
        &self,
        plist_path: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = self.p();
        let loc = current_locale();
        let loading = is_inspector_loading(plist_path);
        let cached = inspector_cached_result(plist_path);
        let tab = active_log_tab(plist_path);
        let snap_opt = cached.as_ref().and_then(|r| r.as_ref().ok()).cloned();
        let header =
            self.render_drawer_header(plist_path, loading, snap_opt.as_ref(), tab, p, loc, cx);
        let drawer = div()
            .id(SharedString::from(format!(
                "startup-insp-drawer-{plist_path}"
            )))
            .w_full()
            .rounded(px(9.0))
            .bg(p.surface_elevated)
            .border_1()
            .border_color(p.border)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(header);

        if loading && snap_opt.is_none() {
            let hint = pick_for(
                loc,
                "正在解析 plist 参数并读取尾部日志…",
                "Inspecting plist configuration and reading tail logs…",
            );
            return drawer.child(txt(11.5, p.text_muted, hint));
        }
        match cached {
            Some(Err(err)) => drawer.child(txt(11.5, p.danger, err)),
            Some(Ok(snap)) => drawer
                .child(render_trigger_capsules(&snap, p, loc))
                .child(self.render_command_block(plist_path, &snap, p, loc, cx))
                .child(self.render_log_viewer(plist_path, &snap, tab, p, loc, cx)),
            None => drawer,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn render_drawer_header(
        &self,
        plist_path: &str,
        loading: bool,
        snap: Option<&StartupDetailSnapshot>,
        tab: LogStreamTab,
        p: Palette,
        loc: Locale,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let refresh_path = plist_path.to_string();
        let active_tail = snap.and_then(|s| {
            if tab == LogStreamTab::Stdout {
                s.stdout_tail.as_ref()
            } else {
                s.stderr_tail.as_ref()
            }
        });
        let reveal_target = revealable_log_path(active_tail);
        let diag_snap = snap.cloned();
        let kind = |dis: bool| {
            if dis {
                BtnKind::Disabled
            } else {
                BtnKind::Flat
            }
        };
        let r_lbl = if loading {
            pick_for(loc, "刷新中…", "Refreshing…")
        } else {
            pick_for(loc, "刷新日志", "Refresh")
        };

        let refresh_btn = insp_btn("refresh", plist_path, r_lbl, kind(loading), p).on_click(
            cx.listener(move |this, _, _, cx| {
                if !is_inspector_loading(&refresh_path) {
                    this.trigger_startup_inspect(refresh_path.clone(), true, cx);
                }
            }),
        );
        let reveal_btn = insp_btn(
            "reveal",
            plist_path,
            pick_for(loc, "定位日志", "Reveal"),
            kind(reveal_target.is_none()),
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(ref target) = reveal_target
                && let Err(err) = reveal_in_finder(target)
            {
                this.set_toast(err, cx);
            }
        }));
        let copy_diag_btn = insp_btn(
            "copy-diag",
            plist_path,
            pick_for(loc, "复制排障单", "Copy Diag"),
            kind(diag_snap.is_none()),
            p,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            let Some(ref snap) = diag_snap else { return };
            let l = current_locale();
            let msg = match l {
                Locale::ZhHans => format!("已复制 {} 的完整排障单到剪贴板", snap.inspection.label),
                Locale::En => format!(
                    "Copied diagnostics for {} to clipboard",
                    snap.inspection.label
                ),
            };
            copy_and_toast(this, &format_startup_detail_markdown(snap, l), msg, cx);
        }));

        let title = txt(
            11.5,
            p.text,
            pick_for(loc, "launchd 深度检视", "launchd Inspector"),
        )
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap();
        let path_el = txt(11.0, p.text_subtle, plist_path)
            .flex_1()
            .min_w(px(0.0))
            .overflow_hidden()
            .whitespace_nowrap();
        row_between()
            .child(
                row_gap(8.0)
                    .flex_1()
                    .min_w(px(0.0))
                    .child(title)
                    .child(path_el),
            )
            .child(
                row_gap(6.0)
                    .flex_shrink_0()
                    .child(refresh_btn)
                    .child(reveal_btn)
                    .child(copy_diag_btn),
            )
            .into_any_element()
    }

    fn render_command_block(
        &self,
        plist_path: &str,
        snap: &StartupDetailSnapshot,
        p: Palette,
        loc: Locale,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cmd_opt = snap.inspection.command_line.clone();
        let fallback = pick_for(
            loc,
            "未声明 Program / ProgramArguments",
            "No Program or ProgramArguments declared",
        )
        .to_string();
        let label = txt(
            11.0,
            p.text_muted,
            pick_for(loc, "启动命令行", "Command Line"),
        )
        .font_weight(FontWeight::MEDIUM);
        let header = row_between()
            .child(label)
            .when_some(cmd_opt.clone(), |d, cmd| {
                let b = insp_btn(
                    "copy-cmd",
                    plist_path,
                    pick_for(loc, "复制命令", "Copy Cmd"),
                    BtnKind::Flat,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    let msg = pick_for(
                        current_locale(),
                        "已复制启动命令到剪贴板",
                        "Copied command line to clipboard",
                    )
                    .into();
                    copy_and_toast(this, &cmd, msg, cx);
                }));
                d.child(b)
            });
        let body = mono_box(p).px(px(9.0)).py(px(7.0)).bg(p.surface).child(txt(
            11.0,
            if cmd_opt.is_some() {
                p.text
            } else {
                p.text_subtle
            },
            cmd_opt.unwrap_or(fallback),
        ));
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(header)
            .child(body)
    }

    fn render_log_viewer(
        &self,
        plist_path: &str,
        snap: &StartupDetailSnapshot,
        tab: LogStreamTab,
        p: Palette,
        loc: Locale,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let active_tail = if tab == LogStreamTab::Stdout {
            snap.stdout_tail.as_ref()
        } else {
            snap.stderr_tail.as_ref()
        };
        let tabs = [
            (
                LogStreamTab::Stdout,
                "tab-out",
                "stdout",
                snap.stdout_tail.as_ref(),
            ),
            (
                LogStreamTab::Stderr,
                "tab-err",
                "stderr",
                snap.stderr_tail.as_ref(),
            ),
        ]
        .into_iter()
        .map(|(stream, tag, title, tail)| {
            let p_tab = plist_path.to_string();
            let kind = if tab == stream {
                BtnKind::TabActive
            } else {
                BtnKind::TabIdle
            };
            let lbl = format!("{title} · {}", log_tab_chip_suffix(tail, loc));
            insp_btn(tag, plist_path, &lbl, kind, p).on_click(cx.listener(move |_, _, _, cx| {
                set_active_log_tab(&p_tab, stream);
                cx.notify();
            }))
        });
        let bar = row_between()
            .flex_wrap()
            .child(row_gap(6.0).children(tabs))
            .when_some(log_meta_caption(active_tail, loc), |d, cap| {
                d.child(txt(10.5, p.text_subtle, cap).overflow_hidden())
            });

        let scroll_id = SharedString::from(format!("startup-insp-log-scroll-{plist_path}"));
        let mut log_box = mono_box(p)
            .id(scroll_id)
            .max_h(px(180.0))
            .overflow_y_scroll()
            .bg(p.bg)
            .p(px(8.0))
            .flex()
            .flex_col()
            .gap(px(2.0));
        if let Some(tail) = active_tail
            && tail.status == LogTailStatus::Ok
            && !tail.lines.is_empty()
        {
            log_box = log_box.children(tail.lines.iter().map(|l| txt(10.5, p.text, l)));
        } else {
            let is_err = active_tail.is_some_and(|t| {
                matches!(
                    t.status,
                    LogTailStatus::PermissionDenied
                        | LogTailStatus::UnsafePath
                        | LogTailStatus::ReadError(_)
                )
            });
            log_box = log_box.child(txt(
                11.0,
                if is_err { p.danger } else { p.text_subtle },
                log_status_message(active_tail, tab, loc),
            ));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(bar)
            .child(log_box)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use appcycle_core::startup::audit::StartupPlistInspection;

    fn tail(
        path: &str,
        status: LogTailStatus,
        lines: Vec<&str>,
        size: u64,
        truncated: bool,
    ) -> LaunchdLogTail {
        LaunchdLogTail {
            path: path.into(),
            status,
            lines: lines.into_iter().map(str::to_string).collect(),
            file_size_bytes: size,
            truncated,
        }
    }

    #[test]
    fn drawer_state_handles_toggle_loading_refresh_and_smart_default_tab() {
        let key = "~/Library/LaunchAgents/com.appcycle.test-inspector-drawer.plist";
        assert!(
            !is_inspector_expanded(key)
                && toggle_inspector_expanded(key)
                && is_inspector_expanded(key)
                && !toggle_inspector_expanded(key)
        );
        assert!(
            begin_inspect_load(key, false)
                && is_inspector_loading(key)
                && !begin_inspect_load(key, false)
                && !begin_inspect_load(key, true)
        );

        let inspection = StartupPlistInspection {
            label: "com.example.agent".into(),
            path: key.into(),
            command_line: Some("/usr/local/bin/agent".into()),
            run_at_load: Some(true),
            keep_alive: Some("true".into()),
            start_interval_secs: None,
            start_calendar_interval: None,
            working_directory: Some("/tmp".into()),
            stdout_path: Some("/tmp/out.log".into()),
            stderr_path: Some("/tmp/err.log".into()),
            xml_excerpt: "<plist/>".into(),
        };
        let snap = StartupDetailSnapshot {
            inspection,
            stdout_tail: Some(tail("/tmp/out.log", LogTailStatus::Ok, vec![], 0, false)),
            stderr_tail: Some(tail(
                "/tmp/err.log",
                LogTailStatus::Ok,
                vec!["fatal error"],
                12,
                false,
            )),
        };
        finish_inspect_load(key, Ok(snap.clone()));
        assert!(!is_inspector_loading(key) && inspector_cached_result(key) == Some(Ok(snap)));
        assert_eq!(active_log_tab(key), LogStreamTab::Stderr);

        set_active_log_tab(key, LogStreamTab::Stdout);
        assert_eq!(active_log_tab(key), LogStreamTab::Stdout);
        assert!(!begin_inspect_load(key, false) && begin_inspect_load(key, true));
        finish_inspect_load(key, Err("temp failure".into()));
        assert_eq!(active_log_tab(key), LogStreamTab::Stdout);
    }

    #[test]
    fn bilingual_log_helpers_cover_all_statuses() {
        let missing = tail(
            "~/Library/Logs/missing.log",
            LogTailStatus::NotFound,
            vec![],
            0,
            false,
        );
        assert_eq!(log_tab_chip_suffix(Some(&missing), Locale::ZhHans), "缺失");
        assert_eq!(log_tab_chip_suffix(Some(&missing), Locale::En), "Missing");
        assert!(revealable_log_path(Some(&missing)).is_none());
        assert!(
            log_status_message(Some(&missing), LogStreamTab::Stdout, Locale::ZhHans)
                .contains("尚未生成")
        );

        let ok_trunc = tail(
            "~/Library/Logs/app.log",
            LogTailStatus::Ok,
            vec!["ready"],
            2048,
            true,
        );
        assert_eq!(
            revealable_log_path(Some(&ok_trunc)).as_deref(),
            Some("~/Library/Logs/app.log")
        );
        assert!(
            log_meta_caption(Some(&ok_trunc), Locale::ZhHans)
                .is_some_and(|c| c.contains("仅显示末尾 40 行"))
        );
        assert!(
            log_meta_caption(Some(&ok_trunc), Locale::En)
                .is_some_and(|c| c.contains("showing last 40 lines"))
        );

        let unsafe_tail = tail("/tmp/link.log", LogTailStatus::UnsafePath, vec![], 0, false);
        assert!(
            log_status_message(Some(&unsafe_tail), LogStreamTab::Stderr, Locale::En)
                .contains("safety policy")
        );
    }
}
