//! 本地端口雷达扩展操作：顶部 Markdown / JSON 导出栏与单行安全浏览器直达。

use std::path::Path;
use std::process::Command;

use appcycle_core::fs_utils::shorten_home;
use appcycle_core::process::copy_to_clipboard;
use appcycle_core::runtime::{
    ListeningPortItem, export_ports_json, format_ports_markdown, port_browser_url,
};
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::app_view::AppCycleView;
use crate::i18n::{Locale, current_locale, pick_for};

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
        self.runtime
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
            .collect()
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
                match loc {
                    Locale::ZhHans => format!("复制端口清单失败：{}", e),
                    Locale::En => format!("Failed to copy ports report: {}", e),
                },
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
                match res {
                    Ok(path) => {
                        let disp = shorten_home(Path::new(&path));
                        view.set_toast(
                            match loc {
                                Locale::ZhHans => format!("已导出端口清单至 {}", disp),
                                Locale::En => format!("Exported ports report to {}", disp),
                            },
                            cx,
                        );
                    }
                    Err(e) => view.set_toast(
                        match loc {
                            Locale::ZhHans => format!("导出端口清单失败：{}", e),
                            Locale::En => format!("Failed to export ports report: {}", e),
                        },
                        cx,
                    ),
                }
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
        match Command::new("/usr/bin/open").arg(url).spawn() {
            Ok(_) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("已在浏览器打开 {}", url),
                    Locale::En => format!("Opened {} in browser", url),
                },
                cx,
            ),
            Err(e) => self.set_toast(
                match loc {
                    Locale::ZhHans => format!("打开浏览器失败：{}", e),
                    Locale::En => format!("Failed to open browser: {}", e),
                },
                cx,
            ),
        }
    }

    pub(super) fn render_ports_export_actions(
        &self,
        has_ports: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let loc = current_locale();
        let p = self.p();

        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(
                div()
                    .id("ports-copy-md-btn")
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
                        d.cursor_pointer()
                            .hover(|s| {
                                s.bg(p.surface_hover)
                                    .border_color(p.accent)
                                    .text_color(p.text)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.copy_ports_markdown_action(cx);
                            }))
                    })
                    .child(pick_for(loc, "复制 Markdown", "Copy MD")),
            )
            .child(
                div()
                    .id("ports-export-json-btn")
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
                        d.cursor_pointer()
                            .hover(|s| {
                                s.bg(p.surface_hover)
                                    .border_color(p.accent)
                                    .text_color(p.text)
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_ports_json_action(cx);
                            }))
                    })
                    .child(pick_for(loc, "导出 JSON", "Export JSON")),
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
    use super::is_safe_http_url;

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
}
