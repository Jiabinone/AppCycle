//! 本地端口雷达扩展操作：暴露面快筛、语义徽章、`lsof` 复制、Markdown / JSON 导出与两段式批量释放。

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use appcycle_core::fs_utils::shorten_home;
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::runtime::ports_exposure::{
    BatchPortTarget, PortExposure, PortExposureFilter, PortExposureSummary, classify_port_exposure,
    filter_ports_by_exposure, format_port_lsof_command, select_batch_release_targets,
    summarize_port_exposures,
};
use appcycle_core::runtime::{
    ListeningPortItem, export_ports_json, format_ports_markdown, port_browser_url,
    terminate_single_process,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, div, px, rgb,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};
use crate::theme::Palette;
use crate::ui::badge;

const BATCH_ARM_TIMEOUT: Duration = Duration::from_secs(5);

static EXPOSURE_FILTER_STATE: AtomicU8 = AtomicU8::new(0);
static BATCH_RELEASE_RUNNING: AtomicBool = AtomicBool::new(false);
type BatchArmKey = (PortExposureFilter, Vec<BatchPortTarget>);
type BatchArm = Option<(BatchArmKey, Instant)>;
static BATCH_RELEASE_ARMED: LazyLock<Mutex<BatchArm>> = LazyLock::new(|| Mutex::new(None));

fn lock_batch_arm() -> std::sync::MutexGuard<'static, BatchArm> {
    BATCH_RELEASE_ARMED
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(super) fn current_exposure_filter() -> PortExposureFilter {
    match EXPOSURE_FILTER_STATE.load(Ordering::Acquire) {
        1 => PortExposureFilter::LanExposedOnly,
        2 => PortExposureFilter::LoopbackOnly,
        _ => PortExposureFilter::All,
    }
}

fn set_exposure_filter(filter: PortExposureFilter) {
    let raw = match filter {
        PortExposureFilter::All => 0,
        PortExposureFilter::LanExposedOnly => 1,
        PortExposureFilter::LoopbackOnly => 2,
    };
    EXPOSURE_FILTER_STATE.store(raw, Ordering::Release);
    *lock_batch_arm() = None;
}

fn is_arm_active_at(slot: &BatchArm, key: &BatchArmKey, now: Instant) -> bool {
    slot.as_ref().is_some_and(|(armed_key, armed_at)| {
        armed_key == key && now.saturating_duration_since(*armed_at) < BATCH_ARM_TIMEOUT
    })
}

fn is_currently_armed(key: &BatchArmKey) -> bool {
    let mut guard = lock_batch_arm();
    let active = is_arm_active_at(&guard, key, Instant::now());
    if !active {
        *guard = None;
    }
    active
}

fn arm_or_consume_batch_release(key: &BatchArmKey, now: Instant) -> bool {
    let mut guard = lock_batch_arm();
    if is_arm_active_at(&guard, key, now) {
        *guard = None;
        true
    } else {
        *guard = Some((key.clone(), now));
        false
    }
}

