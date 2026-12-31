use appcycle_core::brew_manage::BrewServiceEntry;
use appcycle_core::brew_manage::diagnostics::{
    BrewServiceDiagnostics, format_brew_service_console_blocks,
    format_brew_service_diagnostics_markdown, inspect_brew_service_diagnostics,
};
use appcycle_core::console_log::append_console_block;
use appcycle_core::i18n::Locale;
use appcycle_core::plist_safe::sanitize_terminal_text;
use appcycle_core::process::copy_to_clipboard;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{current_locale, pick_for};

pub(super) fn brew_service_logs_toast(diag: &BrewServiceDiagnostics, loc: Locale) -> String {
    let name = sanitize_terminal_text(&diag.service_name);
    let has_logs = diag.stdout_tail.is_some() || diag.stderr_tail.is_some();
    if has_logs {
        match loc {
            Locale::ZhHans => format!(
                "已载入 {} 的 plist 参数与尾部日志，请在下方控制台查看",
                name
            ),
            Locale::En => format!(
                "Loaded plist settings and tail logs for {} in Console below",
                name
            ),
        }
    } else {
        let has_plist_data = !diag.program_arguments.is_empty()
            || diag.working_directory.is_some()
            || diag.stdout_path.is_some()
            || diag.stderr_path.is_some()
            || diag.run_at_load.is_some()
            || diag.keep_alive.is_some();
        if has_plist_data {
            match loc {
                Locale::ZhHans => format!("已载入 {} 的 plist 参数（未检测到可读日志文件）", name),
                Locale::En => format!(
                    "Loaded plist settings for {} (no readable log file found)",
                    name
                ),
            }
        } else {
            match loc {
                Locale::ZhHans => {
                    format!("未找到 {} 的可读 plist 或日志，详情已写入下方控制台", name)
                }
                Locale::En => format!(
                    "No readable plist or log found for {}; details logged in Console below",
                    name
                ),
            }
        }
    }
}

pub(super) fn brew_service_copy_diag_toast(
    service_name: &str,
    result: &Result<(), String>,
    loc: Locale,
) -> String {
    let name = sanitize_terminal_text(service_name);
    match result {
        Ok(()) => match loc {
            Locale::ZhHans => format!("已复制 {} 的服务诊断单到剪贴板（Markdown）", name),
            Locale::En => format!("Copied Markdown diagnostics for {} to clipboard", name),
        },
        Err(e) => match loc {
            Locale::ZhHans => format!("复制 {} 诊断单失败：{}", name, e),
            Locale::En => format!("Failed to copy diagnostics for {}: {}", name, e),
        },
    }
}

impl AppCycleView {
    pub(crate) fn trigger_brew_service_logs(
        &mut self,
        entry: BrewServiceEntry,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            let diag = cx
                .background_executor()
                .spawn(async move { inspect_brew_service_diagnostics(&entry) })
                .await;
            let _ = this.update(cx, |view, cx| {
                let loc = current_locale();
                let (info_block, err_block) = format_brew_service_console_blocks(&diag, loc);
                let tag = format!("Brew:{}", sanitize_terminal_text(&diag.service_name));
                if !info_block.trim().is_empty() {
                    append_console_block(&tag, &info_block, false);
                }
                if !err_block.trim().is_empty() {
                    append_console_block(&tag, &err_block, true);
                }
                view.roadmap.console_open = true;
                view.set_toast(brew_service_logs_toast(&diag, loc), cx);
            });
        })
        .detach();
    }

    pub(crate) fn trigger_copy_brew_service_diag(
        &mut self,
        entry: BrewServiceEntry,
        cx: &mut Context<Self>,
    ) {
        let loc = current_locale();
        let service_name = entry.name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let diag = inspect_brew_service_diagnostics(&entry);
                    let md = format_brew_service_diagnostics_markdown(&diag, loc);
                    copy_to_clipboard(&md)
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                let cur_loc = current_locale();
                view.set_toast(
                    brew_service_copy_diag_toast(&service_name, &res, cur_loc),
                    cx,
                );
            });
        })
        .detach();
    }

    pub(crate) fn render_brew_service_diag_buttons(
        &self,
        idx: usize,
        svc: &BrewServiceEntry,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.p();
        let loc = current_locale();
        let entry_logs = svc.clone();
        let entry_diag = svc.clone();
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(6.0))
            .child(
                div()
                    .id(("brew-svc-logs", idx))
                    .cursor_pointer()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(6.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .hover(|s| s.border_color(p.accent).text_color(p.text))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.trigger_brew_service_logs(entry_logs.clone(), cx);
                    }))
                    .child(pick_for(loc, "日志", "Logs")),
            )
            .child(
                div()
                    .id(("brew-svc-diag", idx))
                    .cursor_pointer()
                    .flex_shrink_0()
                    .whitespace_nowrap()
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(6.0))
                    .bg(p.surface_elevated)
                    .border_1()
                    .border_color(p.border)
                    .text_size(px(11.0))
                    .text_color(p.text_muted)
                    .hover(|s| s.border_color(p.accent).text_color(p.text))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.trigger_copy_brew_service_diag(entry_diag.clone(), cx);
                    }))
                    .child(pick_for(loc, "复制诊断", "Copy Diag")),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_logs_toast_distinguishes_logs_plist_only_and_missing_in_both_locales() {
        let with_logs = BrewServiceDiagnostics {
            service_name: "redis".to_string(),
            stdout_tail: Some("ready".to_string()),
            ..Default::default()
        };
        let zh_logs = brew_service_logs_toast(&with_logs, Locale::ZhHans);
        let en_logs = brew_service_logs_toast(&with_logs, Locale::En);
        assert!(zh_logs.contains("尾部日志"));
        assert!(en_logs.contains("tail logs"));
        assert!(!en_logs.to_ascii_lowercase().contains("error"));

        let plist_only = BrewServiceDiagnostics {
            service_name: "nginx".to_string(),
            program_arguments: vec!["/opt/homebrew/bin/nginx".to_string()],
            ..Default::default()
        };
        assert!(brew_service_logs_toast(&plist_only, Locale::ZhHans).contains("plist 参数"));
        assert!(brew_service_logs_toast(&plist_only, Locale::En).contains("plist settings"));

        let empty = BrewServiceDiagnostics {
            service_name: "ghost".to_string(),
            ..Default::default()
        };
        assert!(brew_service_logs_toast(&empty, Locale::ZhHans).contains("未找到"));
        assert!(brew_service_logs_toast(&empty, Locale::En).contains("No readable plist"));
    }

    #[test]
    fn service_copy_diag_toast_formats_success_and_failure_in_both_locales() {
        let ok_zh = brew_service_copy_diag_toast("redis", &Ok(()), Locale::ZhHans);
        let ok_en = brew_service_copy_diag_toast("redis", &Ok(()), Locale::En);
        assert!(ok_zh.contains("Markdown"));
        assert!(ok_en.contains("clipboard"));

        let err = Err("pbcopy failed".to_string());
        let err_zh = brew_service_copy_diag_toast("redis", &err, Locale::ZhHans);
        let err_en = brew_service_copy_diag_toast("redis", &err, Locale::En);
        assert!(err_zh.contains("失败"));
        assert!(err_en.contains("Failed"));
    }
}