fn clear_expired_batch_arm(key: &BatchArmKey, now: Instant) {
    let mut guard = lock_batch_arm();
    if let Some((armed_key, armed_at)) = guard.as_ref()
        && armed_key == key
        && now.saturating_duration_since(*armed_at) >= BATCH_ARM_TIMEOUT
    {
        *guard = None;
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct BatchReleaseOutcome {
    released: usize,
    skipped: usize,
    failed: usize,
    first_err: Option<String>,
}

fn is_skip_error(err: &str) -> bool {
    let lower = err.to_lowercase();
    [
        "reused",
        "protected",
        "another system user",
        "复用",
        "保护",
        "其他系统用户",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

fn run_batch_release_targets(targets: Vec<BatchPortTarget>) -> BatchReleaseOutcome {
    let mut out = BatchReleaseOutcome::default();
    for target in targets {
        if !target.has_valid_identity() {
            out.skipped += 1;
            continue;
        }
        match terminate_single_process(
            target.pid,
            Some(target.start_tvsec),
            &target.exe_path,
            &target.process_name,
            false,
        ) {
            Ok(()) => out.released += 1,
            Err(e) if is_skip_error(&e) => out.skipped += 1,
            Err(e) => {
                out.failed += 1;
                if out.first_err.is_none() {
                    out.first_err = Some(e);
                }
            }
        }
    }
    out
}

fn format_batch_release_toast(out: &BatchReleaseOutcome, loc: Locale) -> String {
    if out.released == 0
        && out.failed > 0
        && let Some(ref err) = out.first_err
    {
        return match loc {
            Locale::ZhHans => format!("批量释放端口失败：{err}"),
            Locale::En => format!("Batch port release failed: {err}"),
        };
    }
    match loc {
        Locale::ZhHans => format!(
            "已优雅释放 {} 个监听进程（跳过 {} · 失败 {}）",
            out.released, out.skipped, out.failed
        ),
        Locale::En => format!(
            "Gracefully released {} listening processes (Skipped {} · Failed {})",
            out.released, out.skipped, out.failed
        ),
    }
}

fn exposure_filter_chip_label(
    filter: PortExposureFilter,
    summary: &PortExposureSummary,
    loc: Locale,
) -> String {
    match filter {
        PortExposureFilter::All => pick_for(loc, "全部暴露面", "All").to_string(),
        PortExposureFilter::LanExposedOnly => {
            let n = summary.lan_exposed_count + summary.interface_bound_count;
            format!("{} ({n})", pick_for(loc, "仅局域网暴露", "LAN Exposed"))
        }
        PortExposureFilter::LoopbackOnly => {
            let n = summary.loopback_count;
            format!("{} ({n})", pick_for(loc, "仅本机回环", "Loopback"))
        }
    }
}

fn is_safe_http_url(url: &str) -> bool {
    let rest = if let Some(r) = url.strip_prefix("http://") {
        r
    } else if let Some(r) = url.strip_prefix("https://") {
        r
    } else {
        return false;
    };
    !rest.is_empty() && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

impl AppCycleView {
    pub(super) fn filtered_listening_port_refs(&self) -> Vec<&ListeningPortItem> {
        let q = self
            .runtime
            .search
            .query
            .trim()
            .trim_start_matches(':')
            .to_lowercase();
        let cat = self.runtime.port_filter;
        let base: Vec<&ListeningPortItem> = self
            .runtime
            .snapshot
            .ports
            .iter()
            .filter(|pt| {
                if !cat.matches(pt.port) {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                pt.port.to_string().contains(&q)
                    || pt.process_name.to_lowercase().contains(&q)
                    || pt.pid.to_string().contains(&q)
                    || pt
                        .project_cwd
                        .as_deref()
                        .is_some_and(|c| c.to_lowercase().contains(&q))
                    || pt
                        .host_family_name
                        .as_deref()
                        .is_some_and(|h| h.to_lowercase().contains(&q))
            })
            .collect();
        filter_ports_by_exposure(&base, current_exposure_filter())
    }

    fn copy_ports_markdown_action(&mut self, cx: &mut Context<Self>) {
        let ports: Vec<ListeningPortItem> = self
            .filtered_listening_port_refs()
            .into_iter()
            .cloned()
            .collect();
        if ports.is_empty() {
            return;
        }
        let loc = current_locale();
        let md = format_ports_markdown(&ports, loc);
        match copy_to_clipboard(&md) {
            Ok(()) => self.set_toast(
                pick_for(
                    loc,
                    "已复制端口清单 (Markdown) 到剪贴板",
                    "Copied listening ports Markdown report to clipboard",
                ),
                cx,
            ),
            Err(e) => self.set_toast(
                format!(
                    "{}{e}",
                    pick_for(loc, "复制端口清单失败：", "Failed to copy ports report: ")
                ),
                cx,
            ),
        }
    }

    fn export_ports_json_action(&mut self, cx: &mut Context<Self>) {
        let ports: Vec<ListeningPortItem> = self
            .filtered_listening_port_refs()
            .into_iter()
            .cloned()
            .collect();
        if ports.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { export_ports_json(&ports) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                let msg = match res {
                    Ok(path) => {
                        let disp = shorten_home(Path::new(&path));
                        format!(
                            "{}{disp}",
                            pick_for(loc, "已导出端口清单至 ", "Exported ports report to ")
                        )
                    }
                    Err(e) => {
                        format!(
                            "{}{e}",
                            pick_for(loc, "导出端口清单失败：", "Failed to export ports report: ")
                        )
                    }
                };
                view.set_toast(msg, cx);
            });
        })
        .detach();
    }

    fn open_port_url_action(&mut self, url: &str, cx: &mut Context<Self>) {
        let loc = current_locale();
        if !is_safe_http_url(url) {
            self.set_toast(
                pick_for(
                    loc,
                    "无效或不安全的本地服务地址",
                    "Invalid or unsafe local service URL",
                ),
                cx,
            );
            return;
        }
        let msg = match Command::new("/usr/bin/open").arg(url).spawn() {
            Ok(_) => match loc {
                Locale::ZhHans => format!("已在浏览器打开 {url}"),
                Locale::En => format!("Opened {url} in browser"),
            },
            Err(e) => format!(
                "{}{e}",
                pick_for(loc, "打开浏览器失败：", "Failed to open browser: ")
            ),
        };
        self.set_toast(msg, cx);
    }

    fn execute_batch_release_ports(
        &mut self,
        targets: Vec<BatchPortTarget>,
        cx: &mut Context<Self>,
    ) {
        if targets.is_empty() || BATCH_RELEASE_RUNNING.swap(true, Ordering::AcqRel) {
            return;
        }
        cx.notify();

        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move { run_batch_release_targets(targets) })
                .await;

            let _ = this.update(cx, |view, cx| {
                BATCH_RELEASE_RUNNING.store(false, Ordering::Release);
                let loc = current_locale();
                view.set_toast(format_batch_release_toast(&outcome, loc), cx);
                view.refresh_runtime_now(true, cx);
            });
        })
        .detach();
    }

    pub(super) fn render_ports_exposure_filter_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let summary = summarize_port_exposures(&self.runtime.snapshot.ports);
        let active_filter = current_exposure_filter();
        let has_lan = summary.lan_exposed_count > 0;
        let filters = [
            PortExposureFilter::All,
            PortExposureFilter::LanExposedOnly,
            PortExposureFilter::LoopbackOnly,
        ];

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.0))
            .children(filters.into_iter().enumerate().map(|(i, f)| {
                let active = active_filter == f;
                let warn_pill = f == PortExposureFilter::LanExposedOnly && has_lan;
                let (bg, border, fg) = if active {
                    if warn_pill {
                        (p.warning_soft, p.warning, p.warning)
                    } else {
                        (p.accent_soft, p.accent, p.accent_text)
                    }
                } else if warn_pill {
                    (p.surface, p.warning, p.warning)
                } else {
                    (p.surface, p.border, p.text_muted)
                };

                div()
                    .id(("port-exposure-chip", i))
                    .cursor_pointer()
                    .whitespace_nowrap()
                    .px(px(9.0))
                    .py(px(4.0))
                    .rounded(px(999.0))
                    .bg(bg)
                    .border_1()
                    .border_color(border)
                    .when(warn_pill, |d| d.font_weight(FontWeight::MEDIUM))
                    .text_size(px(11.0))
                    .text_color(fg)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        set_exposure_filter(f);
                        cx.notify();
                    }))
                    .child(exposure_filter_chip_label(f, &summary, loc))
            }))
            .into_any_element()
    }

    pub(super) fn render_ports_batch_release_button(
        &self,
        targets: &[BatchPortTarget],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let count = targets.len();
        let running = BATCH_RELEASE_RUNNING.load(Ordering::Acquire);
        let key = (current_exposure_filter(), targets.to_vec());
        let enabled = !running && count > 0;
        let armed = is_currently_armed(&key) && enabled;

        let label = if running {
            pick_for(loc, "释放中…", "Releasing…").to_string()
        } else if armed {
            match loc {
                Locale::ZhHans => format!("确认释放 {count} 个进程？"),
                Locale::En => format!("Confirm Release {count}?"),
            }
        } else {
            match loc {
                Locale::ZhHans => format!("批量释放 ({count})"),
                Locale::En => format!("Release ({count})"),
            }
        };

        let (bg, border, fg) = if armed {
            (p.danger, p.danger, rgb(0xffffff))
        } else if enabled {
            (p.warning_soft, p.warning, p.warning)
        } else {
            (p.surface, p.border, p.text_subtle)
        };

        div()
            .id("ports-batch-release-btn")
            .whitespace_nowrap()
            .px(px(9.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_size(px(11.0))
            .when(armed, |d| d.font_weight(FontWeight::MEDIUM))
            .text_color(fg)
            .when(!enabled, |d| d.opacity(0.45))
            .when(enabled, |d| {
                d.cursor_pointer()
                    .hover(|s| {
                        if armed {
                            s.bg(p.danger).text_color(rgb(0xffffff))
                        } else {
                            s.bg(p.danger_soft)
                                .border_color(p.danger)
                                .text_color(p.danger)
                        }
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let list = this.filtered_listening_port_refs();
                        let current = select_batch_release_targets(&list);
                        if key.0 != current_exposure_filter() || key.1 != current {
                            *lock_batch_arm() = None;
                            cx.notify();
                            return;
                        }
                        if arm_or_consume_batch_release(&key, Instant::now()) && armed {
                            this.execute_batch_release_ports(current, cx);
                        } else {
                            let expire_key = key.clone();
                            cx.notify();
                            cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(BATCH_ARM_TIMEOUT).await;
                                clear_expired_batch_arm(&expire_key, Instant::now());
                                let _ = this.update(cx, |_, cx| cx.notify());
                            })
                            .detach();
                        }
                    }))
            })
            .child(label)
            .into_any_element()
    }

    pub(super) fn render_port_exposure_badge(&self, pt: &ListeningPortItem) -> AnyElement {
        let loc = current_locale();
        let p = self.p();
        let (label, bg, fg) = match classify_port_exposure(&pt.bind_addr) {
            PortExposure::LanExposed => (
                format!("{} · {}", pick_for(loc, "局域网", "LAN"), pt.bind_addr),
                p.warning_soft,
                p.warning,
            ),
            PortExposure::InterfaceBound => (
                format!("{} · {}", pick_for(loc, "网卡", "NIC"), pt.bind_addr),
                p.accent_soft,
                p.accent_text,
            ),
            PortExposure::Loopback => (pt.bind_addr.clone(), p.surface_elevated, p.text_subtle),
        };
        badge(label, bg, fg).into_any_element()
    }

    pub(super) fn render_port_lsof_button(
        &self,
        pid_port_id: usize,
        pt: &ListeningPortItem,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let cmd = format_port_lsof_command(pt.port, pt.protocol);
        div()
            .id(("port-copy-lsof", pid_port_id))
            .cursor_pointer()
            .whitespace_nowrap()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(p.surface)
            .border_1()
            .border_color(p.border_strong)
            .hover(|s| s.bg(p.surface_hover))
            .text_size(px(11.0))
            .text_color(p.text_muted)
            .on_click(cx.listener(move |this, _, _, cx| {
                let loc = current_locale();
                let msg = match copy_to_clipboard(&cmd) {
                    Ok(()) => format!(
                        "{}{cmd}",
                        pick_for(loc, "已复制排障命令：", "Copied lsof command: ")
                    ),
                    Err(e) => format!(
                        "{}{e}",
                        pick_for(loc, "复制命令失败：", "Failed to copy command: ")
                    ),
                };
                this.set_toast(msg, cx);
            }))
            .child("lsof")
            .into_any_element()
    }

    pub(super) fn render_ports_export_actions(
        &self,
        has_ports: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();

        fn export_btn(
            id: &'static str,
            label: &'static str,
            has_ports: bool,
            p: Palette,
        ) -> Stateful<Div> {
            div()
                .id(id)
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(p.surface)
                .border_1()
                .border_color(if has_ports { p.border_strong } else { p.border })
                .text_size(px(11.0))
                .text_color(if has_ports {
                    p.text_muted
                } else {
                    p.text_subtle
                })
                .whitespace_nowrap()
                .when(!has_ports, |d| d.opacity(0.45))
                .when(has_ports, |d| {
                    d.cursor_pointer().hover(|s| {
                        s.bg(p.surface_hover)
                            .border_color(p.accent)
                            .text_color(p.text)
                    })
                })
                .child(label)
        }

        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                export_btn(
                    "ports-copy-md-btn",
                    pick_for(loc, "复制 Markdown", "Copy MD"),
                    has_ports,
                    p,
                )
                .when(has_ports, |d| {
                    d.on_click(cx.listener(|this, _, _, cx| this.copy_ports_markdown_action(cx)))
                }),
            )
            .child(
                export_btn(
                    "ports-export-json-btn",
                    pick_for(loc, "导出 JSON", "Export JSON"),
                    has_ports,
                    p,
                )
                .when(has_ports, |d| {
                    d.on_click(cx.listener(|this, _, _, cx| this.export_ports_json_action(cx)))
                }),
            )
            .into_any_element()
    }

    pub(super) fn render_port_open_button(
        &self,
        pid_port_id: usize,
        pt: &ListeningPortItem,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let url = port_browser_url(pt.port, pt.protocol, &pt.bind_addr)?;
        if !is_safe_http_url(&url) {
            return None;
        }
        let loc = current_locale();
        let p = self.p();
        Some(
            div()
                .id(("port-open-browser", pid_port_id))
                .cursor_pointer()
                .px(px(8.0))
                .py(px(4.0))
                .rounded(px(6.0))
                .bg(p.accent_soft)
                .border_1()
                .border_color(p.accent)
                .hover(|s| s.bg(p.surface_hover))
                .text_size(px(11.0))
                .text_color(p.accent_text)
                .whitespace_nowrap()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open_port_url_action(&url, cx);
                }))
                .child(pick_for(loc, "打开", "Open"))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_http_url_accepts_http_https_and_rejects_injection() {
        assert!(is_safe_http_url("http://localhost:3000"));
        assert!(is_safe_http_url("https://localhost:8443"));
        assert!(is_safe_http_url("http://192.168.1.25:5173"));

        assert!(!is_safe_http_url("http://"));
        assert!(!is_safe_http_url("https://"));
        assert!(!is_safe_http_url("file:///etc/passwd"));
        assert!(!is_safe_http_url("javascript:alert(1)"));
        assert!(!is_safe_http_url("http://localhost:3000\nopen"));
        assert!(!is_safe_http_url("http://localhost:3000 --flag"));
    }

    #[test]
    fn batch_release_arm_expires_after_five_seconds_and_resets_on_filter_change() {
        let t0 = Instant::now();
        let target = BatchPortTarget {
            pid: 77,
            start_tvsec: 10,
            exe_path: "/opt/bin/test".into(),
            process_name: "test".into(),
            ports: vec![8080],
        };
        let key = (PortExposureFilter::LanExposedOnly, vec![target]);
        let mut slot: BatchArm = None;

        assert!(!is_arm_active_at(&slot, &key, t0));
        slot = Some((key.clone(), t0));
        assert!(is_arm_active_at(&slot, &key, t0 + Duration::from_secs(4)));
        assert!(!is_arm_active_at(&slot, &key, t0 + Duration::from_secs(5)));
        assert!(!is_arm_active_at(
            &slot,
            &(PortExposureFilter::All, key.1.clone()),
            t0 + Duration::from_secs(1)
        ));

        set_exposure_filter(PortExposureFilter::All);
        let mut changed = key.clone();
        changed.1[0].start_tvsec += 1;
        assert!(!is_arm_active_at(&slot, &changed, t0));
        assert!(!arm_or_consume_batch_release(&key, t0));
        assert!(arm_or_consume_batch_release(
            &key,
            t0 + Duration::from_secs(2)
        ));
        assert!(!arm_or_consume_batch_release(
            &key,
            t0 + Duration::from_secs(3)
        ));

        set_exposure_filter(PortExposureFilter::LoopbackOnly);
        assert_eq!(current_exposure_filter(), PortExposureFilter::LoopbackOnly);
        assert!(!is_currently_armed(&key));
        set_exposure_filter(PortExposureFilter::All);
    }

    #[test]
    fn batch_release_skips_invalid_targets_and_formats_bilingual_toast() {
        let mk = |pid: u32, start_tvsec: u64, exe: &str, name: &str| BatchPortTarget {
            pid,
            start_tvsec,
            exe_path: exe.to_string(),
            process_name: name.to_string(),
            ports: vec![3000],
        };
        let out = run_batch_release_targets(vec![
            mk(1, 100, "/sbin/launchd", "launchd"),
            mk(500, 0, "/usr/local/bin/node", "node"),
            mk(501, 100, "   ", "vite"),
        ]);
        assert_eq!(
            out,
            BatchReleaseOutcome {
                released: 0,
                skipped: 3,
                failed: 0,
                first_err: None,
            }
        );

        let ok_out = BatchReleaseOutcome {
            released: 2,
            skipped: 1,
            failed: 0,
            first_err: None,
        };
        assert!(format_batch_release_toast(&ok_out, Locale::ZhHans).contains("2 个监听进程"));
        assert!(
            format_batch_release_toast(&ok_out, Locale::En)
                .contains("Gracefully released 2 listening processes")
        );

        let err_out = BatchReleaseOutcome {
            released: 0,
            skipped: 0,
            failed: 1,
            first_err: Some("permission denied".to_string()),
        };
        assert!(format_batch_release_toast(&err_out, Locale::ZhHans).contains("permission denied"));
    }

    #[test]
    fn exposure_filter_chip_labels_align_bilingually() {
        let summary = PortExposureSummary {
            total: 5,
            loopback_count: 2,
            lan_exposed_count: 2,
            interface_bound_count: 1,
            releasable_process_count: 3,
        };
        let cases = [
            (PortExposureFilter::All, Locale::ZhHans, "全部暴露面"),
            (PortExposureFilter::All, Locale::En, "All"),
            (
                PortExposureFilter::LanExposedOnly,
                Locale::ZhHans,
                "仅局域网暴露 (3)",
            ),
            (
                PortExposureFilter::LanExposedOnly,
                Locale::En,
                "LAN Exposed (3)",
            ),
            (
                PortExposureFilter::LoopbackOnly,
                Locale::ZhHans,
                "仅本机回环 (2)",
            ),
            (PortExposureFilter::LoopbackOnly, Locale::En, "Loopback (2)"),
        ];
        for (filter, loc, expected) in cases {
            assert_eq!(exposure_filter_chip_label(filter, &summary, loc), expected);
        }
    }
}
